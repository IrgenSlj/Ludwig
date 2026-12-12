//! `ludwig.sketch/1`: a book as JSON. Field order is fixed, so the same book always writes the same bytes.

use std::collections::HashSet;

use crate::model::{Book, FORMAT};

/// Why a file was refused.
#[derive(Debug)]
pub enum FormatError {
    Json(serde_json::Error),
    /// The `format` field names another format or version.
    Format(String),
    DuplicateId(String),
}

impl std::fmt::Display for FormatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FormatError::Json(e) => write!(f, "not a sketchbook: {e}"),
            FormatError::Format(v) => write!(f, "expected {FORMAT}, found {v:?}"),
            FormatError::DuplicateId(id) => write!(f, "id {id:?} appears twice"),
        }
    }
}

impl std::error::Error for FormatError {}

impl Book {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("a book always serialises")
    }

    /// Reads a book; order keys are checked as they are read, ids for uniqueness after.
    pub fn from_json(text: &str) -> Result<Book, FormatError> {
        let mut book: Book = serde_json::from_str(text).map_err(FormatError::Json)?;
        if book.format != FORMAT {
            return Err(FormatError::Format(book.format));
        }
        let mut sheets = HashSet::new();
        for s in &book.sheets {
            if !sheets.insert(&s.head.meta.id) {
                return Err(FormatError::DuplicateId(s.head.meta.id.clone()));
            }
            let mut items = HashSet::new();
            if let Some(i) = s.items.iter().find(|i| !items.insert(&i.meta.id)) {
                return Err(FormatError::DuplicateId(i.meta.id.clone()));
            }
        }
        book.sort();
        Ok(book)
    }
}
