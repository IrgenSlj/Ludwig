//! The direct agent loop. The host supplies model replies and carries out effects in order.

use crate::port::Refusal;
use crate::tools::{COMMIT, CallError, DRAW, Pending};
use ludwig_llm::{Failure, Input as MessageInput, Message, Part, Request, StopReason};
use serde_json::{Value, json};
use std::collections::{BTreeSet, VecDeque};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Meter {
    /// Time since the run started. The run leaves out what the person takes to answer an approval.
    pub elapsed_ms: u64,
    /// Total cost reported by the host, in millionths of its chosen currency unit.
    pub cost_micros: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Limits {
    pub rounds: u32,
    /// Input and output of every round: a round's input counts the whole conversation again.
    pub tokens: u64,
    pub tool_calls: u32,
    /// The run's own time, without the person's.
    pub elapsed_ms: u64,
    pub cost_micros: Option<u64>,
}

impl Default for Limits {
    fn default() -> Self {
        // Measured 2026-12-21 on a local 9B model: the first round reads 5,400 tokens, nearly all of it the tools,
        // and each later one up to 1,200 more. Twelve such rounds come to about 100,000.
        Self { rounds: 12, tokens: 131_072, tool_calls: 32, elapsed_ms: 120_000, cost_micros: None }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Budget {
    Rounds,
    Tokens,
    ToolCalls,
    Time,
    Cost,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Outcome {
    Answered(String),
    Truncated(String),
    Refused(String),
    Cancelled,
    Budget(Budget),
    Failed(Failure),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Call {
    pub id: String,
    pub name: String,
    pub arguments: Value,
    malformed: bool,
}

/// Results for another round, tool sequence or proposal leave the run unchanged.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Input {
    Start(String),
    ModelDone { turn: u32, message: Message },
    ToolDone { sequence: u32, result: Result<Value, CallError> },
    Decision { sequence: u32, proposal: String, yes: bool },
    Applied { sequence: u32, result: Result<Value, Refusal> },
    Cancel,
    Tick,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Effect {
    Request { turn: u32, request: Request },
    Call { sequence: u32, call: Call },
    Ask { sequence: u32, pending: Pending },
    Apply { sequence: u32, proposal: String },
    CancelModel { turn: u32 },
    CancelTool { sequence: u32 },
    WithdrawApproval { sequence: u32 },
    Done(Outcome),
}

enum State {
    Idle,
    Model(u32),
    Tool(u32, Call),
    Approval(u32, Call, Pending),
    Apply(u32, Call),
    Done,
}

/// A task with its own conversation, limits and pending tool calls.
pub struct Run {
    request: Request,
    limits: Limits,
    meter: Meter,
    /// The part of the elapsed time the person took to answer.
    asking_ms: u64,
    state: State,
    rounds: u32,
    tokens: u64,
    tool_calls: u32,
    /// How often an empty reply was answered with [`GO_ON`].
    nudged: u32,
    waiting: VecDeque<Call>,
}

/// Small models end a turn with thoughts alone, some after most tasks (measured 2026-12-24: 4 of 5 with one of 9B).
const GO_ON: &str = "Your reply was empty. Go on with the next tool call, or say in one short sentence what is done.";
const NUDGES: u32 = 2;

impl Run {
    pub fn new(request: Request, limits: Limits) -> Self {
        Self {
            request,
            limits,
            meter: Meter::default(),
            asking_ms: 0,
            state: State::Idle,
            rounds: 0,
            tokens: 0,
            tool_calls: 0,
            nudged: 0,
            waiting: VecDeque::new(),
        }
    }

    pub fn is_done(&self) -> bool {
        matches!(self.state, State::Done)
    }

    pub fn messages(&self) -> &[MessageInput] {
        &self.request.messages
    }

    /// What is left of the run's own time: how long the host may wait for the next answer.
    pub fn time_left_ms(&self) -> u64 {
        self.limits.elapsed_ms.saturating_sub(self.meter.elapsed_ms - self.asking_ms)
    }

    /// Advance one effect or update the time and cost while the host is waiting.
    pub fn step(&mut self, input: Input, meter: Meter) -> Vec<Effect> {
        if self.is_done() {
            return Vec::new();
        }
        if input == Input::Cancel {
            return self.interrupt(Outcome::Cancelled);
        }
        let elapsed_ms = self.meter.elapsed_ms.max(meter.elapsed_ms);
        if matches!(self.state, State::Approval(..)) {
            self.asking_ms += elapsed_ms - self.meter.elapsed_ms;
        }
        self.meter.elapsed_ms = elapsed_ms;
        self.meter.cost_micros = self.meter.cost_micros.max(meter.cost_micros);
        if let Some(budget) = self.budget() {
            // A completed apply can already have published a revision. Keep its receipt.
            if let (State::Apply(active, call), Input::Applied { sequence, result }) = (&self.state, &input)
                && active == sequence
            {
                self.result(call.clone(), result.clone());
                return self.finish(Outcome::Budget(budget));
            }
            return self.interrupt(Outcome::Budget(budget));
        }
        let state = std::mem::replace(&mut self.state, State::Idle);
        match (state, input) {
            (State::Idle, Input::Start(task)) => {
                self.request.messages.push(MessageInput::User(task));
                self.next_model()
            }
            (State::Model(active), Input::ModelDone { turn, message }) if active == turn => self.model_done(message),
            (State::Tool(active, call), Input::ToolDone { sequence, result }) if active == sequence => {
                self.tool_done(sequence, call, result)
            }
            (State::Approval(active, call, pending), Input::Decision { sequence, proposal, yes })
                if active == sequence && pending.id == proposal =>
            {
                if yes {
                    self.state = State::Apply(sequence, call);
                    vec![Effect::Apply { sequence, proposal }]
                } else {
                    self.result(call, Err(refuse("declined", "the person declined this proposal")));
                    self.next_tool()
                }
            }
            (State::Apply(active, call), Input::Applied { sequence, result }) if active == sequence => {
                self.result(call, result);
                self.next_tool()
            }
            (state, _) => {
                self.state = state;
                Vec::new()
            }
        }
    }

    fn budget(&self) -> Option<Budget> {
        if self.time_left_ms() == 0 {
            Some(Budget::Time)
        } else if self.limits.cost_micros.is_some_and(|max| self.meter.cost_micros >= max) {
            Some(Budget::Cost)
        } else if self.tokens >= self.limits.tokens {
            Some(Budget::Tokens)
        } else {
            None
        }
    }

    fn next_model(&mut self) -> Vec<Effect> {
        if self.rounds >= self.limits.rounds {
            return self.finish(Outcome::Budget(Budget::Rounds));
        }
        self.rounds += 1;
        self.state = State::Model(self.rounds);
        let mut request = self.request.clone();
        let remaining = u32::try_from(self.limits.tokens - self.tokens).unwrap_or(u32::MAX);
        request.max_tokens = Some(request.max_tokens.unwrap_or(remaining).min(remaining));
        vec![Effect::Request { turn: self.rounds, request }]
    }

    fn model_done(&mut self, message: Message) -> Vec<Effect> {
        self.tokens = self
            .tokens
            .saturating_add(message.usage.input_tokens.unwrap_or(0))
            .saturating_add(message.usage.output_tokens.unwrap_or(0));
        if let Some(failure) = message.failure {
            return self.finish(Outcome::Failed(failure));
        }
        match message.stop {
            StopReason::Error => {
                return self.finish(Outcome::Failed(Failure::Server("the model stopped with an error".into())));
            }
            StopReason::Aborted => return self.finish(Outcome::Cancelled),
            StopReason::Refusal => return self.finish(Outcome::Refused(message.text())),
            _ => {}
        }
        if let Some(budget) = self.budget() {
            return self.finish(Outcome::Budget(budget));
        }
        let calls: VecDeque<Call> = message
            .calls()
            .filter_map(|part| match part {
                Part::ToolCall { id, name, arguments, malformed } => Some(Call {
                    id: id.clone(),
                    name: name.clone(),
                    arguments: arguments.clone(),
                    malformed: malformed.is_some(),
                }),
                _ => None,
            })
            .collect();
        if calls.is_empty() {
            let silent = message.text().trim().is_empty() && message.stop == StopReason::Stop;
            if silent && self.nudged < NUDGES {
                self.nudged += 1;
                self.request.messages.push(MessageInput::User(GO_ON.into()));
                return self.next_model();
            }
            let end = match message.stop {
                StopReason::Length => Outcome::Truncated(message.text()),
                StopReason::ToolUse => Outcome::Failed(Failure::Malformed("tool stop without calls".into())),
                _ if message.text().trim().is_empty() => {
                    Outcome::Failed(Failure::Malformed("the reply had no text and no tool call".into()))
                }
                _ => Outcome::Answered(message.text()),
            };
            self.request.messages.push(MessageInput::Assistant(message.parts));
            return self.finish(end);
        }
        let mut ids = BTreeSet::new();
        if calls.iter().any(|call| call.id.is_empty() || !ids.insert(&call.id)) {
            return self.finish(Outcome::Failed(Failure::Malformed("missing or repeated tool call id".into())));
        }
        self.request.messages.push(MessageInput::Assistant(message.parts));
        if message.stop == StopReason::Length {
            for call in calls {
                self.result(
                    call,
                    Err(refuse("truncated_reply", "the model reply reached its length limit before this call ran")),
                );
            }
            return self.next_model();
        }
        self.waiting = calls;
        self.next_tool()
    }

    fn next_tool(&mut self) -> Vec<Effect> {
        while let Some(call) = self.waiting.pop_front() {
            if self.tool_calls >= self.limits.tool_calls {
                return self.finish(Outcome::Budget(Budget::ToolCalls));
            }
            self.tool_calls += 1;
            if call.malformed {
                self.result(call, Err(refuse("bad_request", "the tool arguments were incomplete or invalid JSON")));
                continue;
            }
            let sequence = self.tool_calls;
            self.state = State::Tool(sequence, call.clone());
            return vec![Effect::Call { sequence, call }];
        }
        self.next_model()
    }

    fn tool_done(&mut self, sequence: u32, call: Call, result: Result<Value, CallError>) -> Vec<Effect> {
        let result = match result {
            Ok(value) => Ok(value),
            Err(CallError::Refused(refusal)) => Err(refusal),
            Err(CallError::UnknownTool) => Err(refuse("unknown_tool", "the drawing table does not serve this tool")),
            Err(CallError::Approve(pending)) => {
                let commits = call.name == COMMIT.name && call.arguments["proposal"].as_str() == Some(&pending.id);
                if !commits && call.name != DRAW.name {
                    return self.finish(Outcome::Failed(Failure::Malformed("approval is for a different call".into())));
                }
                self.state = State::Approval(sequence, call, pending.clone());
                return vec![Effect::Ask { sequence, pending }];
            }
        };
        self.result(call, result);
        self.next_tool()
    }

    fn result(&mut self, call: Call, result: Result<Value, Refusal>) {
        let is_error = result.is_err();
        let mut value =
            result.unwrap_or_else(|refusal| json!({"refused": {"code": refusal.code, "message": refusal.message}}));
        if crate::port::picture(&mut value).is_some() {
            value["note"] = json!("the picture is left out: this conversation is text alone");
        }
        self.request.messages.push(MessageInput::ToolResult {
            call_id: call.id,
            name: call.name,
            content: value.to_string(),
            is_error,
        });
    }

    fn interrupt(&mut self, outcome: Outcome) -> Vec<Effect> {
        let stop = match self.state {
            State::Model(turn) => Some(Effect::CancelModel { turn }),
            State::Tool(sequence, _) | State::Apply(sequence, _) => Some(Effect::CancelTool { sequence }),
            State::Approval(sequence, _, _) => Some(Effect::WithdrawApproval { sequence }),
            _ => None,
        };
        stop.into_iter().chain(self.finish(outcome)).collect()
    }

    fn finish(&mut self, outcome: Outcome) -> Vec<Effect> {
        self.state = State::Done;
        self.waiting.clear();
        vec![Effect::Done(outcome)]
    }
}

fn refuse(code: &'static str, message: &str) -> Refusal {
    Refusal { code, message: message.to_owned(), step: None }
}
