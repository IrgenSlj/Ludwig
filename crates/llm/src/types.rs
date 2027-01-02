//! The stream vocabulary a model's reply is decoded into, and the request.

use serde_json::Value;
use std::fmt;

/// Token counts as the server reported them; absent means not reported.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Usage {
    /// Prompt tokens, cached ones included.
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub cache_read_tokens: Option<u64>,
}

/// Why a reply ended.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StopReason {
    Stop,
    /// Cut at the output limit.
    Length,
    ToolUse,
    /// The server declined; the content is not an answer.
    Refusal,
    Error,
    Aborted,
}

/// What went wrong with a reply, carried in its final message.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Failure {
    /// The stream ended before its terminal marker.
    Incomplete,
    /// The server reported an error.
    Server(String),
    /// The bytes did not decode.
    Malformed(String),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Incomplete => f.write_str("the stream ended before completion"),
            Self::Server(message) | Self::Malformed(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for Failure {}

/// One part of a reply.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Part {
    Text(String),
    /// Reasoning the model showed; never sent back to another model.
    Thinking(String),
    ToolCall {
        id: String,
        name: String,
        arguments: Value,
        /// The raw argument text when it was not valid JSON at the end; `arguments` then holds the best partial
        /// parse or `{}`.
        malformed: Option<String>,
    },
}

/// A whole reply.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Message {
    pub parts: Vec<Part>,
    pub stop: StopReason,
    pub usage: Usage,
    pub failure: Option<Failure>,
}

impl Message {
    /// The visible text: every text part, in order.
    pub fn text(&self) -> String {
        self.parts
            .iter()
            .filter_map(|part| match part {
                Part::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    /// The tool calls, in order.
    pub fn calls(&self) -> impl Iterator<Item = &Part> {
        self.parts.iter().filter(|part| matches!(part, Part::ToolCall { .. }))
    }
}

/// One stream event. `index` is the part's index in the final [`Message::parts`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Event {
    Start,
    Text {
        index: usize,
        delta: String,
    },
    Thinking {
        index: usize,
        delta: String,
    },
    ToolCallStart {
        index: usize,
        id: String,
        name: String,
    },
    ToolCallDelta {
        index: usize,
        delta: String,
    },
    ToolCallEnd {
        index: usize,
    },
    Usage(Usage),
    /// Always the last event, exactly once.
    Done(Message),
}

/// One message of the conversation sent with a request.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Input {
    User(String),
    Assistant(Vec<Part>),
    ToolResult { call_id: String, name: String, content: String, is_error: bool },
}

/// A tool as the model is told of it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    /// The arguments' JSON Schema.
    pub parameters: Value,
}

/// What to ask the model.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Request {
    pub model: String,
    pub system: Option<String>,
    pub messages: Vec<Input>,
    pub tools: Vec<ToolSpec>,
    pub max_tokens: Option<u32>,
    /// How much the model thinks first, as its server names it: "none" for a short answer at once. Without it the server decides.
    pub effort: Option<&'static str>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(parts: Vec<Part>) -> Message {
        Message { parts, stop: StopReason::ToolUse, usage: Usage::default(), failure: None }
    }

    #[test]
    fn text_joins_the_text_parts_and_skips_the_rest() {
        let call = Part::ToolCall { id: "c1".into(), name: "propose".into(), arguments: Value::Null, malformed: None };
        let m =
            reply(vec![Part::Thinking("plan".into()), Part::Text("Drawing ".into()), call, Part::Text("it.".into())]);
        assert_eq!(m.text(), "Drawing it.");
        assert_eq!(m.calls().count(), 1);
    }

    #[test]
    fn a_failure_reads_as_its_message() {
        assert_eq!(Failure::Incomplete.to_string(), "the stream ended before completion");
        assert_eq!(Failure::Server("model not found".into()).to_string(), "model not found");
    }
}
