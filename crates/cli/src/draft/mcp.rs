//! `ludwig draft mcp BOOK`: the agent's tools over MCP on stdio, drawing on a saved book. Standard output carries
//! protocol lines only; what the host has to say goes to standard error.

use ludwig_agent::pad::PadDocument;
use ludwig_agent::port::{Document, Inspection, Measured, Proposed, Query, Refusal, Row, Scope};
use ludwig_mcp::{Approval, Server};
use ludwig_preview::saved_file::{ReplaceError, SavedFile};
use ludwig_sketchbook::model::Book;
use ludwig_sketchbook::pad::{Command, Config, Pad};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::hash::{BuildHasher, RandomState};
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const CHANGED: &str = "the book changed on disk and was read again: inspect, then propose again";
const RECEIPT_LIMIT: usize = 64;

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
    let receipts = Receipts::read(&known).map_err(|e| format!("{path:?}: {}", e.message))?;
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
    let mut book =
        FileBook { doc: PadDocument::new(&mut pad), file, known, receipts, sheets_base: None, items_base: None };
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
    receipts: Receipts,
    sheets_base: Option<u64>,
    items_base: Option<u64>,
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
        let receipts = Receipts::read(&now)?;
        load(self.doc.pad_mut(), &now)
            .map_err(|why| refuse("file_changed", format!("the book changed on disk and does not read: {why}")))?;
        self.known = now;
        self.receipts = receipts;
        Ok(true)
    }
}

impl Document for FileBook<'_> {
    fn rows(&self) -> Vec<Row> {
        self.doc.rows()
    }

    fn inspect(&mut self, query: Query<'_>) -> Result<Inspection, Refusal> {
        self.reread()?;
        let (base, offset) = match query {
            Query::Sheets { offset } => (&mut self.sheets_base, offset),
            Query::Items { offset } => (&mut self.items_base, offset),
            Query::Item { .. } => return self.doc.inspect(query),
        };
        if offset > 0 && base.is_some_and(|revision| revision != self.doc.pad().revision()) {
            return Err(refuse("file_changed", "the book changed since the first page: inspect from offset 0"));
        }
        let result = self.doc.inspect(query)?;
        *base = Some(result.scope.revision);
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

    fn receipt(&mut self, id: &str) -> Result<Option<u64>, Refusal> {
        if self.doc.pad().proposal().is_some_and(|p| p.id == id) {
            return Ok(None);
        }
        self.reread()?;
        if self.receipts.revision(id).is_none() {
            return Ok(None);
        }
        let lock = self.file.lock().map_err(save_failed)?;
        self.reread()?;
        let revision = self.receipts.revision(id);
        if revision.is_some() {
            lock.sync_directory().map_err(save_uncertain)?;
        }
        Ok(revision)
    }

    fn commit(&mut self, scope: &Scope, id: &str) -> Result<u64, Refusal> {
        let lock = self.file.lock().map_err(save_failed)?;
        if self.reread()? {
            return Err(refuse("file_changed", CHANGED));
        }
        let revision = self.doc.commit(scope, id)?;
        let mut receipts = self.receipts.clone();
        receipts.add(id, revision);
        let text = receipts.encode(self.doc.pad().book());
        let sync_error = match lock.replace(text.as_bytes()) {
            Ok(()) => None,
            Err(ReplaceError::After(e)) => Some(e),
            Err(ReplaceError::Before(e)) => {
                load(self.doc.pad_mut(), &self.known).expect("the last book read or written reads again");
                return Err(save_failed(e));
            }
        };
        self.known = text.into_bytes();
        self.receipts = receipts;
        sync_error.map_or(Ok(revision), |e| Err(save_uncertain(e)))
    }
}

/// Native save metadata in the same JSON object as the book. Plain book readers ignore the field.
#[derive(Clone, Deserialize, Serialize)]
struct Receipts {
    #[serde(default, rename = "ludwig_saved_commits")]
    entries: Vec<Receipt>,
}

#[derive(Clone, Deserialize, Serialize)]
struct Receipt {
    proposal: String,
    revision: u64,
}

impl Receipts {
    fn read(bytes: &[u8]) -> Result<Self, Refusal> {
        let mut receipts: Self = serde_json::from_slice(bytes)
            .map_err(|e| refuse("file_changed", format!("reading the book's save receipts: {e}")))?;
        if receipts.entries.len() > RECEIPT_LIMIT {
            receipts.entries.drain(..receipts.entries.len() - RECEIPT_LIMIT);
        }
        Ok(receipts)
    }

    fn add(&mut self, id: &str, revision: u64) {
        if self.entries.len() == RECEIPT_LIMIT {
            self.entries.remove(0);
        }
        self.entries.push(Receipt { proposal: id.to_owned(), revision });
    }

    fn revision(&self, id: &str) -> Option<u64> {
        self.entries.iter().rev().find(|r| r.proposal == id).map(|r| r.revision)
    }

    fn encode(&self, book: &Book) -> String {
        let text = book.to_json();
        let book_fields = text.strip_suffix('}').expect("the book codec writes an object");
        let receipts = serde_json::to_string(self).expect("save receipts serialize");
        format!("{book_fields},{}\n", &receipts[1..])
    }
}

fn save_failed(error: io::Error) -> Refusal {
    refuse("save_failed", format!("the book could not be saved: {error}"))
}

fn save_uncertain(error: io::Error) -> Refusal {
    refuse("save_uncertain", format!("the book was replaced but its directory could not be synced: {error}"))
}

fn load(pad: &mut Pad, bytes: &[u8]) -> Result<(), String> {
    let book = std::str::from_utf8(bytes).map_err(|_| "the book is not UTF-8 text".to_owned())?;
    pad.command(Command::Load { book: book.to_owned() }).map(drop).map_err(|e| e.to_string())
}

fn refuse(code: &'static str, message: impl Into<String>) -> Refusal {
    Refusal { code, message: message.into() }
}
