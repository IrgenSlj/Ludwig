//! One streaming chat dialect. The host owns the address, headers and transport.

use crate::assembler::Assembler;
use crate::sse::SseDecoder;
use crate::{Event, Failure, Input, Part, Request, StopReason, Usage};
use serde_json::{Value, json};

pub const CHAT_PATH: &str = "/chat/completions";

/// The most of a server's own error message a failure repeats.
const MAX_ERROR: usize = 1024;

/// The server's message in the body of a refused request: the dialect's `error`, or else the text as it came.
pub fn chat_error(body: &[u8]) -> String {
    let payload = serde_json::from_slice::<Value>(body).unwrap_or_default();
    error_message(&payload["error"]).unwrap_or_else(|| clip(String::from_utf8_lossy(body).trim()))
}

fn error_message(error: &Value) -> Option<String> {
    error["message"].as_str().or_else(|| error.as_str()).map(clip)
}

fn clip(text: &str) -> String {
    text.get(..text.floor_char_boundary(MAX_ERROR)).unwrap_or(text).to_owned()
}

/// Encodes the JSON body for a streaming request.
pub fn encode_chat(request: &Request) -> Vec<u8> {
    let mut messages = Vec::new();
    if let Some(system) = &request.system {
        messages.push(json!({ "role": "system", "content": system }));
    }
    for input in &request.messages {
        messages.push(match input {
            Input::User(content) => json!({ "role": "user", "content": content }),
            Input::Assistant(parts) => assistant_message(parts),
            Input::ToolResult { call_id, content, .. } => {
                json!({ "role": "tool", "tool_call_id": call_id, "content": content })
            }
        });
    }
    let mut body = json!({
        "model": request.model, "messages": messages, "stream": true,
        "stream_options": { "include_usage": true },
    });
    if !request.tools.is_empty() {
        let tools = request.tools.iter().map(|tool| json!({
            "type": "function", "function": { "name": tool.name, "description": tool.description, "parameters": tool.parameters },
        })).collect();
        body["tools"] = Value::Array(tools);
    }
    if let Some(max) = request.max_tokens {
        body["max_tokens"] = json!(max);
    }
    if let Some(effort) = request.effort {
        body["reasoning_effort"] = json!(effort);
    }
    body.to_string().into_bytes()
}

fn assistant_message(parts: &[Part]) -> Value {
    let mut text = String::new();
    let mut calls = Vec::new();
    for part in parts {
        match part {
            Part::Text(piece) => text.push_str(piece),
            Part::Thinking(_) => {}
            Part::ToolCall { id, name, arguments, malformed } => calls.push(json!({
                "id": id, "type": "function", "function": {
                    "name": name, "arguments": malformed.clone().unwrap_or_else(|| arguments.to_string()),
                },
            })),
        }
    }
    if calls.is_empty() {
        json!({ "role": "assistant", "content": text })
    } else {
        let content = (!text.is_empty()).then_some(text);
        json!({ "role": "assistant", "content": content, "tool_calls": calls })
    }
}

/// Decodes arbitrary byte chunks. Every outcome ends with one `Event::Done`.
#[derive(Default)]
pub struct ChatDecoder {
    sse: SseDecoder,
    asm: Assembler,
    text: Option<usize>,
    thinking: Option<usize>,
    tools: Vec<Tool>,
    stop: Option<StopReason>,
}

struct Tool {
    key: u64,
    part: usize,
    id: String,
}

impl ChatDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_done(&self) -> bool {
        self.asm.is_done()
    }

    pub fn push(&mut self, bytes: &[u8], out: &mut Vec<Event>) {
        if self.is_done() {
            return;
        }
        let records = self.sse.push(bytes);
        self.records(records, false, out);
    }

    pub fn finish(&mut self, out: &mut Vec<Event>) {
        if self.is_done() {
            return;
        }
        let records = self.sse.finish();
        self.records(records, true, out);
        if let Some(stop) = self.stop {
            self.asm.finish(stop, None, out);
        } else {
            self.fail(Failure::Incomplete, out);
        }
    }

    pub fn abort(&mut self, out: &mut Vec<Event>) {
        self.asm.finish(StopReason::Aborted, None, out);
    }

    fn records(&mut self, records: Vec<String>, at_eof: bool, out: &mut Vec<Event>) {
        for record in records {
            if self.is_done() {
                return;
            }
            self.data(&record, at_eof, out);
        }
        if self.sse.overflowed {
            self.fail(Failure::Malformed("the provider sent a stream frame larger than 8 MiB".into()), out);
        }
    }

    fn fail(&mut self, failure: Failure, out: &mut Vec<Event>) {
        self.asm.finish(StopReason::Error, Some(failure), out);
    }

    fn data(&mut self, data: &str, at_eof: bool, out: &mut Vec<Event>) {
        if data.trim() == "[DONE]" {
            self.asm.finish(self.stop.unwrap_or(StopReason::Stop), None, out);
            return;
        }
        if data.is_empty() {
            return;
        }
        let payload = match serde_json::from_str::<Value>(data) {
            Ok(value) if value.is_object() => value,
            Err(err) if at_eof && err.is_eof() => return self.fail(Failure::Incomplete, out),
            _ => return self.fail(Failure::Malformed("invalid JSON in a chat event".into()), out),
        };
        if let Some(error) = payload.get("error").filter(|error| !error.is_null()) {
            let message = error_message(error).unwrap_or_else(|| "model server error".into());
            self.fail(Failure::Server(message), out);
            return;
        }
        self.asm.start(out);
        let choice = &payload["choices"][0];
        let delta = &choice["delta"];
        if let Some(text) = delta["reasoning_content"].as_str().or_else(|| delta["reasoning"].as_str()) {
            self.thinking_delta(text, out);
        }
        if let Some(text) = delta["content"].as_str() {
            self.text_delta(text, out);
        }
        if let Some(calls) = delta["tool_calls"].as_array() {
            for (position, call) in calls.iter().enumerate() {
                self.tool_call(position as u64, call, out);
            }
        }
        if let Some(reason) = choice["finish_reason"].as_str().filter(|reason| !reason.is_empty()) {
            self.stop = Some(match reason {
                "length" => StopReason::Length,
                "tool_calls" | "function_call" => StopReason::ToolUse,
                "content_filter" => StopReason::Refusal,
                "stop" => StopReason::Stop,
                _ => return self.fail(Failure::Malformed("unknown completion reason".into()), out),
            });
        }
        let usage = &payload["usage"];
        self.asm.add_usage(
            Usage {
                input_tokens: usage["prompt_tokens"].as_u64(),
                output_tokens: usage["completion_tokens"].as_u64(),
                cache_read_tokens: usage["prompt_tokens_details"]["cached_tokens"].as_u64(),
            },
            out,
        );
    }

    fn close_prose(&mut self, out: &mut Vec<Event>) {
        for index in [self.text.take(), self.thinking.take()].into_iter().flatten() {
            self.asm.close(index, out);
        }
    }

    fn text_delta(&mut self, delta: &str, out: &mut Vec<Event>) {
        if delta.is_empty() {
            return;
        }
        let index = *self.text.get_or_insert_with(|| {
            if let Some(thinking) = self.thinking.take() {
                self.asm.close(thinking, out);
            }
            self.asm.open_text(out)
        });
        self.asm.text_delta(index, delta, out);
    }

    fn thinking_delta(&mut self, delta: &str, out: &mut Vec<Event>) {
        if delta.is_empty() {
            return;
        }
        let index = *self.thinking.get_or_insert_with(|| {
            if let Some(text) = self.text.take() {
                self.asm.close(text, out);
            }
            self.asm.open_thinking(out)
        });
        self.asm.thinking_delta(index, delta, out);
    }

    fn tool_call(&mut self, position: u64, call: &Value, out: &mut Vec<Event>) {
        let key = call["index"].as_u64().unwrap_or(position);
        let id = call["id"].as_str().unwrap_or_default();
        let function = &call["function"];
        let name = function["name"].as_str().unwrap_or_default();
        let slot = self
            .tools
            .iter_mut()
            .rfind(|tool| tool.key == key && (id.is_empty() || tool.id.is_empty() || tool.id == id));
        let part = if let Some(tool) = slot {
            if tool.id.is_empty() {
                tool.id = id.to_owned();
            }
            self.asm.fill_tool_name(tool.part, name);
            tool.part
        } else {
            self.close_prose(out);
            let call_id = if id.is_empty() { format!("call_{}", self.tools.len()) } else { id.to_owned() };
            let part = self.asm.open_tool(call_id, name.to_owned(), out);
            self.tools.push(Tool { key, part, id: id.to_owned() });
            part
        };
        match &function["arguments"] {
            Value::String(fragment) => self.asm.tool_delta(part, fragment, out),
            value @ (Value::Object(_) | Value::Array(_)) => self.asm.tool_delta(part, &value.to_string(), out),
            _ => {}
        }
    }
}
