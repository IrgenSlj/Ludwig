//! `ludwig draft mcp BOOK`: the agent's tools over MCP on stdio, drawing on a saved book. Standard output carries
//! protocol lines only; what the host has to say goes to standard error.

use super::book::with_book;
use ludwig_mcp::{Approval, Server};
use std::io;

pub fn run(args: &[String]) -> Result<(), String> {
    let Some((path, mut rest)) = args.split_first() else { return Err(super::USAGE.to_owned()) };
    let (mut approval, mut one) = (Approval::Checked, true);
    while let [flag, value, after @ ..] = rest {
        match flag.as_str() {
            "--approve" => approval = self::approval(value)?,
            "--steps" => one = self::one(value)?,
            _ => return Err(super::USAGE.to_owned()),
        }
        rest = after;
    }
    if !rest.is_empty() {
        return Err(super::USAGE.to_owned());
    }
    if path == "-" {
        return Err("draft mcp needs a book file: standard input carries the protocol".into());
    }
    with_book(path, |book| {
        let server = Server::new(&ludwig_drafting::ARGUMENTS, approval);
        let mut server = if one { server.in_one() } else { server };
        let commits = match approval {
            Approval::Checked => "commits checked proposals",
            Approval::Ask => "commits checked proposals the person says yes to",
            Approval::Propose => "only proposes and never commits",
            Approval::Window => return Err("draft mcp has no window: --approve takes checked, ask or propose".into()),
        };
        eprintln!("ludwig: {path} over MCP on stdio, one message a line; {commits}");
        ludwig_mcp::serve(&mut server, book, io::stdin().lock(), io::stdout().lock())
            .map_err(|e| format!("draft mcp: {e}"))
    })
}

/// Whether an agent draws a step in one call, or proposes it and commits it in two.
pub(super) fn one(steps: &str) -> Result<bool, String> {
    match steps {
        "one" => Ok(true),
        "two" => Ok(false),
        _ => Err(format!("--steps takes one or two, got {steps:?}")),
    }
}

pub(super) fn approval(mode: &str) -> Result<Approval, String> {
    match mode {
        "window" => Ok(Approval::Window),
        "checked" => Ok(Approval::Checked),
        "ask" => Ok(Approval::Ask),
        "propose" => Ok(Approval::Propose),
        _ => Err(format!("--approve takes window (of an open drawing), checked, ask or propose, got {mode:?}")),
    }
}
