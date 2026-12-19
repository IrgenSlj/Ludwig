//! `ludwig draft mcp BOOK`: the agent's tools over MCP on stdio, drawing on a saved book. Standard output carries
//! protocol lines only; what the host has to say goes to standard error.

use ludwig_agent::pad::PadDocument;
use ludwig_agent::port::{Document, Inspection, Measured, Proposed, Query, Refusal, Row, Scope};
use ludwig_mcp::{Approval, Server};
use ludwig_sketchbook::pad::{Command, Config, Pad};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use serde_json::Value;
use std::fs;
use std::hash::{BuildHasher, RandomState};
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const CHANGED: &str = "the book changed on disk and was read again: inspect, then propose again";

pub fn run(args: &[String]) -> Result<(), String> {
    let (path, approval) = match args {
        [path] => (path, Approval::Checked),
        [path, flag, mode] if flag == "--approve" => (path, approval(mode)?),
        _ => return Err(super::USAGE.to_owned()),
    };
    if path == "-" {
        return Err("draft mcp needs a book file: standard input carries the protocol".into());
    }
    let known = fs::read(path).map_err(|e| format!("reading {path:?}: {e}"))?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let config = Config {
        project: String::new(),
        seed: RandomState::new().hash_one((now, std::process::id())) as u32,
        epoch_ms: now.as_secs_f64() * 1000.0,
        catalogue: Catalogue::with(&ludwig_drafting::ENTRIES),
    };
    let mut pad = Pad::new(config);
    // A host with no screen: the view only sets the scale a path records for its pen.
    pad.command(Command::Resize { width: 800.0, height: 600.0 }).map_err(|e| e.to_string())?;
    load(&mut pad, &known).map_err(|why| format!("{path:?}: {why}"))?;
    let mut book = FileBook { doc: PadDocument::new(&mut pad), path: PathBuf::from(path), known };
    let mut server = Server::new(&ludwig_drafting::ARGUMENTS, approval);
    let commits = match approval {
        Approval::Checked => "commits checked proposals",
        Approval::Ask => "commits checked proposals the person says yes to",
        Approval::Never => "never commits",
    };
    eprintln!("ludwig: {path} over MCP on stdio, one message a line; {commits}");
    ludwig_mcp::serve(&mut server, &mut book, io::stdin().lock(), io::stdout().lock())
        .map_err(|e| format!("draft mcp: {e}"))
}

fn approval(mode: &str) -> Result<Approval, String> {
    match mode {
        "checked" => Ok(Approval::Checked),
        "ask" => Ok(Approval::Ask),
        "never" => Ok(Approval::Never),
        _ => Err(format!("--approve takes checked, ask or never, got {mode:?}")),
    }
}

/// A pad session backed by one saved book. Inspection reads the session snapshot. Measure, propose and
/// commit check the file for intervening edits. Concurrent writers can still race between that check and
/// replacement and share a temporary path. PLAN V51.4 covers the transaction and fresh inspection.
struct FileBook<'a> {
    doc: PadDocument<'a>,
    path: PathBuf,
    known: Vec<u8>,
}

impl FileBook<'_> {
    /// Reads the book again when the file changed: true when it did.
    fn reread(&mut self) -> Result<bool, Refusal> {
        let now = fs::read(&self.path).map_err(|e| refuse("file_unreadable", format!("reading the book: {e}")))?;
        if now == self.known {
            return Ok(false);
        }
        load(self.doc.pad_mut(), &now)
            .map_err(|why| refuse("file_changed", format!("the book changed on disk and does not read: {why}")))?;
        self.known = now;
        Ok(true)
    }

    fn save(&mut self) -> io::Result<()> {
        let text = self.doc.pad().book().to_json() + "\n";
        let mut name = self.path.file_name().unwrap_or_default().to_owned();
        name.push(".tmp");
        let tmp = self.path.with_file_name(name);
        let mut file = fs::File::create(&tmp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&tmp, &self.path)?;
        self.known = text.into_bytes();
        Ok(())
    }
}

impl Document for FileBook<'_> {
    fn rows(&self) -> Vec<Row> {
        self.doc.rows()
    }

    fn inspect(&self, query: Query<'_>) -> Result<Inspection, Refusal> {
        self.doc.inspect(query)
    }

    fn measure(&mut self, scope: &Scope, row: &str, args: &Value) -> Result<Measured, Refusal> {
        if self.reread()? {
            return Err(refuse("file_changed", CHANGED));
        }
        self.doc.measure(scope, row, args)
    }

    fn propose(&mut self, scope: &Scope, request: &Value) -> Result<Proposed, Refusal> {
        if self.reread()? {
            return Err(refuse("file_changed", CHANGED));
        }
        self.doc.propose(scope, request)
    }

    fn commit(&mut self, scope: &Scope, id: &str) -> Result<u64, Refusal> {
        if self.reread()? {
            return Err(refuse("file_changed", CHANGED));
        }
        let revision = self.doc.commit(scope, id)?;
        if let Err(e) = self.save() {
            // The book in memory goes back to the file, so the two never differ.
            load(self.doc.pad_mut(), &self.known).expect("the last book read or written reads again");
            return Err(refuse("save_failed", format!("the book could not be saved, so nothing is committed: {e}")));
        }
        Ok(revision)
    }
}

fn load(pad: &mut Pad, bytes: &[u8]) -> Result<(), String> {
    let book = std::str::from_utf8(bytes).map_err(|_| "the book is not UTF-8 text".to_owned())?;
    pad.command(Command::Load { book: book.to_owned() }).map(drop).map_err(|e| e.to_string())
}

fn refuse(code: &'static str, message: impl Into<String>) -> Refusal {
    Refusal { code, message: message.into() }
}
