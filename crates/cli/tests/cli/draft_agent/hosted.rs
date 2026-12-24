//! A hosted model behind a scripted HTTPS client: `client/curl`, named as the system's and first on the path. It keeps
//! its command line, environment and standard input, and answers with the script's next turn.

use super::{DRAW_LINE, Ran, fixture_dir, loopback};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

const KEY: &str = "sk-test-0123456789";
const URL: &str = "https://models.invalid/v1";
/// The folder of the stand-in client. It is in the repository because a file just written cannot always be run: another
/// test's new process may still hold it open.
const CLIENT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/cli/draft_agent/client");

/// What one run left behind.
pub struct Hosted {
    pub ran: Ran,
    terminal: String,
    /// Each request's command line and environment, and its standard input.
    seen: Vec<(String, String)>,
}

pub fn replay(script: &str) -> Ran {
    draw(script, |_| ()).ran
}

pub fn draw(script: &str, asked: impl FnMut(&Path)) -> Hosted {
    let script: Value = serde_json::from_str(script).unwrap();
    run(&script, |turn, messages| format!("HTTP/1.1 200 OK\r\n\r\n{}", loopback::stream(turn, messages)), asked)
}

fn run(script: &Value, answer: fn(Value, &[Value]) -> String, asked: impl FnMut(&Path)) -> Hosted {
    let dir = fixture_dir();
    let turns = script["turns"].as_array().unwrap().clone();
    let path = format!("{CLIENT}:{}", std::env::var("PATH").unwrap());
    let server = {
        let dir = dir.clone();
        thread::spawn(move || serve(&dir, turns, answer))
    };
    let set = |program: &mut Command| {
        program.env("PATH", path).env("LUDWIG_TEST_CLIENT", &dir).env("LUDWIG_MODEL_KEY", KEY);
    };
    let (ran, terminal) = loopback::attend(script, URL, set, asked);
    fs::write(dir.join("over"), "").unwrap();
    server.join().unwrap();
    let read = |name: String| fs::read_to_string(dir.join(name)).ok();
    let seen: Vec<_> = (1..).map_while(|n| Some((read(format!("seen.{n}"))?, read(format!("request.{n}"))?))).collect();
    fs::remove_dir_all(dir).unwrap();
    // Every run, whatever it draws: the key goes to the client's standard input and nowhere else.
    assert!(!seen.is_empty());
    for (seen, sent) in &seen {
        assert!(!seen.contains(KEY) && !seen.contains(URL), "{seen}");
        assert!(sent.contains(&format!("header = \"Authorization: Bearer {KEY}\"\n")));
        assert!(sent.starts_with(&format!("url = \"{URL}/chat/completions\"\n")));
    }
    let (saved, events, _) = &ran;
    assert!(!format!("{saved}{events:?}{terminal}").contains(KEY));
    Hosted { ran, terminal, seen }
}

/// Answers each request the client leaves, until the turns or the run are over.
fn serve(dir: &Path, turns: Vec<Value>, answer: fn(Value, &[Value]) -> String) {
    for (n, turn) in (1..).zip(turns) {
        let request: PathBuf = dir.join(format!("request.{n}"));
        while !request.exists() {
            if dir.join("over").exists() {
                return;
            }
            thread::sleep(Duration::from_millis(2));
        }
        let sent = fs::read_to_string(request).unwrap();
        let body = sent.lines().find_map(|line| line.strip_prefix("data-raw = \"")?.strip_suffix('"')).unwrap();
        let body: Value = serde_json::from_str(&unquoted(body)).unwrap();
        let whole = dir.join("replying");
        fs::write(&whole, answer(turn, body["messages"].as_array().unwrap())).unwrap();
        fs::rename(whole, dir.join(format!("reply.{n}"))).unwrap();
    }
}

/// A quoted value as the client reads it.
fn unquoted(value: &str) -> String {
    let mut chars = value.chars();
    let mut plain = String::new();
    while let Some(c) = chars.next() {
        plain.push(if c == '\\' { chars.next().unwrap() } else { c });
    }
    plain
}

#[test]
fn the_client_is_told_its_limits_on_a_fixed_command_line() {
    let run = draw(DRAW_LINE, |_| ());
    assert!(run.ran.2);
    assert_eq!(run.seen.len(), 3);
    for (seen, _) in &run.seen {
        // First, or the client reads the person's own settings.
        assert!(seen.starts_with("--disable\n"), "{seen}");
        assert!(seen.contains("\n--proto\n=https\n--max-time\n"), "{seen}");
        assert!(!seen.contains("LUDWIG_MODEL_KEY"), "{seen}");
    }
}

#[test]
fn a_server_that_repeats_the_key_does_not_put_it_in_the_record() {
    let script = json!({"task": "Draw a line.", "turns": [{}], "approvals": []});
    let refusal = |_, _: &[Value]| {
        format!("HTTP/1.1 401 No\r\n\r\n{}", json!({"error": {"message": format!("unknown key {KEY}")}}))
    };
    let run = run(&script, refusal, |_| ());
    let (_, events, ok) = &run.ran;
    assert!(!ok);
    let told = format!("{events:?}{}", run.terminal);
    assert!(told.contains("HTTP 401: unknown key [key]"), "{told}");
}

#[test]
fn a_hosted_model_needs_its_key_before_the_book_is_opened() {
    let output = Command::new(env!("CARGO_BIN_EXE_ludwig"))
        .args(["draft", "agent", "no-such-book.json", "--model", "m", "--url", URL, "--task", "t"])
        .env_remove("LUDWIG_MODEL_KEY")
        .output()
        .unwrap();
    assert!(!output.status.success());
    let why = String::from_utf8(output.stderr).unwrap();
    assert!(why.contains("a hosted model needs its key in LUDWIG_MODEL_KEY"), "{why}");
}
