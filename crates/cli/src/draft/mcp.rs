//! `ludwig draft mcp BOOK`: the agent's tools over MCP on stdio, drawing on a saved book. Standard output carries
//! protocol lines only; what the host has to say goes to standard error.

use ludwig_agent::pad::PadDocument;
use ludwig_agent::port::{Document, Inspection, Measured, Proposed, Query, Refusal, Row, Scope};
use ludwig_mcp::{Approval, Server};
use ludwig_preview::saved_file::{ReplaceError, SavedFile};
use ludwig_sketchbook::pad::{Command, Config, Pad};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use serde_json::Value;
use std::hash::{BuildHasher, RandomState};
use std::io;
use std::path::Path;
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
    let file = SavedFile::new(Path::new(path)).map_err(|e| format!("opening {path:?}: {e}"))?;
    let known =
        file.read().map_err(|e| format!("reading {path:?}: {e}"))?.ok_or_else(|| format!("missing book {path:?}"))?;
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
    let mut book = FileBook { doc: PadDocument::new(&mut pad), file, known, inspected: None };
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

/// A pad session backed by one saved book. Commit checks the disk base while holding the save lock.
struct FileBook<'a> {
    doc: PadDocument<'a>,
    file: SavedFile,
    known: Vec<u8>,
    inspected: Option<u64>,
}

impl FileBook<'_> {
    /// Reads the book again when the file changed: true when it did.
    fn reread(&mut self) -> Result<bool, Refusal> {
        let now = self
            .file
            .read()
            .map_err(|e| refuse("file_unreadable", format!("reading the book: {e}")))?
            .ok_or_else(|| refuse("file_changed", "the saved book was removed"))?;
        if now == self.known {
            return Ok(false);
        }
        load(self.doc.pad_mut(), &now)
            .map_err(|why| refuse("file_changed", format!("the book changed on disk and does not read: {why}")))?;
        self.known = now;
        Ok(true)
    }
}

impl Document for FileBook<'_> {
    fn rows(&self) -> Vec<Row> {
        self.doc.rows()
    }

    fn inspect(&mut self, query: Query<'_>) -> Result<Inspection, Refusal> {
        self.reread()?;
        let later_page = matches!(query, Query::Sheets { offset } | Query::Items { offset } if offset > 0);
        if later_page && self.inspected.is_some_and(|base| base != self.doc.pad().revision()) {
            return Err(refuse("file_changed", "the book changed since the first page: inspect from offset 0"));
        }
        let result = self.doc.inspect(query)?;
        self.inspected = Some(result.scope.revision);
        Ok(result)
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
        let lock = self.file.lock().map_err(|e| refuse("save_failed", format!("locking the book: {e}")))?;
        if self.reread()? {
            return Err(refuse("file_changed", CHANGED));
        }
        let revision = self.doc.commit(scope, id)?;
        let text = self.doc.pad().book().to_json() + "\n";
        match lock.replace(text.as_bytes()) {
            Ok(()) => {
                self.known = text.into_bytes();
                Ok(revision)
            }
            Err(ReplaceError::Before(e)) => {
                load(self.doc.pad_mut(), &self.known).expect("the last book read or written reads again");
                Err(refuse("save_failed", format!("the book could not be replaced: {e}")))
            }
            Err(ReplaceError::After(e)) => {
                self.known = text.into_bytes();
                Err(refuse(
                    "save_uncertain",
                    format!("the book was replaced but its directory could not be synced: {e}"),
                ))
            }
        }
    }
}

fn load(pad: &mut Pad, bytes: &[u8]) -> Result<(), String> {
    let book = std::str::from_utf8(bytes).map_err(|_| "the book is not UTF-8 text".to_owned())?;
    pad.command(Command::Load { book: book.to_owned() }).map(drop).map_err(|e| e.to_string())
}

fn refuse(code: &'static str, message: impl Into<String>) -> Refusal {
    Refusal { code, message: message.into() }
}
