//! Why a command did nothing, and how the program ends: 1 the drawing refuses, 2 a wrong use, 3 a file or other input and
//! output.

use ludwig_agent::port::Refusal;
use serde_json::{Value, json};
use std::process::ExitCode;

const REFUSED: u8 = 1;
const WRONG: u8 = 2;
const FILE: u8 = 3;

#[derive(Debug)]
pub struct Fail {
    exit: u8,
    /// A stable name for a program.
    code: &'static str,
    /// Which step of a call: 0 is the row itself, 1 the first of `--then`.
    pub step: Option<usize>,
    pub message: String,
}

pub type Done<T = ()> = Result<T, Fail>;

impl Fail {
    fn new(exit: u8, code: &'static str, message: impl Into<String>) -> Self {
        Self { exit, code, step: None, message: message.into() }
    }

    /// The drawing refuses it.
    pub fn refused(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(REFUSED, code, message)
    }

    /// It was asked for in a wrong way.
    pub fn wrong(message: impl Into<String>) -> Self {
        Self::new(WRONG, "wrong_use", message)
    }

    /// The words of the command `name` are not these.
    pub fn usage(name: &str) -> Self {
        Self::wrong(super::help::usage(name))
    }

    /// A file, or what is written or served, fails.
    pub fn file(message: impl Into<String>) -> Self {
        Self::new(FILE, "file", message)
    }

    pub fn exit(&self) -> ExitCode {
        ExitCode::from(self.exit)
    }

    /// The same for a program.
    pub fn data(&self) -> Value {
        let mut refused = json!({ "code": self.code, "message": self.message });
        if let Some(step) = self.step {
            refused["step"] = json!(step);
        }
        json!({ "refused": refused })
    }
}

impl From<Refusal> for Fail {
    fn from(why: Refusal) -> Self {
        let exit = match why.code {
            "unknown_row" | "bad_arguments" | "bad_request" => WRONG,
            "file_unreadable" | "file_changed" | "save_failed" | "save_uncertain" => FILE,
            _ => REFUSED,
        };
        Self { step: why.step, ..Self::new(exit, why.code, why.message) }
    }
}
