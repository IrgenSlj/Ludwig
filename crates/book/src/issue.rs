//! Pages issued together (5.2): a PDF for each, and a receipt that says what they were made from. Nothing is left out in
//! silence: what is not as the model has it now is a [`Fault`], and a set with one is written only when that was chosen.
//!
//! It asks no engine: the host gives what one said of this book ([`Built`]), or that none has answered. The receipt has no time
//! of its own, so the same book gives the same bytes; the date is in the title block.

use crate::edit;
use crate::file::{digest, zip};
use crate::inspect::Short;
use crate::json::{self, Out, ToJson};
use crate::list::{self, Row};
use crate::model::{Body, Book, Dimension, DimensionKind, PartId, Sheet, SheetId, SheetKind};
use crate::page::{Page, Unpaged, pdf::pdf};
use crate::placed;
use crate::section::{self, Apart, Built, Bulk, Left};
use std::fmt;

/// Why a set is not as the model has it.
#[derive(Clone, Debug, PartialEq)]
pub enum Fault {
    /// There is no sheet of paper to issue.
    NoPages,
    /// The pages show solids, and no engine has said how they are now.
    NoSolids,
    Unpaged {
        page: String,
        why: Unpaged,
    },
    /// The lines of a drawing are not what its cut gives now.
    Stale {
        page: String,
        drawing: String,
    },
    /// A view was not made, or shows its cut alone.
    Refused {
        page: String,
        drawing: String,
        why: String,
    },
    /// A part is in the book and in no view of it.
    Missing {
        part: String,
        why: String,
    },
    /// A part and what is cut from it or joined to it, which does not reach it: no drawing shows that one.
    Apart {
        part: String,
        with: String,
    },
    /// Dimensions that have lost what they measured.
    Unresolved {
        page: String,
        drawing: String,
        count: usize,
    },
    /// Things that a file of lines does not carry.
    LeftOut {
        page: String,
        count: usize,
    },
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = |n: &usize| if *n == 1 { "" } else { "s" };
        match self {
            Fault::NoPages => f.write_str("there is no page to issue: place a drawing on a sheet of paper"),
            Fault::NoSolids => f.write_str("the solids are not ready, so the drawings cannot be checked"),
            Fault::Unpaged { page, why } => write!(f, "{page}: {why}"),
            Fault::Stale { page, drawing } => write!(f, "{page}: {drawing} is not up to date with the model"),
            Fault::Refused { page, drawing, why } => write!(f, "{page}: {drawing} is not complete: {why}"),
            Fault::Missing { part, why } => write!(f, "{part} is in no drawing: {why}"),
            Fault::Apart { part, with } => write!(f, "{with} does not reach {part}, so no drawing shows it"),
            Fault::Unresolved { page, drawing, count } => {
                write!(f, "{page}: {count} dimension{} on {drawing} lost what it measured", s(count))
            }
            Fault::LeftOut { page, count } => {
                write!(f, "{page}: {count} thing{} not in the file, a picture or text in the hand's font", s(count))
            }
        }
    }
}

/// The pages to issue, in the order of the book: the sheets of paper with a size, and those that show a view or a list and still
/// need one. Tracing paper over a page is for talking about it, and does not go out.
pub fn pages(book: &Book) -> Vec<SheetId> {
    let shows = |s: &Sheet| !s.head.lists.is_empty() || !placed::views(s).is_empty();
    let paper = |s: &&Sheet| {
        let page = s.head.kind == SheetKind::Paper && s.head.anchor.paper_per_unit().is_some();
        page && !s.head.meta.deleted && (s.head.rect.is_some() || shows(s))
    };
    book.sheets.iter().filter(paper).map(Sheet::id).collect()
}

fn called(book: &Book, part: &PartId) -> String {
    book.part(part).map_or_else(|| part.0.clone(), |p| p.def.name.clone())
}

/// The drawings a page shows, itself first, each once.
fn drawings<'a>(book: &'a Book, page: &'a Sheet) -> Vec<&'a Sheet> {
    let mut all = vec![page];
    let mut i = 0;
    while let Some(sheet) = all.get(i).copied() {
        for figure in placed::views(sheet).into_iter().filter_map(|item| placed::figure(book, item)) {
            if !all.iter().any(|s| std::ptr::eq(*s, figure)) {
                all.push(figure);
            }
        }
        i += 1;
    }
    all
}

fn lost(sheet: &Sheet) -> usize {
    let lost = |d: &Dimension| d.unresolved && d.kind != DimensionKind::Leader;
    sheet.live().filter(|i| matches!(&i.body, Body::Dimension(d) if lost(d))).count()
}

/// What is wrong with a set of these pages, by page; none when it is as the model has it.
pub fn faults(book: &Book, built: Option<&Built>, set: &[SheetId]) -> Vec<Fault> {
    let mut out = Vec::new();
    let mut solid = false;
    for page in set.iter().filter_map(|id| book.sheet(id)) {
        let name = || page.head.name.clone();
        match Page::of(book, page) {
            Err(why) => out.push(Fault::Unpaged { page: name(), why }),
            Ok(p) if !p.left_out.is_empty() => out.push(Fault::LeftOut { page: name(), count: p.left_out.len() }),
            Ok(_) => {}
        }
        solid |= !page.head.lists.is_empty();
        for sheet in drawings(book, page) {
            let drawing = || sheet.head.name.clone();
            if lost(sheet) > 0 {
                out.push(Fault::Unresolved { page: name(), drawing: drawing(), count: lost(sheet) });
            }
            if !section::follows(sheet) {
                continue;
            }
            solid = true;
            let Some(built) = built else { continue };
            match built.cuts.iter().find(|c| c.sheet == sheet.id()) {
                Some(cut) => {
                    if let Some(why) = &cut.why {
                        out.push(Fault::Refused { page: name(), drawing: drawing(), why: why.clone() });
                    }
                    if edit::stale(book, cut) {
                        out.push(Fault::Stale { page: name(), drawing: drawing() });
                    }
                }
                None => out.push(Fault::Stale { page: name(), drawing: drawing() }),
            }
        }
    }
    if solid {
        match built {
            None => out.push(Fault::NoSolids),
            Some(built) => {
                let missing = |l: &Left| Fault::Missing { part: called(book, &l.part), why: l.why.clone() };
                let apart = |a: &Apart| Fault::Apart { part: called(book, &a.part), with: called(book, &a.tool) };
                out.extend(built.left.iter().map(missing));
                out.extend(built.apart.iter().map(apart));
            }
        }
    }
    if set.is_empty() {
        out.push(Fault::NoPages);
    }
    out
}

/// The set as one file: `issue.json`, the receipt, then a PDF for each page. With a fault it is refused, unless `partial`
/// chose to have it as it is: the receipt then names each one, and a page that cannot be written is not in it.
pub fn package(book: &Book, built: Option<&Built>, set: &[SheetId], partial: bool) -> Result<Vec<u8>, Vec<Fault>> {
    let faults = faults(book, built, set);
    let all = book.to_json();
    let mut files: Vec<(Entry, Vec<u8>)> = Vec::new();
    for sheet in set.iter().filter_map(|id| book.sheet(id)) {
        let Ok(page) = Page::of(book, sheet) else { continue };
        let bytes = pdf(&page);
        let entry = Entry {
            name: file_name(files.len() + 1, &sheet.head.name),
            page: sheet.id(),
            title: sheet.head.name.clone(),
            size: bytes.len() as u64,
            sha256: digest(&bytes),
        };
        files.push((entry, bytes));
    }
    if files.is_empty() || (!faults.is_empty() && !partial) {
        return Err(if faults.is_empty() { vec![Fault::NoPages] } else { faults });
    }
    let receipt = Receipt { book, revision: digest(all.as_bytes()), files: &files, faults: &faults, built };
    let receipt = json::to_string(&receipt);
    let mut parts = vec![("issue.json", receipt.as_bytes())];
    parts.extend(files.iter().map(|(entry, bytes)| (entry.name.as_str(), bytes.as_slice())));
    Ok(zip::write(&parts).expect("numbered names of plain letters, and fewer pages than a zip holds"))
}

/// `01-Plan.pdf`: its number in the set, and the name's letters and digits.
fn file_name(n: usize, title: &str) -> String {
    let words: Vec<&str> = title.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let said: String = words.join("-").chars().take(60).collect();
    if said.is_empty() { format!("{n:02}.pdf") } else { format!("{n:02}-{said}.pdf") }
}

struct Entry {
    name: String,
    page: SheetId,
    title: String,
    size: u64,
    sha256: String,
}

impl ToJson for Entry {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("file", &self.name)
            .field("page", &self.page.0)
            .field("title", &self.title)
            .field("size", &self.size)
            .field("sha256", &self.sha256);
    }
}

/// What a set was made from: the book by its digest, and each row and quantity with the parts it stands on.
struct Receipt<'a> {
    book: &'a Book,
    revision: String,
    files: &'a [(Entry, Vec<u8>)],
    faults: &'a [Fault],
    built: Option<&'a Built>,
}

/// A list as a page shows it, each row with the places it counts.
struct Listed<'a> {
    page: &'a str,
    heading: String,
    rows: Vec<Row>,
}

impl ToJson for Listed<'_> {
    fn write(&self, out: &mut Out) {
        out.obj().field("page", &self.page).field("heading", &self.heading).field("rows", &self.rows);
    }
}

/// What a solid measures at each of its places, by the engine's exact boundary, to a tenth: as an engine says it to the page, so
/// that every surface writes the same receipt.
struct Quantity<'a> {
    name: &'a str,
    places: usize,
    of: &'a Bulk,
}

impl ToJson for Quantity<'_> {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("part", &self.of.part.0)
            .field("name", &self.name)
            .field("places", &(self.places as u64))
            .field("volume", &Short(self.of.volume))
            .field("volume_units", &"mm3")
            .field_if(self.of.surface.is_some(), "surface", &self.of.surface.map(Short))
            .field_if(self.of.surface.is_some(), "surface_units", &"mm2")
            .field("method", &"exact");
    }
}

impl ToJson for Receipt<'_> {
    fn write(&self, out: &mut Out) {
        let pages = self.files.iter().filter_map(|(entry, _)| self.book.sheet(&entry.page));
        let lists: Vec<Listed<'_>> = pages
            .flat_map(|sheet| sheet.head.lists.iter().map(move |l| (sheet, l)))
            .map(|(sheet, l)| Listed {
                page: &sheet.head.name,
                heading: list::heading(self.book, &l.of),
                rows: list::grouped(self.book, &l.of),
            })
            .collect();
        let solids: Vec<Quantity<'_>> = self
            .built
            .iter()
            .flat_map(|b| &b.solids)
            .filter_map(|of| {
                let part = self.book.part(&of.part)?;
                Some(Quantity { name: &part.def.name, places: part.def.places.len(), of })
            })
            .collect();
        let files: Vec<&Entry> = self.files.iter().map(|(entry, _)| entry).collect();
        let faults: Vec<String> = self.faults.iter().map(ToString::to_string).collect();
        out.obj()
            .field("kind", &"ludwig-issue")
            .field("version", &1_u64)
            .field("revision", &self.revision)
            .field("whole", &self.faults.is_empty())
            .field("files", &files)
            .field("lists", &lists)
            .field("solids", &solids)
            .field("not_as_the_model", &faults);
    }
}
