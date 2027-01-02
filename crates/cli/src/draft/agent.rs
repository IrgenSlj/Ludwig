//! Runs the direct drawing agent on a local book.

pub mod chat;
mod hosted;
mod http;
mod live;
mod offers;
#[cfg(test)]
mod race;
#[cfg(test)]
mod stops;

use super::book::with_book;
use super::fail::{Done, Fail};
use ludwig_agent::port::Document;
use ludwig_agent::run::{Budget, Effect, Input, Limits, Meter, Outcome, Run};
use ludwig_agent::tools::{GUIDE, Table};
use ludwig_llm::{
    Event, Failure, Input as MessageInput, Message, Part, Request, Script, ScriptedModel, StopReason, Usage,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, Read, Write};
use std::process::ExitCode;
use std::time::{Duration, Instant};

const MAX_SCRIPT_BYTES: u64 = 1024 * 1024;
/// A call takes a few hundred tokens; a reply this long has lost its way.
const MAX_REPLY_TOKENS: u32 = 4096;

pub(super) fn run(args: &[String]) -> Done<ExitCode> {
    match args {
        [path, ..] if path == "-" => Err(Fail::usage("agent")),
        [path, flag, script] if flag == "--script" => {
            let script = Task::read(script).map_err(Fail::file)?;
            with_book(path, |book| drive(book, script, Limits::default(), io::stdout().lock()))
        }
        [path, options @ ..] => {
            let live = live::Live::new(options).map_err(Fail::wrong)?;
            with_book(path, |book| drive(book, live, Limits::default(), io::stdout().lock()))
        }
        [] => Err(Fail::usage("agent")),
    }
}

/// Who answers the run: a script, or a model and the person at the terminal.
trait Host {
    fn model(&self) -> &str;
    fn task(&self) -> &str;

    /// What the model is told of its work.
    fn system(&self) -> String {
        GUIDE.into()
    }

    /// What was said before this task.
    fn before(&self) -> Vec<MessageInput> {
        Vec::new()
    }

    /// The part of the time so far that the person took inside a call.
    fn away(&self) -> Duration {
        Duration::ZERO
    }

    fn reply(&mut self, request: &Request, deadline: Instant) -> Message;
    fn decide(&mut self, summary: &str) -> Result<Decision, String>;
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Task {
    task: String,
    turns: VecDeque<Turn>,
    #[serde(default)]
    approvals: VecDeque<Decision>,
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Turn {
    Call { id: String, tool: String, args: Value },
    Text { text: String },
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Decision {
    Yes,
    No,
    Cancel,
}

impl Task {
    fn read(path: &str) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| format!("opening script {path:?}: {e}"))?;
        let mut bytes = Vec::new();
        file.take(MAX_SCRIPT_BYTES + 1).read_to_end(&mut bytes).map_err(|e| format!("reading script {path:?}: {e}"))?;
        if bytes.len() as u64 > MAX_SCRIPT_BYTES {
            return Err("a drawing script must fit in 1 MiB".into());
        }
        serde_json::from_slice(&bytes).map_err(|e| format!("reading script {path:?}: {e}"))
    }
}

impl Host for Task {
    fn model(&self) -> &str {
        "scripted"
    }

    fn task(&self) -> &str {
        &self.task
    }

    fn reply(&mut self, request: &Request, _: Instant) -> Message {
        reply(self.turns.pop_front(), request)
    }

    fn decide(&mut self, _: &str) -> Result<Decision, String> {
        Ok(self.approvals.pop_front().unwrap_or(Decision::No))
    }
}

impl Turn {
    fn script(self, request: &Request) -> Result<Script, String> {
        Ok(match self {
            Self::Text { text } => Script::text(text),
            Self::Call { id, tool, mut args } => {
                resolve(&mut args, &request.messages)?;
                Script {
                    parts: vec![Part::ToolCall { id, name: tool, arguments: args, malformed: None }],
                    stop: StopReason::ToolUse,
                    usage: Default::default(),
                    cut: false,
                }
            }
        })
    }
}

/// Resolve explicit references against the JSON answer of an earlier successful call.
fn resolve(value: &mut Value, messages: &[MessageInput]) -> Result<(), String> {
    match value {
        Value::Object(object) if object.contains_key("$result") => {
            let reference = object["$result"]
                .as_array()
                .filter(|r| object.len() == 1 && r.len() == 2)
                .ok_or("$result takes a call id and a JSON pointer")?;
            let id = reference[0].as_str().ok_or("$result call id must be text")?;
            let pointer = reference[1].as_str().ok_or("$result pointer must be text")?;
            let answer = messages.iter().rev().find_map(|message| match message {
                MessageInput::ToolResult { call_id, content, is_error, .. } if call_id == id => {
                    Some((content, *is_error))
                }
                _ => None,
            });
            let Some((answer, false)) = answer else { return Err(format!("no successful reply for {id:?}")) };
            let answer: Value = serde_json::from_str(answer).map_err(|e| format!("reading reply {id:?}: {e}"))?;
            *value =
                answer.pointer(pointer).cloned().ok_or_else(|| format!("reply {id:?} has no value at {pointer:?}"))?;
        }
        Value::Object(object) => {
            for field in object.values_mut() {
                resolve(field, messages)?;
            }
        }
        Value::Array(items) => {
            for item in items {
                resolve(item, messages)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// The tools a model works with here: a step is one call.
fn table() -> Table {
    Table::new(&ludwig_drafting::ARGUMENTS).in_one()
}

fn drive(book: &mut dyn Document, mut host: impl Host, limits: Limits, mut out: impl Write) -> Done<ExitCode> {
    let outcome = work(book, table().asking(), &mut host, limits, &mut out);
    outcome.and_then(|outcome| finish(outcome, &mut out)).map_err(Fail::file)
}

/// The model's rounds on one task, each step written to `out`, up to how it ended.
fn work(
    book: &mut dyn Document,
    mut table: Table,
    host: &mut impl Host,
    limits: Limits,
    out: &mut impl Write,
) -> Result<Outcome, String> {
    let request = Request {
        model: host.model().into(),
        system: Some(host.system()),
        messages: host.before(),
        tools: table.model_tools(),
        max_tokens: Some(MAX_REPLY_TOKENS),
        effort: None,
    };
    let mut run = Run::new(request, limits);
    let mut next = Input::Start(host.task().into());
    let start = Instant::now();
    let mut reported = run.messages().len();
    loop {
        let elapsed_ms = u64::try_from(start.elapsed().saturating_sub(host.away()).as_millis()).unwrap_or(u64::MAX);
        let effects = run.step(next, Meter { elapsed_ms, cost_micros: 0 });
        for message in &run.messages()[reported..] {
            if let MessageInput::ToolResult { call_id, name, content, is_error } = message {
                let answer: Value = serde_json::from_str(content).map_err(|e| format!("reading tool result: {e}"))?;
                record(out, json!({"event":"tool_result","id":call_id,"name":name,"answer":answer,"error":is_error}))?;
            }
        }
        reported = run.messages().len();
        let Some(effect) = effects.into_iter().last() else { return Err("the agent has no next step".into()) };
        next = match effect {
            Effect::Request { turn, request } => {
                let message = host.reply(&request, Instant::now() + Duration::from_millis(run.time_left_ms()));
                record(out, said(turn, &message))?;
                Input::ModelDone { turn, message }
            }
            Effect::Call { sequence, call } => {
                Input::ToolDone { sequence, result: table.call(book, &call.name, &call.arguments) }
            }
            Effect::Ask { sequence, pending } => {
                record(out, json!({"event":"approval","proposal":pending.id,"summary":pending.summary}))?;
                match host.decide(&pending.summary)? {
                    Decision::Cancel => Input::Cancel,
                    decision => {
                        Input::Decision { sequence, proposal: pending.id, yes: matches!(decision, Decision::Yes) }
                    }
                }
            }
            Effect::Apply { sequence, proposal } => {
                Input::Applied { sequence, result: table.approved(book, &proposal) }
            }
            Effect::Done(outcome) => return Ok(outcome),
            _ => return Err("the agent host was interrupted without a terminal result".into()),
        };
    }
}

fn reply(turn: Option<Turn>, request: &Request) -> Message {
    let scripts = match turn.map(|turn| turn.script(request)).transpose() {
        Ok(script) => script,
        Err(why) => {
            return Message {
                parts: Vec::new(),
                stop: StopReason::Error,
                usage: Default::default(),
                failure: Some(Failure::Malformed(why)),
            };
        }
    };
    let Some(Event::Done(message)) = ScriptedModel::new(scripts).respond(request).pop() else {
        unreachable!("every scripted reply ends with one message")
    };
    message
}

/// One reply as the record keeps it: what the model said, the calls it asked for and what it cost.
fn said(turn: u32, message: &Message) -> Value {
    let calls: Vec<_> = message
        .calls()
        .filter_map(|part| match part {
            Part::ToolCall { id, name, arguments, malformed } => {
                Some(json!({"id":id,"name":name,"args":arguments,"malformed":malformed}))
            }
            _ => None,
        })
        .collect();
    let Usage { input_tokens, output_tokens, .. } = message.usage;
    json!({"event":"reply","turn":turn,"text":message.text(),"calls":calls,"cut":message.stop == StopReason::Length,
        "input_tokens":input_tokens,"output_tokens":output_tokens})
}

fn record(out: &mut impl Write, value: Value) -> Result<(), String> {
    writeln!(out, "{value}").and_then(|()| out.flush()).map_err(|e| format!("writing the agent record: {e}"))
}

fn finish(outcome: Outcome, out: &mut impl Write) -> Result<ExitCode, String> {
    let (status, text) = told(outcome);
    record(out, json!({"event":"done","outcome":status,"text":text}))?;
    Ok(if status == "answered" { ExitCode::SUCCESS } else { ExitCode::from(1) })
}

/// How a run ended, in a word, and what was said.
fn told(outcome: Outcome) -> (&'static str, String) {
    match outcome {
        Outcome::Answered(text) => ("answered", text),
        Outcome::Truncated(text) => ("truncated", text),
        Outcome::Refused(text) => ("refused", text),
        Outcome::Cancelled => ("cancelled", String::new()),
        Outcome::Budget(limit) => ("budget", budget_name(limit).to_owned()),
        Outcome::Failed(failure) => ("failed", failure.to_string()),
    }
}

fn budget_name(limit: Budget) -> &'static str {
    match limit {
        Budget::Rounds => "rounds",
        Budget::Tokens => "tokens",
        Budget::ToolCalls => "tool_calls",
        Budget::Time => "time",
        Budget::Cost => "cost",
    }
}
