//! The saved drawing document shared by the direct and MCP hosts.

use ludwig_agent::pad::PadDocument;
use ludwig_agent::port::{Document, Inspection, Measured, Proposed, Query, Refusal, Row, Scope};
use ludwig_book::model::Book;
use ludwig_local::saved_file::{ReplaceError, SavedFile};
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

pub(super) fn with_book<T>(path: &str, host: impl FnOnce(&mut dyn Document) -> Result<T, String>) -> Result<T, String> {
    let file = SavedFile::new(Path::new(path)).map_err(|e| format!("opening {path:?}: {e}"))?;
    let known =
        file.read().map_err(|e| format!("reading {path:?}: {e}"))?.ok_or_else(|| format!("missing book {path:?}"))?;
    let receipts = Receipts::read(&known).map_err(|e| format!("{path:?}: {}", e.message))?;
    let mut pad = pad();
    load(&mut pad, &known).map_err(|why| format!("{path:?}: {why}"))?;
    let mut book = FileBook {
        doc: PadDocument::new(&mut pad),
        file,
        known,
        receipts,
        sheets_base: None,
        items_base: None,
        parts_base: None,
        layers_base: None,
        levels_base: None,
    };
    host(&mut book)
}

/// An empty pad session with the drafting rows.
pub(super) fn pad() -> Pad {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let config = Config {
        project: String::new(),
        seed: RandomState::new().hash_one((now, std::process::id())) as u32,
        epoch_ms: now.as_secs_f64() * 1000.0,
        catalogue: Catalogue::with(&ludwig_drafting::ENTRIES),
    };
    let mut pad = Pad::new(config);
    pad.follow_with(ludwig_engine::cut::follower(Box::new(ludwig_kernel::SolidKernel::default())));
    // A host with no screen: the view only sets the scale a path records for its pen.
    pad.command(Command::Resize { width: 800.0, height: 600.0, from: None }).expect("a view has a size");
    pad
}

/// A pad session backed by one saved book. Commit checks the disk base while holding the save lock.
struct FileBook<'a> {
    doc: PadDocument<'a>,
    file: SavedFile,
    known: Vec<u8>,
    receipts: Receipts,
    sheets_base: Option<u64>,
    items_base: Option<u64>,
    parts_base: Option<u64>,
    layers_base: Option<u64>,
    levels_base: Option<u64>,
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
        reload(self.doc.pad_mut(), &now)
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

    fn open(&mut self, sheet: &str) -> Result<(), Refusal> {
        self.reread()?;
        self.doc.open(sheet)
    }

    fn inspect(&mut self, query: Query<'_>) -> Result<Inspection, Refusal> {
        self.reread()?;
        let (base, offset) = match query {
            Query::Sheets { offset } => (&mut self.sheets_base, offset),
            Query::Items { offset } => (&mut self.items_base, offset),
            Query::Parts { offset, .. } => (&mut self.parts_base, offset),
            Query::Levels { offset } => (&mut self.levels_base, offset),
            Query::Layers { offset } => (&mut self.layers_base, offset),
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
                reload(self.doc.pad_mut(), &self.known).expect("the last book read or written reads again");
                return Err(save_failed(e));
            }
        };
        self.known = text.into_bytes();
        self.receipts = receipts;
        sync_error.map_or(Ok(revision), |e| Err(save_uncertain(e)))
    }
}

/// Native save metadata in the same JSON object as the book, under `ludwig_book::format::SAVED_COMMITS`, which readers of the
/// book set aside.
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

/// Loads the book again and stays on the sheet worked on, or on the top one when that is gone.
fn reload(pad: &mut Pad, bytes: &[u8]) -> Result<(), String> {
    let on = pad.active_sheet().0.clone();
    load(pad, bytes)?;
    let _ = pad.command(Command::Select { sheet: on });
    Ok(())
}

fn refuse(code: &'static str, message: impl Into<String>) -> Refusal {
    Refusal { code, message: message.into() }
}
