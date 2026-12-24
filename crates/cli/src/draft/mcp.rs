//! `ludwig draft mcp BOOK`: the agent's tools over MCP on stdio, drawing on a saved book. Standard output carries
//! protocol lines only; what the host has to say goes to standard error.

use super::book::with_book;
use ludwig_mcp::{Approval, Server};
use std::io;

pub fn run(args: &[String]) -> Result<(), String> {
    let (path, approval) = match args {
        [path] => (path, Approval::Checked),
        [path, flag, mode] if flag == "--approve" => (path, approval(mode)?),
        _ => return Err(super::USAGE.to_owned()),
    };
    if path == "-" {
        return Err("draft mcp needs a book file: standard input carries the protocol".into());
    }
    with_book(path, |book| {
        let mut server = Server::new(&ludwig_drafting::ARGUMENTS, approval);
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

pub(super) fn approval(mode: &str) -> Result<Approval, String> {
    match mode {
        "window" => Ok(Approval::Window),
        "checked" => Ok(Approval::Checked),
        "ask" => Ok(Approval::Ask),
        "propose" => Ok(Approval::Propose),
        _ => Err(format!("--approve takes window (of an open drawing), checked, ask or propose, got {mode:?}")),
    }
}
