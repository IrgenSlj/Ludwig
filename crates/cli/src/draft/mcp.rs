//! `ludwig draft mcp BOOK`: the agent's tools over MCP on stdio, drawing on a saved book. Standard output carries
//! protocol lines only; what the host has to say goes to standard error.

use super::book::with_book;
use super::fail::{Done, Fail};
use ludwig_mcp::{Approval, Server};
use std::io;

pub fn run(args: &[String]) -> Done {
    let Some((path, mut rest)) = args.split_first() else { return Err(Fail::usage("mcp")) };
    let (mut approval, mut one) = (Approval::Checked, true);
    while let [flag, value, after @ ..] = rest {
        match flag.as_str() {
            "--approve" => approval = self::approval(value)?,
            "--steps" => one = self::one(value)?,
            _ => return Err(Fail::usage("mcp")),
        }
        rest = after;
    }
    if !rest.is_empty() {
        return Err(Fail::usage("mcp"));
    }
    if path == "-" {
        return Err(Fail::wrong("draft mcp needs a book file: standard input carries the protocol"));
    }
    with_book(path, |book| {
        let server = Server::new(&ludwig_drafting::ARGUMENTS, approval);
        let mut server = if one { server.in_one() } else { server };
        let commits = match approval {
            Approval::Checked => "commits checked proposals",
            Approval::Ask => "commits checked proposals the person says yes to",
            Approval::Propose => "only proposes and never commits",
            Approval::Window => {
                return Err(Fail::wrong("draft mcp has no window: --approve takes checked, ask or propose"));
            }
        };
        eprintln!("ludwig: {path} over MCP on stdio, one message a line; {commits}");
        ludwig_mcp::serve(&mut server, book, io::stdin().lock(), io::stdout().lock())
            .map_err(|e| Fail::file(format!("draft mcp: {e}")))
    })
}

/// Whether an agent draws a step in one call, or proposes it and commits it in two.
pub(super) fn one(steps: &str) -> Done<bool> {
    match steps {
        "one" => Ok(true),
        "two" => Ok(false),
        _ => Err(Fail::wrong(format!("--steps takes one or two, got {steps:?}"))),
    }
}

pub(super) fn approval(mode: &str) -> Done<Approval> {
    match mode {
        "window" => Ok(Approval::Window),
        "checked" => Ok(Approval::Checked),
        "ask" => Ok(Approval::Ask),
        "propose" => Ok(Approval::Propose),
        _ => Err(Fail::wrong(format!(
            "--approve takes window (of an open drawing), checked, ask or propose, got {mode:?}"
        ))),
    }
}
