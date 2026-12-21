//! Builds one reply from ordered text and tool argument deltas.

use crate::{Event, Failure, Message, Part, StopReason, Usage};
use serde_json::json;

const MAX_TOOL_ARGUMENT_BYTES: usize = 4 * 1024 * 1024;

enum Kind {
    Text(String),
    Thinking(String),
    Tool { id: String, name: String, args: String },
}

struct Slot {
    kind: Kind,
    closed: bool,
}

#[derive(Default)]
pub(crate) struct Assembler {
    slots: Vec<Slot>,
    usage: Usage,
    started: bool,
    done: bool,
}

impl Assembler {
    pub fn is_done(&self) -> bool {
        self.done
    }

    pub fn start(&mut self, out: &mut Vec<Event>) {
        if !self.started && !self.done {
            self.started = true;
            out.push(Event::Start);
        }
    }

    fn open(&mut self, kind: Kind, out: &mut Vec<Event>) -> usize {
        if self.done {
            return usize::MAX;
        }
        self.start(out);
        self.slots.push(Slot { kind, closed: false });
        self.slots.len() - 1
    }

    pub fn open_text(&mut self, out: &mut Vec<Event>) -> usize {
        self.open(Kind::Text(String::new()), out)
    }

    pub fn open_thinking(&mut self, out: &mut Vec<Event>) -> usize {
        self.open(Kind::Thinking(String::new()), out)
    }

    pub fn open_tool(&mut self, id: String, name: String, out: &mut Vec<Event>) -> usize {
        let index = self.open(Kind::Tool { id: id.clone(), name: name.clone(), args: String::new() }, out);
        if !self.done {
            out.push(Event::ToolCallStart { index, id, name });
        }
        index
    }

    fn open_slot(&mut self, index: usize) -> Option<&mut Kind> {
        self.slots.get_mut(index).filter(|slot| !slot.closed).map(|slot| &mut slot.kind)
    }

    pub fn text_delta(&mut self, index: usize, delta: &str, out: &mut Vec<Event>) {
        if !delta.is_empty()
            && let Some(Kind::Text(text)) = self.open_slot(index)
        {
            text.push_str(delta);
            out.push(Event::Text { index, delta: delta.to_owned() });
        }
    }

    pub fn thinking_delta(&mut self, index: usize, delta: &str, out: &mut Vec<Event>) {
        if !delta.is_empty()
            && let Some(Kind::Thinking(text)) = self.open_slot(index)
        {
            text.push_str(delta);
            out.push(Event::Thinking { index, delta: delta.to_owned() });
        }
    }

    pub fn tool_delta(&mut self, index: usize, delta: &str, out: &mut Vec<Event>) {
        if !delta.is_empty()
            && let Some(Kind::Tool { args, .. }) = self.open_slot(index)
        {
            if args.len() + delta.len() > MAX_TOOL_ARGUMENT_BYTES {
                let failure = Failure::Malformed("tool arguments exceed the 4 MiB limit".into());
                self.finish(StopReason::Error, Some(failure), out);
            } else {
                args.push_str(delta);
                out.push(Event::ToolCallDelta { index, delta: delta.to_owned() });
            }
        }
    }

    pub fn fill_tool_name(&mut self, index: usize, new_name: &str) {
        if let Some(Kind::Tool { name, .. }) = self.open_slot(index)
            && name.is_empty()
        {
            *name = new_name.to_owned();
        }
    }

    pub fn close(&mut self, index: usize, out: &mut Vec<Event>) {
        if let Some(slot) = self.slots.get_mut(index)
            && !slot.closed
        {
            slot.closed = true;
            if matches!(slot.kind, Kind::Tool { .. }) {
                out.push(Event::ToolCallEnd { index });
            }
        }
    }

    /// Merges the fields the provider reported. Emits an event when they change.
    pub fn add_usage(&mut self, patch: Usage, out: &mut Vec<Event>) {
        if self.done {
            return;
        }
        let before = self.usage;
        self.usage = Usage {
            input_tokens: patch.input_tokens.or(before.input_tokens),
            output_tokens: patch.output_tokens.or(before.output_tokens),
            cache_read_tokens: patch.cache_read_tokens.or(before.cache_read_tokens),
        };
        if self.usage != before {
            self.start(out);
            out.push(Event::Usage(self.usage));
        }
    }

    /// Ends the stream. Only the first call emits `Done`.
    pub fn finish(&mut self, stop: StopReason, failure: Option<Failure>, out: &mut Vec<Event>) {
        if self.done {
            return;
        }
        self.start(out);
        for index in 0..self.slots.len() {
            self.close(index, out);
        }
        self.done = true;
        let parts: Vec<_> = self.slots.drain(..).map(|slot| slot.kind.into_part()).collect();
        let stop = match (failure.is_some(), stop) {
            (true, _) => StopReason::Error,
            (_, StopReason::Stop) if parts.iter().any(|part| matches!(part, Part::ToolCall { .. })) => {
                StopReason::ToolUse
            }
            (_, stop) => stop,
        };
        out.push(Event::Done(Message { parts, stop, usage: self.usage, failure }));
    }
}

impl Kind {
    fn into_part(self) -> Part {
        match self {
            Self::Text(text) => Part::Text(text),
            Self::Thinking(text) => Part::Thinking(text),
            Self::Tool { id, name, args } => {
                let (arguments, malformed) = if args.trim().is_empty() {
                    (json!({}), None)
                } else {
                    match serde_json::from_str(&args) {
                        Ok(value) => (value, None),
                        Err(_) => (json!({}), Some(args)),
                    }
                };
                Part::ToolCall { id, name, arguments, malformed }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_over_the_limit_closes_before_one_terminal_error() {
        let mut asm = Assembler::default();
        let mut out = Vec::new();
        let tool = asm.open_tool("call-1".into(), "propose".into(), &mut out);
        asm.tool_delta(tool, &"x".repeat(MAX_TOOL_ARGUMENT_BYTES + 1), &mut out);
        asm.tool_delta(tool, "ignored", &mut out);
        asm.finish(StopReason::Stop, None, &mut out);
        assert_eq!(out.len(), 4);
        assert_eq!(out[2], Event::ToolCallEnd { index: tool });
        assert!(matches!(
            &out[3],
            Event::Done(Message { stop: StopReason::Error, failure: Some(Failure::Malformed(_)), .. })
        ));
    }
}
