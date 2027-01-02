//! The saved drawing document shared by the direct and MCP hosts.

use super::disk::Beside;
use super::fail::{Done, Fail};
use ludwig_agent::pad::PadDocument;
use ludwig_agent::port::{Document, Inspection, Measured, Proposed, Query, Refusal, Row, Scope};
use ludwig_book::edit::Follower;
use ludwig_book::format::Texts;
use ludwig_local::saved_file::{ReplaceError, SavedFile};
use ludwig_sketchbook::pad::{Command, Config, Pad};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use serde_json::Value;
use std::hash::{BuildHasher, RandomState};
use std::io;
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const CHANGED: &str = "the book changed on disk and was read again: inspect, then propose again";

/// No file is there: the command that makes one.
pub(super) fn missing(path: &Path) -> String {
    format!("missing book {path:?}: `ludwig draft new {path:?}` makes an empty one")
}

pub(super) fn with_book<T>(path: &str, host: impl FnOnce(&mut dyn Document) -> Done<T>) -> Done<T> {
    let file = SavedFile::new(Path::new(path)).map_err(|e| Fail::file(format!("opening {path:?}: {e}")))?;
    let known = file.read().map_err(|e| Fail::file(format!("reading {path:?}: {e}")))?;
    let known = known.ok_or_else(|| Fail::file(missing(Path::new(path))))?;
    let odd = |why| Fail::file(format!("{path:?}: {why}"));
    let (book, beside) = Beside::read(&known).map_err(odd)?;
    let (mut pad, began) = (pad(), Instant::now());
    load(&mut pad, book).map_err(odd)?;
    let mut doc = PadDocument::new(&mut pad);
    doc.hold(beside.rules());
    let mut book = FileBook {
        doc,
        began,
        file,
        known,
        beside,
        texts: Texts::default(),
        sheets_base: None,
        items_base: None,
        parts_base: None,
        layers_base: None,
        levels_base: None,
    };
    host(&mut book)
}

/// What cuts the views of a book: our own engine.
pub(super) fn follower() -> Follower {
    ludwig_engine::cut::follower(Box::new(ludwig_kernel::SolidKernel::default()))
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
    pad.follow_with(follower());
    // A host with no screen: the view only sets the scale a path records for its pen.
    pad.command(Command::Resize { width: 800.0, height: 600.0, from: None }).expect("a view has a size");
    pad
}

/// A pad session backed by one saved book. Commit checks the disk base while holding the save lock.
struct FileBook<'a> {
    doc: PadDocument<'a>,
    /// When the session began: its clock goes by input, and here is none.
    began: Instant,
    file: SavedFile,
    known: Vec<u8>,
    beside: Beside,
    /// The sheets as the last save wrote them.
    texts: Texts,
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
        let odd = |why| refuse("file_changed", format!("the book changed on disk and does not read: {why}"));
        let (book, beside) = Beside::read(&now).map_err(odd)?;
        reload(self.doc.pad_mut(), book).map_err(odd)?;
        self.known = now;
        self.doc.hold(beside.rules());
        self.beside = beside;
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

    fn sheet(&self) -> String {
        self.doc.sheet()
    }

    fn inspect(&mut self, query: Query<'_>) -> Result<Inspection, Refusal> {
        self.reread()?;
        let (base, offset) = match query {
            Query::Sheets { offset } => (&mut self.sheets_base, offset),
            Query::Items { offset } | Query::Like { offset, solids: false, .. } => (&mut self.items_base, offset),
            Query::Parts { offset, .. } | Query::Like { offset, .. } => (&mut self.parts_base, offset),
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
        if self.beside.revision(id).is_none() {
            return Ok(None);
        }
        let lock = self.file.lock().map_err(save_failed)?;
        self.reread()?;
        let revision = self.beside.revision(id);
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
        self.doc.pad_mut().now(self.began.elapsed().as_secs_f64() * 1000.0);
        let revision = self.doc.commit(scope, id)?;
        let mut beside = self.beside.clone();
        beside.add(id, revision);
        let saved = beside.encode(self.file.path(), self.doc.pad().book(), &mut self.texts);
        let saved = saved.and_then(|bytes| match lock.replace(&bytes) {
            Ok(()) => Ok((bytes, None)),
            Err(ReplaceError::After(e)) => Ok((bytes, Some(e))),
            Err(ReplaceError::Before(e)) => Err(e.to_string()),
        });
        let (bytes, sync_error) = match saved {
            Ok(saved) => saved,
            Err(why) => {
                let (book, _) = Beside::read(&self.known).expect("the last file read or written reads again");
                reload(self.doc.pad_mut(), book).expect("the last book read or written reads again");
                return Err(save_failed(why));
            }
        };
        self.known = bytes;
        self.beside = beside;
        sync_error.map_or(Ok(revision), |e| Err(save_uncertain(e)))
    }
}

fn save_failed(error: impl std::fmt::Display) -> Refusal {
    refuse("save_failed", format!("the book could not be saved: {error}"))
}

fn save_uncertain(error: io::Error) -> Refusal {
    refuse("save_uncertain", format!("the book was replaced but its directory could not be synced: {error}"))
}

/// Loads a book and goes to the top sheet's home: loading leaves the view as it was, and a line takes its width from it.
fn load(pad: &mut Pad, book: String) -> Result<(), String> {
    pad.command(Command::Load { book }).and_then(|_| pad.command(Command::Home)).map(drop).map_err(|e| e.to_string())
}

/// Loads the book again and stays on the sheet worked on, or on the top one when that is gone.
fn reload(pad: &mut Pad, book: String) -> Result<(), String> {
    let on = pad.active_sheet().0.clone();
    load(pad, book)?;
    let _ = pad.command(Command::Select { sheet: on });
    Ok(())
}

fn refuse(code: &'static str, message: impl Into<String>) -> Refusal {
    Refusal { code, message: message.into(), step: None }
}
