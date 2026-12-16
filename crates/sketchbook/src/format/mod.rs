//! `ludwig.sketch/1`: a book as JSON. Field order is fixed, so the same book always writes the same bytes. The
//! forms of the records are in [`records`].

mod fill;
mod records;

use crate::json;
use crate::model::{Book, FORMAT};

/// Why a file was refused.
#[derive(Debug)]
pub enum FormatError {
    Json(json::Error),
    /// The `format` field names another format or version.
    Format(String),
    DuplicateId(String),
}

impl std::fmt::Display for FormatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FormatError::Json(e) => write!(f, "not a sketchbook: {e}"),
            FormatError::Format(v) => write!(f, "expected {FORMAT}, found `{v}`"),
            FormatError::DuplicateId(id) => write!(f, "id `{id}` appears twice"),
        }
    }
}

impl std::error::Error for FormatError {}

impl Book {
    pub fn to_json(&self) -> String {
        json::to_string(self)
    }

    /// Reads a book; order keys are checked as they are read, ids for uniqueness after.
    pub fn from_json(text: &str) -> Result<Book, FormatError> {
        let mut book: Book = json::from_str(text).map_err(FormatError::Json)?;
        if book.format != FORMAT {
            return Err(FormatError::Format(book.format));
        }
        let twice = twice(book.sheets.iter().map(|s| s.head.meta.id.as_str()))
            .or_else(|| book.sheets.iter().find_map(|s| twice(s.items.iter().map(|i| i.meta.id.as_str()))));
        if let Some(id) = twice {
            return Err(FormatError::DuplicateId(id.to_owned()));
        }
        book.sort();
        Ok(book)
    }
}

/// An id that appears more than once, the least such in byte order.
fn twice<'a>(ids: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let mut ids: Vec<&str> = ids.collect();
    ludwig_math::sorted::sort_by(&mut ids, |a, b| a.cmp(b));
    ids.windows(2).find(|w| w[0] == w[1]).map(|w| w[0])
}

#[cfg(test)]
mod tests {
    use super::FormatError;
    use crate::model::Book;

    const BOOK: &str = include_str!("../../tests/golden/book.json");

    #[test]
    fn an_id_twice_among_sheets_or_within_one_is_refused_by_name() {
        let book = Book::from_json(BOOK).unwrap();
        let mut sheets = book.clone();
        sheets.sheets.push(sheets.sheets[0].clone());
        let id = sheets.sheets[0].head.meta.id.clone();
        assert!(matches!(Book::from_json(&sheets.to_json()), Err(FormatError::DuplicateId(d)) if d == id));

        let mut items = book;
        let s = items.sheets.iter_mut().find(|s| !s.items.is_empty()).unwrap();
        s.items.push(s.items[0].clone());
        let id = s.items[0].meta.id.clone();
        assert!(matches!(Book::from_json(&items.to_json()), Err(FormatError::DuplicateId(d)) if d == id));
    }
}
