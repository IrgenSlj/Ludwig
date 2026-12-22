//! The title block (D1b): a strip at a sheet's bottom right that says whose drawing it is, what it shows and which issue
//! it is.
//!
//! A sheet keeps only the words typed for it ([`Title`]). The drawing's title is the sheet's name, its scale and paper
//! are the sheet's own, and a studio, project or "drawn by" left empty is the first sheet's that has one, so each is
//! typed once and none can be out of date. The strip is derived as plain items, lines and labels, so every painter and
//! writer draws it as it draws those; they are in no sheet, so no tool picks, moves or erases them.

use crate::json::to_string;
use crate::model::{Body, Book, Item, Meta, Note, Path, Place, Sheet};
use crate::order::OrderKey;
use crate::paper::Format;
use crate::pen::{Dash, Medium, Opacity, Outline, Size};
use crate::placed::{self, PAPER};
use crate::{Point2, Vec2};
use ludwig_math::tol::Tol;
use ludwig_plane::path::Span;

/// The words a person types, by the name each is stored under; the first [`SHARED`] are taken from the first sheet that
/// has them when left empty.
pub const FIELDS: [&str; 6] = ["studio", "project", "drawn_by", "number", "revision", "date"];
pub const SHARED: usize = 3;

/// What was typed for one sheet's strip, in the order of [`FIELDS`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Title(pub [String; FIELDS.len()]);

/// The strip's size, in mm: as wide as an A4 page's drawing space, so one strip fits every sheet.
const SIZE: Vec2 = Vec2::new(180.0, 34.0);
/// From the paper's edges to the strip.
const MARGIN: f64 = 10.0;
/// How high its captions are lettered, and how far they stand from their cell's edges.
const CAPTION: f64 = 1.8;
const INSET: f64 = 1.2;

/// Its lines from its bottom left, the frame first.
const LINES: [&[(f64, f64)]; 8] = [
    &[(0.0, 0.0), (180.0, 0.0), (180.0, 34.0), (0.0, 34.0), (0.0, 0.0)],
    &[(0.0, 10.0), (180.0, 10.0)],
    &[(0.0, 24.0), (180.0, 24.0)],
    &[(60.0, 24.0), (60.0, 34.0)],
    &[(130.0, 0.0), (130.0, 24.0)],
    &[(40.0, 0.0), (40.0, 10.0)],
    &[(60.0, 0.0), (60.0, 10.0)],
    &[(90.0, 0.0), (90.0, 10.0)],
];

/// A cell: its caption, its left, right, bottom and top from the strip's bottom left, and how high its words are.
struct Cell(&'static str, [f64; 4], f64);

/// The [`FIELDS`]' cells in their order, then the title's, the scale's and the paper's.
const CELLS: [Cell; 9] = [
    Cell("Studio", [0.0, 60.0, 24.0, 34.0], 3.5),
    Cell("Project", [60.0, 180.0, 24.0, 34.0], 3.5),
    Cell("Drawn by", [90.0, 130.0, 0.0, 10.0], 3.5),
    Cell("Number", [130.0, 180.0, 10.0, 24.0], 5.0),
    Cell("Revision", [130.0, 180.0, 0.0, 10.0], 3.5),
    Cell("Date", [60.0, 90.0, 0.0, 10.0], 3.5),
    Cell("Drawing", [0.0, 130.0, 10.0, 24.0], 5.0),
    Cell("Scale", [0.0, 40.0, 0.0, 10.0], 3.5),
    Cell("Paper", [40.0, 60.0, 0.0, 10.0], 3.5),
];

/// What was typed for `sheet`, its empty shared words taken from the first sheet that has them; `None` for a sheet
/// without a strip.
pub fn shown(book: &Book, sheet: &Sheet) -> Option<Title> {
    let mut title = sheet.head.title.clone()?;
    for (i, word) in title.0.iter_mut().enumerate().take(SHARED).filter(|(_, word)| word.is_empty()) {
        let others = book.sheets.iter().filter(|s| !s.head.meta.deleted && s.head.meta.id != sheet.head.meta.id);
        if let Some(first) = others.filter_map(|s| s.head.title.as_ref()).map(|t| &t.0[i]).find(|w| !w.is_empty()) {
            word.clone_from(first);
        }
    }
    Some(title)
}

/// All the strip of `sheet` says, a caption and its words, cell by cell; `None` where it draws none: on a sheet without
/// one, or that is no paper with a size.
pub fn said(book: &Book, sheet: &Sheet) -> Option<impl Iterator<Item = (&'static str, String)>> {
    let head = &sheet.head;
    let rect = head.rect.filter(|_| head.anchor.paper_per_unit() == Some(1.0))?;
    let own = [head.name.clone(), scale(book, sheet), paper(rect.max - rect.min)];
    Some(CELLS.iter().map(|cell| cell.0).zip(shown(book, sheet)?.0.into_iter().chain(own)))
}

/// The scale as the strip says it: the page's own, or those of the views it shows, the largest first.
fn scale(book: &Book, sheet: &Sheet) -> String {
    let own = Some(sheet).filter(|s| !placed::holds_views(&s.head.anchor)).and_then(|s| s.head.anchor.world_per_unit());
    let (mut said, mut last) = (String::new(), 0.0);
    for count in 0.. {
        let shown = sheet.live().filter(|i| placed::figure(book, i).is_some()).filter_map(placed::scale);
        let next = shown.chain(own).filter(|n| *n > last).fold(f64::INFINITY, f64::min);
        if next.is_infinite() {
            break;
        }
        if count == 3 {
            return "as shown".into();
        }
        said.push_str(if count == 0 { "1:" } else { ", 1:" });
        let n = to_string(&next);
        said.push_str(n.strip_suffix(".0").unwrap_or(&n));
        last = next;
    }
    if said.is_empty() { "not to scale".into() } else { said }
}

/// The size of the paper by name, or in whole mm.
fn paper(size: Vec2) -> String {
    match Format::of(size) {
        Some((format, _)) => format.name.into(),
        None => format!("{} × {}", size.x.round() as i64, size.y.round() as i64),
    }
}

/// The strip of `sheet` as items on it, lines first; none where it has no strip or is no sheet of paper with a size.
pub fn items(book: &Book, sheet: &Sheet) -> Vec<Item> {
    let (Some(said), Some(rect)) = (said(book, sheet), sheet.head.rect) else { return Vec::new() };
    let size = rect.max - rect.min;
    // On paper too small for it the whole strip is smaller.
    let k = ((size.x - 2.0 * MARGIN) / SIZE.x).min((size.y - 2.0 * MARGIN) / SIZE.y).min(1.0);
    if k <= 0.0 {
        return Vec::new();
    }
    let corner = Point2::new(rect.max.x - MARGIN - k * SIZE.x, rect.min.y + MARGIN);
    let on = |x: f64, y: f64| corner + Vec2::new(x, y) * k;
    let mut out = Vec::new();
    let mut add = |size: Size, body: Body, said: &str| {
        // Drawn again when it says or lies otherwise: its state is what it is made of.
        let from = [corner.x, corner.y, k].into_iter().flat_map(|x| x.to_bits().to_le_bytes()).chain(said.bytes());
        let nonce = from.fold(0x811c_9dc5, |h: u32, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
        let id = format!("title/{}", out.len());
        let meta = Meta { id, version: 1, nonce, deleted: false, order: OrderKey::first(), at_ms: 0 };
        out.push(Item {
            meta,
            medium: Medium::TechnicalPen,
            size,
            dash: Dash::Solid,
            colour: None,
            opacity: Opacity::FULL,
            outline: Outline::None,
            on: None,
            place: Place::IDENTITY,
            body,
        });
    };
    for (i, line) in LINES.iter().enumerate() {
        let spans: Vec<Span> = line.iter().skip(1).map(|&(x, y)| Span::Line { to: on(x, y) }).collect();
        if let Ok(path) = ludwig_plane::path::Path::new(on(line[0].0, line[0].1), &spans, Tol::RESOLUTION) {
            add(if i == 0 { Size::BOLD } else { Size::FINE }, Body::Path(Path::new(path, PAPER * k)), "");
        }
    }
    for (Cell(_, [left, right, low, high], height), (caption, words)) in CELLS.iter().zip(said) {
        let room = (right - left - 2.0 * INSET) * k;
        let lines = [(caption, high - INSET - CAPTION, CAPTION), (&*words, low + 0.2 * (high - low), *height)];
        for (text, y, height) in lines.into_iter().filter(|l| !l.0.is_empty()) {
            let set = |height: f64| Note::standing(text.to_owned(), on(left + INSET, y), height);
            let note = set(height * k);
            let wide = note.extent.x;
            add(Size::FINE, Body::Note(if wide > room { set(height * k * room / wide) } else { note }), text);
        }
    }
    out
}
