//! What holds for the project (N3.8g): short lines the person wrote for every agent that works on it, as "the free height is at
//! least 2 600". They are a part of the project's file, beside the book. An agent is told them with its first look, and
//! again when they changed.

use serde_json::Value;

/// The part of the file, which the page writes (`apps/pad/rules.js`).
pub const PART: &str = "rules.json";
const KIND: &str = "ludwig.rules";
/// How many lines are told, and how long one is, in characters: a file may come from anyone.
const LINES: usize = 20;
const LONG: usize = 200;

/// The lines in the part's text; none where another program, or a later version of ours, wrote it.
pub fn read(text: &[u8]) -> Vec<String> {
    let said: Value = serde_json::from_slice(text).unwrap_or_default();
    if said["kind"] != KIND || said["version"] != 1 { Vec::new() } else { lines(&said["lines"]) }
}

pub(crate) fn lines(all: &Value) -> Vec<String> {
    let short = |line: &str| line.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(LONG).collect();
    let texts = all.as_array().into_iter().flatten().filter_map(Value::as_str).map(short);
    texts.filter(|line: &String| !line.is_empty()).take(LINES).collect()
}

/// What the agent was told, and what holds now.
#[derive(Default)]
pub(crate) struct Rules {
    told: Vec<String>,
    now: Vec<String>,
}

impl Rules {
    pub(crate) fn hold(&mut self, lines: Vec<String>) {
        self.now = lines;
    }

    /// The lines, where the agent does not know them yet; an empty list where none holds any more.
    pub(crate) fn news(&mut self) -> Option<Value> {
        (self.told != self.now).then(|| {
            self.told.clone_from(&self.now);
            self.now.clone().into()
        })
    }

    /// Another agent begins: the same lines hold, and it knows none.
    pub(crate) fn forget(&mut self) {
        self.told.clear();
    }
}

/// How the person wants the agent to work beside them (V510), which their window says; fast where it says nothing.
#[derive(Default)]
pub(crate) struct Pace {
    told: bool,
    together: bool,
}

const TOGETHER: &str = "(Chosen in the AI window) Together: I follow and help. Say first, with `talk`, the 1 to 8 `steps` you will take: I start \
them, or change them first, and before that nothing is drawn. Then draw one named thing at a time, each as soon as it is ready, with \
`plan`, the number of its step, and read what I changed before the next";
const FAST: &str = "(Chosen in the AI window) Fast: finish as soon as you can, in steps as large as you like";

impl Pace {
    pub(crate) fn hold(&mut self, pace: &Value) {
        self.together = pace == "together";
    }

    /// What holds, where the agent does not know it yet: that it is fast only after it was not.
    pub(crate) fn news(&mut self) -> Option<String> {
        (self.told != self.together).then(|| {
            self.told = self.together;
            (if self.together { TOGETHER } else { FAST }).into()
        })
    }

    pub(crate) fn together(&self) -> bool {
        self.together
    }

    pub(crate) fn forget(&mut self) {
        self.told = false;
    }
}
