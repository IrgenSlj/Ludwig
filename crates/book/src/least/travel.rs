//! Only what changed travels from the session to the solids (10.3): the records that the other side lacks, and the sign of the whole
//! ([`MadeFrom`]), by which it puts them among those it has. Where it cannot, it says so and is sent all of it.
//!
//! A change that is only tried may have the stamps of the one tried before it. So it is always told against a book that stood, and that one is kept.

use super::{Least, MadeFrom, Of};
use crate::eye::Eye;
use crate::format::{self, FormatError};
use crate::json;
use crate::model::{Book, Item, Meta, Sheet};
use std::collections::{HashMap, HashSet};

/// How a message of what changed begins, and that of a change which is only tried; a whole book is text and begins with a brace.
const CHANGED: u8 = 1;
const TRIED: u8 = 2;

/// The lists of a sign, in the order in which it names them.
const PARTS: u8 = 0;
const SHEETS: u8 = 1;
const ITEMS: u8 = 2;
const EYES: u8 = 3;
/// Types, materials, layers, levels and grids follow.
const REST: [u8; 5] = [4, 5, 6, 7, 8];

/// One record as a sign names it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Named<'a> {
    list: u8,
    /// The sheet of an item.
    on: &'a [u8],
    id: &'a [u8],
    stamp: &'a [u8],
    /// Of a sheet, whether it was settled ([`Of::settled`]).
    settled: bool,
}

/// Reads a sign from its front.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn word(&mut self) -> Option<&'a [u8]> {
        let end = self.0.iter().position(|b| *b == 0)?;
        let (word, rest) = self.0.split_at(end);
        self.0 = &rest[1..];
        Some(word)
    }

    fn named(&mut self, list: u8, on: &'a [u8], settled: bool) -> Option<Named<'a>> {
        let id = self.word()?;
        let (stamp, rest) = self.0.split_at_checked(8)?;
        self.0 = rest;
        Some(Named { list, on, id, stamp, settled })
    }

    /// A list, to where it ends.
    fn all(&mut self, list: u8, on: &'a [u8], out: &mut Vec<Named<'a>>) -> Option<()> {
        while *self.0.first()? != 1 {
            out.push(self.named(list, on, false)?);
        }
        self.0 = &self.0[1..];
        Some(())
    }
}

impl MadeFrom {
    /// The sign that another module sent.
    pub fn of_bytes(bytes: &[u8]) -> Self {
        Self(bytes.to_vec())
    }

    /// The records it names, in order; `None` for what is no sign. An empty one names none.
    fn names(&self) -> Option<Vec<Named<'_>>> {
        let mut out = Vec::new();
        if self.0.is_empty() {
            return Some(out);
        }
        let mut from = Reader(&self.0);
        from.word()?;
        from.word()?;
        from.all(PARTS, &[], &mut out)?;
        while let Some(settled @ 2..=3) = from.0.first().copied() {
            from.0 = &from.0[1..];
            let sheet = from.named(SHEETS, &[], settled == 3)?;
            out.push(sheet);
            from.all(ITEMS, sheet.id, &mut out)?;
        }
        from.all(EYES, &[], &mut out)?;
        for list in REST {
            from.all(list, &[], &mut out)?;
        }
        from.0.is_empty().then_some(out)
    }
}

/// Takes the changed records in the front of `bytes` apart: the sign, and where the text begins. `None` where it is a whole book.
fn split(bytes: &[u8]) -> Option<(&[u8], usize)> {
    let long = bytes.split_first().filter(|(how, _)| [CHANGED, TRIED].contains(how))?.1.first_chunk::<4>()?;
    let at = 5 + u32::from_le_bytes(*long) as usize;
    Some((bytes.get(5..at)?, at))
}

/// Where the book of a message ends and the lines of what else is asked begin; the whole of it where nothing is.
pub fn lines(bytes: &[u8]) -> usize {
    let from = split(bytes).map_or(0, |(_, at)| at);
    bytes[from..].iter().position(|b| *b == b'\n').map_or(bytes.len(), |at| from + at)
}

/// Whether the book of a message is only tried.
pub fn tried(bytes: &[u8]) -> bool {
    bytes.first() == Some(&TRIED)
}

/// The sign of the book in a message, where it says it.
pub fn sign(bytes: &[u8]) -> Option<&[u8]> {
    split(bytes).map(|(sign, _)| sign)
}

impl Book {
    /// The message that makes [`Book::of_parts`] of the one whose sign is `had`; all of it where that is empty or no sign. `tried`: this book is no
    /// one's yet, and another may come with its stamps.
    pub fn travels(&self, had: &MadeFrom, tried: bool) -> Vec<u8> {
        let now = self.made_from();
        let has: HashSet<Named> = had.names().unwrap_or_default().into_iter().collect();
        let new: HashSet<(u8, &[u8], &[u8])> = now
            .names()
            .unwrap_or_default()
            .into_iter()
            .filter(|n| !has.contains(n))
            .map(|n| (n.list, n.on, n.id))
            .collect();
        let is = |list: u8, on: &str, meta: &Meta| new.contains(&(list, on.as_bytes(), meta.id.as_bytes()));
        let Least { mut parts, sheets, mut eyes } = self.least();
        parts.retain(|p| is(PARTS, "", &p.meta));
        eyes.retain(|e| is(EYES, "", &e.meta));
        let sheets = sheets.into_iter().filter_map(|Of { sheet, mut items, settled }| {
            let id = &sheet.head.meta.id;
            items.retain(|i| is(ITEMS, id, &i.meta) || is(SHEETS, "", &sheet.head.meta));
            (!items.is_empty() || is(SHEETS, "", &sheet.head.meta)).then_some(Of { sheet, items, settled })
        });
        let mut book = self.copied(Least { parts, sheets: sheets.collect(), eyes });
        let [types, materials, layers, levels, grids] = REST;
        book.part_types.retain(|t| is(types, "", &t.meta));
        book.materials.retain(|m| is(materials, "", &m.meta));
        book.layers.retain(|l| is(layers, "", &l.meta));
        book.levels.retain(|l| is(levels, "", &l.meta));
        book.grids.retain(|g| is(grids, "", &g.meta));
        let mut out = vec![if tried { TRIED } else { CHANGED }];
        out.extend_from_slice(&(now.0.len() as u32).to_le_bytes());
        out.extend_from_slice(&now.0);
        out.extend_from_slice(book.to_json().as_bytes());
        out
    }

    /// The book of a message without its lines, put together from this one, whose sign is `had`, and its own sign. `None` where that cannot be: all of it
    /// is wanted.
    pub fn arrived(&self, had: &MadeFrom, message: &[u8]) -> Result<Option<(Book, MadeFrom)>, FormatError> {
        let (sign, at) = split(message).unwrap_or((&[], 0));
        let text =
            std::str::from_utf8(&message[at..]).map_err(|_| FormatError::Json(json::Error::new("it is no text")))?;
        if at == 0 {
            return Ok(Some((Book::without_views(text)?, MadeFrom::default())));
        }
        let now = MadeFrom::of_bytes(sign);
        let change = format::records(text)?;
        let Some(book) = self.with(had, change, &now) else { return Ok(None) };
        Ok(Some((format::whole(book, |_| ())?, now)))
    }

    /// Each record that `now` names, in its order: the one of `change`, or else this book's own where it is still that one.
    fn with(&self, had: &MadeFrom, change: Book, now: &MadeFrom) -> Option<Book> {
        let has: HashSet<Named> = had.names()?.into_iter().collect();
        let names = now.names()?;
        let of = |list: u8| names.iter().filter(move |n| n.list == list);
        let [types, materials, layers, levels, grids] = REST;
        let mut sheets = Vec::new();
        let mut new: HashMap<String, Sheet> = change.sheets.into_iter().map(|s| (s.head.meta.id.clone(), s)).collect();
        let kept: HashMap<&[u8], &Sheet> = self.sheets.iter().map(|s| (s.head.meta.id.as_bytes(), s)).collect();
        for name in of(SHEETS) {
            let came = new.remove(std::str::from_utf8(name.id).ok()?);
            let was = kept.get(name.id).copied();
            let head = match &came {
                Some(sheet) => sheet.head.clone(),
                None => was.filter(|_| has.contains(name))?.head.clone(),
            };
            let items = names.iter().filter(|n| n.list == ITEMS && n.on == name.id);
            let items = gather(
                items,
                was.map_or(&[], |s| &s.items),
                came.map_or_else(Vec::new, |s| s.items),
                &has,
                |i: &Item| &i.meta,
            )?;
            sheets.push(Sheet { head, items });
        }
        Some(Book {
            sheets,
            parts: gather(of(PARTS), &self.parts, change.parts, &has, |p| &p.meta)?,
            eyes: gather(of(EYES), &self.eyes, change.eyes, &has, |e: &Eye| &e.meta)?,
            part_types: gather(of(types), &self.part_types, change.part_types, &has, |t| &t.meta)?,
            materials: gather(of(materials), &self.materials, change.materials, &has, |m| &m.meta)?,
            layers: gather(of(layers), &self.layers, change.layers, &has, |l| &l.meta)?,
            levels: gather(of(levels), &self.levels, change.levels, &has, |l| &l.meta)?,
            grids: gather(of(grids), &self.grids, change.grids, &has, |g| &g.meta)?,
            format: change.format,
            project: change.project,
            strokes: change.strokes,
            prints: Vec::new(),
            line_types: Vec::new(),
            recipes: Vec::new(),
            uses: Vec::new(),
        })
    }
}

/// The records of a list, from those that came and those that were here.
fn gather<'a, T: Clone>(
    names: impl Iterator<Item = &'a Named<'a>>,
    kept: &[T],
    new: Vec<T>,
    has: &HashSet<Named>,
    meta: fn(&T) -> &Meta,
) -> Option<Vec<T>> {
    let kept: HashMap<&[u8], &T> = kept.iter().map(|one| (meta(one).id.as_bytes(), one)).collect();
    let mut new: HashMap<String, T> = new.into_iter().map(|one| (meta(&one).id.clone(), one)).collect();
    let find = |name: &Named| {
        let came = new.remove(std::str::from_utf8(name.id).ok()?);
        came.or_else(|| kept.get(name.id).filter(|_| has.contains(name)).map(|one| (*one).clone()))
    };
    names.map(find).collect()
}
