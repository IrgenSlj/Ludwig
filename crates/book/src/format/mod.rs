//! `ludwig.sketch/1`: a book as JSON. Field order is fixed, so the same book always writes the same bytes. The
//! forms of the records are in [`records`].

mod clean;
mod fill;
mod kept;
mod records;
mod samples;
mod worked;

pub use clean::{Clean, clean, in_steps};
pub use kept::Texts;

use crate::Point2;
use crate::json::{self, FromJson, Value};
use crate::model::{Body, Book, FORMAT, Item};
use crate::placed::{self, Source};
use crate::refs::Curves;
use ludwig_math::tol::Tol;

/// Beside the book's own fields: what a program that saves the file keeps of its last saves. It is no part of the drawing, and
/// that program reads it itself.
pub const SAVED_COMMITS: &str = "ludwig_saved_commits";

/// Why a file was refused.
#[derive(Debug)]
pub enum FormatError {
    Json(json::Error),
    /// The `format` field names another format or version.
    Format(String),
    DuplicateId(String),
    /// Something in the file that no record reads: opened without it, the next save would lose it.
    Unread(json::Error),
}

impl std::fmt::Display for FormatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FormatError::Json(e) => write!(f, "not a sketchbook: {e}"),
            FormatError::Format(v) => write!(f, "expected {FORMAT}, found `{v}`"),
            FormatError::DuplicateId(id) => write!(f, "id `{id}` appears twice"),
            FormatError::Unread(e) => write!(f, "this Ludwig cannot read {e}"),
        }
    }
}

impl std::error::Error for FormatError {}

impl Book {
    pub fn to_json(&self) -> String {
        json::to_string(self)
    }

    /// Reads a book, all of it or none; order keys are checked as they are read, ids for uniqueness after.
    pub fn from_json(text: &str) -> Result<Book, FormatError> {
        Self::read_with(text, crate::edit::bring_lines)
    }

    /// The same without the lines that stand in the views for those of other drawings ([`crate::across`]), for whoever reads the solids
    /// and what was drawn: what makes them is 45 KB of a module.
    pub fn without_views(text: &str) -> Result<Book, FormatError> {
        Self::read_with(text, |_| ())
    }

    fn read_with(text: &str, bring: fn(&mut Book)) -> Result<Book, FormatError> {
        whole(records(text)?, bring)
    }
}

/// The records of a text, which need not be all of a book.
pub(crate) fn records(text: &str) -> Result<Book, FormatError> {
    let mut file = json::parse(text).map_err(FormatError::Json)?;
    if let Value::Obj(fields) = &mut file
        && let Some(i) = fields.iter().position(|(name, _)| *name == *SAVED_COMMITS)
    {
        fields.remove(i);
    }
    let book = Book::read(&file).map_err(FormatError::Json)?;
    if book.format != FORMAT {
        return Err(FormatError::Format(book.format));
    }
    file.all_read().map_err(FormatError::Unread)?;
    Ok(book)
}

/// The book of these records, where they are all of one: what they name is there, and each stands at its place.
pub(crate) fn whole(mut book: Book, bring: fn(&mut Book)) -> Result<Book, FormatError> {
    let twice = twice(book.sheets.iter().map(|s| s.head.meta.id.as_str()))
        .or_else(|| book.sheets.iter().find_map(|s| twice(s.items.iter().map(|i| i.meta.id.as_str()))))
        .or_else(|| twice(book.part_types.iter().map(|t| t.meta.id.as_str())))
        .or_else(|| twice(book.materials.iter().map(|m| m.meta.id.as_str())))
        .or_else(|| twice(book.parts.iter().map(|p| p.meta.id.as_str())))
        .or_else(|| twice(book.layers.iter().map(|l| l.meta.id.as_str())))
        .or_else(|| twice(book.prints.iter().map(|p| p.meta.id.as_str())))
        .or_else(|| twice(book.eyes.iter().map(|e| e.meta.id.as_str())))
        .or_else(|| twice(book.levels.iter().map(|l| l.meta.id.as_str())))
        .or_else(|| twice(book.line_types.iter().map(|l| l.meta.id.as_str())))
        .or_else(|| twice(book.grids.iter().map(|g| g.meta.id.as_str())))
        .or_else(|| twice(book.recipes.iter().map(|r| r.meta.id.as_str())))
        .or_else(|| twice(book.uses.iter().map(|u| u.meta.id.as_str())));
    if let Some(id) = twice {
        return Err(FormatError::DuplicateId(id.to_owned()));
    }
    let mut types: Vec<_> = book.part_types.iter().map(|t| t.meta.id.as_str()).collect();
    ludwig_math::sorted::sort_by(&mut types, |a, b| a.cmp(b));
    for (i, p) in book.parts.iter().enumerate() {
        if let Some(id) = &p.def.about.part_type
            && types.binary_search(&id.0.as_str()).is_err()
        {
            let why =
                json::Error::new("The part type is missing").in_field("part_type").in_element(i).in_field("parts");
            return Err(FormatError::Json(why));
        }
        let abouts = std::iter::once(&p.def.about).chain(p.def.places.iter().map(|place| &place.about));
        if abouts.filter_map(|a| a.material.as_ref()).any(|of| of.kind(&book).is_none()) {
            let why = json::Error::new("The material is missing").in_field("material").in_element(i).in_field("parts");
            return Err(FormatError::Json(why));
        }
    }
    book.sort();
    crate::views::let_go(&mut book);
    crate::views::lay_over(&mut book);
    bring(&mut book);
    check_constructions(&mut book);
    crate::edit::recall(&mut book);
    Ok(book)
}

/// Old books keep the point as a witness to the span named by its ordinal. One that no longer matches is let go, and
/// its dimension says so.
fn check_constructions(book: &mut Book) {
    let tol = Tol::RESOLUTION;
    let kept = |item: &Item| matches!(&item.body, Body::Dimension(d) if d.on.iter().any(Option::is_some));
    let mut curves: Vec<(Source, Curves)> = Vec::new();
    let mut lost: Vec<(usize, usize, usize)> = Vec::new();
    for (s, sheet) in book.sheets.iter().enumerate() {
        if !sheet.live().any(kept) {
            continue;
        }
        let views = placed::views(sheet);
        for (i, item) in sheet.items.iter().enumerate().filter(|(_, i)| !i.meta.deleted && kept(i)) {
            let Body::Dimension(d) = &item.body else { continue };
            let from = placed::source(book, sheet, &views, d);
            let read = from.map(|from| {
                let at = curves.iter().position(|(s, _)| s.reads(&from)).unwrap_or_else(|| {
                    curves.push((from, Curves::read(&from, tol)));
                    curves.len() - 1
                });
                (from, at)
            });
            for (slot, (on, point)) in d.on.iter().zip([Some(d.a), Some(d.b), d.c]).enumerate() {
                let Some(on) = on else { continue };
                let made = read.and_then(|(from, at)| Some(from.place(curves[at].1.locate(on, tol)?)));
                let holds = |(saved, made): (Point2, Point2)| item.place.apply(saved).distance(made) <= tol.mm();
                if !point.zip(made).is_some_and(holds) {
                    lost.push((s, i, slot));
                }
            }
        }
    }
    for (s, i, slot) in lost {
        if let Body::Dimension(d) = &mut book.sheets[s].items[i].body {
            d.on[slot] = None;
            d.unresolved = true;
        }
    }
}

/// An id that appears more than once, the least such in byte order.
pub(crate) fn twice<'a>(ids: impl Iterator<Item = &'a str>) -> Option<&'a str> {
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
