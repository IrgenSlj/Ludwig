//! Transcripts replayed to the byte (`fixtures/mcp/*.txt`): `->` a client line, `<-` the server's answer to the
//! line before it, `#` a note, `---` a new connection on a new book. A client line with no `<-` after it gets no
//! answer. `BLESS=1` rewrites the answers.

use ludwig_agent::pad::PadDocument;
use ludwig_mcp::{Approval, Server};
use ludwig_sketchbook::pad::{Command, Config, Pad};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use std::path::Path;

fn pad() -> Pad {
    let catalogue = Catalogue::with(&ludwig_drafting::ENTRIES);
    let mut pad = Pad::new(Config { project: "test".into(), seed: 7, epoch_ms: 1.0e12, catalogue });
    pad.command(Command::Resize { width: 800.0, height: 600.0, from: None }).unwrap();
    pad
}

fn replay(name: &str, approval: Approval) {
    replay_with(name, || Server::new(&ludwig_drafting::ARGUMENTS, approval));
}

fn replay_with(name: &str, server: impl Fn() -> Server) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/mcp").join(name);
    let text = std::fs::read_to_string(&path).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    let (mut blessed, mut wrong) = (String::new(), Vec::new());
    let mut start = 0;
    for connection in text.split("\n---\n") {
        let mut pad = pad();
        let mut doc = PadDocument::new(&mut pad);
        let mut server = server();
        let end = start + connection.lines().count();
        for i in start..end {
            let line = lines[i];
            if line.starts_with("<- ") {
                continue;
            }
            blessed.push_str(line);
            blessed.push('\n');
            let Some(sent) = line.strip_prefix("-> ") else { continue };
            let answer = server.handle(&mut doc, sent);
            let expected = lines.get(i + 1).and_then(|l| l.strip_prefix("<- "));
            if let Some(answer) = &answer {
                assert!(!answer.contains('\n'), "an answer is one line");
                blessed.push_str("<- ");
                blessed.push_str(answer);
                blessed.push('\n');
            }
            if answer.as_deref() != expected {
                wrong.push(format!("line {}: {sent}\n  expected {expected:?}\n  got      {answer:?}", i + 1));
            }
        }
        if end < lines.len() {
            blessed.push_str("---\n");
        }
        start = end + 1;
    }
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(&path, blessed).unwrap();
    } else {
        assert!(wrong.is_empty(), "{name}:\n{}", wrong.join("\n"));
    }
}

#[test]
fn a_line_is_drawn_over_the_protocol() {
    replay("line.txt", Approval::Checked);
}

#[test]
fn a_face_is_measured_over_the_protocol() {
    replay("area.txt", Approval::Checked);
}

#[test]
fn a_face_is_hatched_in_a_material_over_the_protocol() {
    replay("section.txt", Approval::Checked);
}

#[test]
fn a_wall_is_dimensioned_and_moved_over_the_protocol() {
    replay("dimension.txt", Approval::Checked);
}

#[test]
fn malformed_messages_and_unknown_names_are_protocol_errors() {
    replay("errors.txt", Approval::Checked);
}

#[test]
fn versions_are_negotiated_and_framed() {
    replay("versions.txt", Approval::Checked);
}

#[test]
fn a_read_only_connection_serves_no_commit() {
    replay("read-only.txt", Approval::Propose);
}

#[test]
fn an_asking_connection_commits_on_the_persons_yes() {
    replay("ask.txt", Approval::Ask);
}

#[test]
fn a_deletion_waits_for_the_person_whatever_the_setting() {
    replay("delete.txt", Approval::Checked);
}

#[test]
fn the_stateless_version_needs_no_handshake() {
    replay("stateless.txt", Approval::Checked);
}

#[test]
fn a_stateless_commit_asks_the_person_in_its_answer() {
    replay("stateless-ask.txt", Approval::Ask);
}

/// OC11f: each answer gives the next call its revision and sheet.
#[test]
fn a_step_is_drawn_in_one_call() {
    replay_with("draw.txt", || Server::new(&ludwig_drafting::ARGUMENTS, Approval::Checked).in_one());
}

/// The calls of the night of 1 January that failed or came twice (V463).
#[test]
fn what_took_two_calls_takes_one() {
    replay_with("one-call.txt", || Server::new(&ludwig_drafting::ARGUMENTS, Approval::Checked).in_one());
}

#[test]
fn what_an_agent_reads_says_what_it_means() {
    replay_with("plain-words.txt", || Server::new(&ludwig_drafting::ARGUMENTS, Approval::Checked).in_one());
}

#[test]
fn a_step_in_one_call_waits_for_the_persons_yes() {
    replay_with("draw-ask.txt", || Server::new(&ludwig_drafting::ARGUMENTS, Approval::Ask).in_one());
}
