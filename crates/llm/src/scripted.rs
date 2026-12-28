//! A deterministic model driver for local tests. It uses the same reply assembler as a stream codec.

use crate::assembler::Assembler;
use crate::{Event, Failure, Part, Request, StopReason, Usage};
use std::collections::VecDeque;

/// One scripted model reply.
#[derive(Clone, Debug)]
pub struct Script {
    pub parts: Vec<Part>,
    pub stop: StopReason,
    pub usage: Usage,
    /// End the stream as if the connection dropped before the terminal marker.
    pub cut: bool,
}

impl Script {
    pub fn text(text: impl Into<String>) -> Self {
        Self { parts: vec![Part::Text(text.into())], stop: StopReason::Stop, usage: Usage::default(), cut: false }
    }
}

/// Consumes replies in order and records the requests they answered.
pub struct ScriptedModel {
    replies: VecDeque<Script>,
    requests: Vec<Request>,
    chunk: usize,
}

impl ScriptedModel {
    pub fn new(replies: impl IntoIterator<Item = Script>) -> Self {
        Self { replies: replies.into_iter().collect(), requests: Vec::new(), chunk: 8 }
    }

    /// Delta size in characters, with a minimum of one.
    pub fn with_chunk_size(mut self, chunk: usize) -> Self {
        self.chunk = chunk.max(1);
        self
    }

    pub fn requests(&self) -> &[Request] {
        &self.requests
    }

    pub fn respond(&mut self, request: &Request) -> Vec<Event> {
        self.requests.push(request.clone());
        let mut out = Vec::new();
        let mut asm = Assembler::default();
        let Some(script) = self.replies.pop_front() else {
            asm.finish(StopReason::Error, Some(Failure::Server("no scripted reply remains".into())), &mut out);
            return out;
        };
        asm.start(&mut out);
        for part in script.parts {
            let index = match part {
                Part::Text(text) => {
                    let index = asm.open_text(&mut out);
                    for piece in chunks(&text, self.chunk) {
                        asm.text_delta(index, piece, &mut out);
                    }
                    index
                }
                Part::Thinking(text) => {
                    let index = asm.open_thinking(&mut out);
                    for piece in chunks(&text, self.chunk) {
                        asm.thinking_delta(index, piece, &mut out);
                    }
                    index
                }
                Part::ToolCall { id, name, arguments, malformed } => {
                    let index = asm.open_tool(id, name, &mut out);
                    let raw = malformed.unwrap_or_else(|| arguments.to_string());
                    for piece in chunks(&raw, self.chunk) {
                        asm.tool_delta(index, piece, &mut out);
                        if asm.is_done() {
                            return out;
                        }
                    }
                    index
                }
            };
            asm.close(index, &mut out);
        }
        asm.add_usage(script.usage, &mut out);
        asm.finish(script.stop, script.cut.then_some(Failure::Incomplete), &mut out);
        out
    }
}

fn chunks(text: &str, size: usize) -> impl Iterator<Item = &str> {
    let mut start = 0;
    text.char_indices().skip(size).step_by(size).map(|(i, _)| i).chain([text.len()]).map(move |end| {
        let part = text.get(start..end).expect("chunk ends come from character boundaries");
        start = end;
        part
    })
}
