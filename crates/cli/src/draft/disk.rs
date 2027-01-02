//! A drawing's file as the command line reads and writes it: Ludwig's own (`.mies`, `ludwig_book::file`), or a text for a file of
//! another name, as every book was before.

use ludwig_agent::rules;
use ludwig_book::file::{self, File, Part};
use ludwig_book::format::{SAVED_COMMITS, Texts};
use ludwig_book::model::Book;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::path::Path;

/// The part that keeps what this program last saved.
const SAVES: &str = "host/saves.json";
const RECEIPT_LIMIT: usize = 64;

/// A file's bytes taken apart, whichever form they have, and its book.
pub fn whole(bytes: &[u8]) -> Result<(File<'_>, Book), String> {
    let file = file::read(bytes).map_err(|e| e.to_string())?;
    let book = Book::from_json(&file.book).map_err(|e| e.to_string())?;
    Ok((file, book))
}

/// Whether the file at `path` is Ludwig's own kind. A book alone, under another name, stays a text that any tool compares.
fn own(path: &Path, parts: &[Part<'_>], packed: bool) -> bool {
    packed || !parts.is_empty() || path.extension().is_some_and(|e| e.eq_ignore_ascii_case("mies"))
}

/// The bytes of a file at `path`.
pub fn encode(path: &Path, file: File<'_>) -> Result<Vec<u8>, String> {
    if own(path, &file.parts, file.packed) {
        return file.write().map_err(|e| e.to_string());
    }
    Ok(file.book.into_owned().into_bytes())
}

/// What stands beside the book in the file it was read from.
#[derive(Clone, Default)]
pub struct Beside {
    parts: Vec<Part<'static>>,
    /// It came packed, so it is saved so.
    packed: bool,
    receipts: Vec<Receipt>,
}

/// A commit this program saved, so that the same one asked for again is not made twice.
#[derive(Clone, Deserialize, Serialize)]
struct Receipt {
    proposal: String,
    revision: u64,
}

impl Beside {
    /// The book's text in a file's bytes, and what stands beside it.
    pub fn read(bytes: &[u8]) -> Result<(String, Self), String> {
        #[derive(Deserialize)]
        struct InText {
            #[serde(default, rename = "ludwig_saved_commits")]
            receipts: Vec<Receipt>,
        }
        let File { book, parts, packed } = file::read(bytes).map_err(|e| e.to_string())?;
        let mut parts: Vec<_> =
            parts.into_iter().map(|p| Part { bytes: Cow::Owned(p.bytes.into_owned()), ..p }).collect();
        let odd = |e| format!("reading what the file says of its last saves: {e}");
        let mut receipts = match parts.iter().position(|p| p.name == SAVES) {
            Some(i) => serde_json::from_slice(&parts.remove(i).bytes).map_err(odd)?,
            None => serde_json::from_str::<InText>(&book).map_err(odd)?.receipts,
        };
        receipts.drain(..receipts.len().saturating_sub(RECEIPT_LIMIT));
        Ok((book.into_owned(), Self { parts, packed, receipts }))
    }

    /// What holds for the project, for an agent.
    pub fn rules(&self) -> Vec<String> {
        self.parts.iter().find(|p| p.name == rules::PART).map_or_else(Vec::new, |p| rules::read(&p.bytes))
    }

    pub fn add(&mut self, id: &str, revision: u64) {
        if self.receipts.len() == RECEIPT_LIMIT {
            self.receipts.remove(0);
        }
        self.receipts.push(Receipt { proposal: id.to_owned(), revision });
    }

    pub fn revision(&self, id: &str) -> Option<u64> {
        self.receipts.iter().rev().find(|r| r.proposal == id).map(|r| r.revision)
    }

    /// The bytes of the file at `path` with `book` in it, whose sheets `texts` has as the last save wrote them.
    pub fn encode(&self, path: &Path, book: &Book, texts: &mut Texts) -> Result<Vec<u8>, String> {
        let receipts = serde_json::to_string(&self.receipts).expect("receipts are plain data");
        let text = book.saved_again(texts);
        if !own(path, &self.parts, self.packed) {
            let fields = text.strip_suffix('}').expect("the book codec writes an object");
            return Ok(format!("{fields},\"{SAVED_COMMITS}\":{receipts}}}\n").into_bytes());
        }
        let mut file = File { book: Cow::Owned(text), parts: self.parts.clone(), packed: self.packed };
        let (name, kind) = (SAVES.to_owned(), "application/json".to_owned());
        file.parts.push(Part { name, kind, bytes: Cow::Owned(receipts.into_bytes()) });
        file.write().map_err(|e| e.to_string())
    }
}
