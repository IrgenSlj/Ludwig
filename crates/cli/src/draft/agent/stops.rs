//! Each budget stops a drawing before its save and leaves the file as it was.

use super::*;
use std::fs;
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

const DRAW_LINE: &str = include_str!("../../../../../fixtures/agent/draw-line.json");
const EMPTY: &str = r#"{"format":"ludwig.sketch/1","project":"p","sheets":[]}"#;

/// The line's script, whose every reply costs tokens and whose third, the commit, is slow.
struct Costly {
    task: Task,
    replies: u32,
    wait: Duration,
}

impl Host for Costly {
    fn model(&self) -> &str {
        self.task.model()
    }

    fn task(&self) -> &str {
        &self.task.task
    }

    fn reply(&mut self, request: &Request, deadline: Instant) -> Message {
        self.replies += 1;
        if self.replies == 2 {
            thread::sleep(self.wait);
        }
        let mut message = self.task.reply(request, deadline);
        message.usage = Usage { input_tokens: Some(9), output_tokens: Some(1), ..Usage::default() };
        message
    }

    fn decide(&mut self, summary: &str) -> Result<Decision, String> {
        self.task.decide(summary)
    }
}

#[test]
fn a_spent_budget_leaves_the_original_file_bytes() {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("ludwig-agent-stops-{}-{now}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("book.json");
    let whole = Limits::default();
    let late = Duration::from_millis(50);
    for (limits, wait, stop) in [
        (Limits { rounds: 1, ..whole }, Duration::ZERO, "rounds"),
        (Limits { tool_calls: 1, ..whole }, Duration::ZERO, "tool_calls"),
        (Limits { tokens: 20, ..whole }, Duration::ZERO, "tokens"),
        (Limits { elapsed_ms: 50, ..whole }, late, "time"),
        (Limits { rounds: 3, tool_calls: 2, tokens: 31, ..whole }, Duration::ZERO, ""),
    ] {
        fs::write(&path, EMPTY).unwrap();
        let host = Costly { task: serde_json::from_str(DRAW_LINE).unwrap(), replies: 0, wait };
        let mut out = Vec::new();
        with_book(path.to_str().unwrap(), |book| drive(book, host, limits, &mut out)).unwrap();
        let last = out.split(|&byte| byte == b'\n').rfind(|line| !line.is_empty()).unwrap();
        let end: Value = serde_json::from_slice(last).unwrap();
        let saved = fs::read_to_string(&path).unwrap();
        if stop.is_empty() {
            assert_eq!(end["outcome"], "answered", "one more of each is enough: {end}");
            assert_ne!(saved, EMPTY);
        } else {
            assert_eq!((&end["outcome"], &end["text"]), (&json!("budget"), &json!(stop)));
            assert_eq!(saved, EMPTY, "{stop}");
        }
    }
    fs::remove_dir_all(dir).unwrap();
}
