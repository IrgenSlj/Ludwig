//! What a print look needs a reader to know (V121, P3): the legend, a sample and a name for each layer on the page that
//! prints otherwise than the rest, and the layers one could tell apart when they were drawn and no longer can in print.

use crate::beside::{MARGIN, Made};
use crate::card::joined;
use crate::layer::{DrawnOn, Layer, LayerId, Layered, Own};
use crate::model::{Body, Book, Fill, Hatch, Item, Note, Sheet};
use crate::pen::{Colour, Size};
use crate::placed::{self, PAPER};
use crate::prints::Print;
use crate::{Point2, title};

/// In mm: from one row to the next, a sample's width and height, how high the names are lettered, and the space beside each.
const ROW: f64 = 6.0;
const SAMPLE: (f64, f64) = (12.0, 4.0);
const LETTERS: f64 = 2.5;
const GAP: f64 = 2.5;
/// How many layers a line names before it counts the others.
const NAMED: usize = 3;

/// A layer that has something on a page, and the first area of it there, in the paper's scale.
struct Shown<'a> {
    layer: &'a Layer,
    area: Option<(&'a Item, Hatch)>,
}

/// The layers with something on the page, itself or through a view, in the project's order.
fn shown<'a>(book: &'a Book, sheet: &'a Sheet) -> Vec<Shown<'a>> {
    let mut all: Vec<(Shown<'a>, bool)> =
        book.live_layers().map(|layer| (Shown { layer, area: None }, false)).collect();
    let mut meet = |item: &'a Item, on: Option<&Layered>, paper: Option<f64>, there: &dyn Fn() -> bool| {
        let Some(on) = on else { return };
        let Some((of, met)) = all.iter_mut().find(|(s, _)| s.layer.meta.id == on.layer.0) else { return };
        let area = if let Body::Hatch(h) = &item.body { Some(h).filter(|_| of.area.is_none()) } else { None };
        // One of a kind is enough, so the box of an item is asked for only when it would add something.
        if (*met && area.is_none()) || !there() {
            return;
        }
        *met = true;
        of.area = area.map(|h| (item, on_paper(h, paper.unwrap_or(h.scale * item.place.scale())))).or(of.area.take());
    };
    let on = DrawnOn { print: None, without: &sheet.head.without };
    for item in sheet.live().filter(|i| !book.hides(on.without, i)) {
        match &book.dressed(item, on).body {
            Body::View(view) => {
                placed::shows(book, view, &mut |item, on, there| meet(item, on, Some(PAPER), there));
            }
            _ => meet(item, item.on.as_ref(), None, &|| true),
        }
    }
    all.into_iter().filter(|(_, met)| *met).map(|(s, _)| s).collect()
}

/// A hatch without its outline, its pattern as it lies on paper at `scale`.
fn on_paper(h: &Hatch, scale: f64) -> Hatch {
    let mut fill = h.fill.onto(None);
    if let Fill::Section(s) = &mut fill {
        s.unit *= scale / h.scale;
    }
    Hatch { fill, boundary: Vec::new(), holes: Vec::new(), spans: Vec::new(), scale }
}

/// The layers a page's legend explains: those with a line in the look that prints them otherwise than the rest.
fn told<'a>(book: &'a Book, sheet: &'a Sheet, print: &Print) -> Vec<Shown<'a>> {
    let mut all = shown(book, sheet);
    all.retain(|s| {
        print.line(s.layer).is_some_and(|line| print.colour(Some(line), s.layer) != print.colour(None, s.layer))
    });
    all
}

/// The legend of `sheet` as items on it, above its title block in the corner; none where it is not asked for, or where
/// nothing on the page prints otherwise.
pub fn items(book: &Book, sheet: &Sheet) -> Vec<Item> {
    let head = &sheet.head;
    let rect = head.rect.filter(|_| head.legend && head.anchor.paper_per_unit() == Some(1.0));
    let (Some(rect), Some(print)) = (rect, book.print_on(&sheet.id())) else { return Vec::new() };
    let rows = told(book, sheet, print);
    let foot = rect.min.y + MARGIN + title::height(book, sheet).map_or(0.0, |h| h + GAP);
    let (room, high) = (rect.max.x - rect.min.x - 2.0 * MARGIN, rect.max.y - MARGIN - foot);
    let words: Vec<Note> =
        rows.iter().map(|s| Note::standing(s.layer.def.name.clone(), Point2::ORIGIN, LETTERS)).collect();
    let wide = words.iter().fold(0.0, |w: f64, n| w.max(n.extent.x)) + SAMPLE.0 + 3.0 * GAP;
    let tall = ROW * rows.len() as f64 + 2.0 * GAP;
    // Smaller where the paper has no room for all of it.
    let k = (room / wide).min(high / tall).min(1.0);
    if rows.is_empty() || k <= 0.0 {
        return Vec::new();
    }
    let corner = Point2::new(rect.max.x - MARGIN - k * wide, foot);
    let on = |x: f64, y: f64| Point2::new(corner.x + k * x, corner.y + k * y);
    let mut made = Made::new("legend", &[corner.x, corner.y, k, wide, tall]);
    let ring = [(0.0, 0.0), (wide, 0.0), (wide, tall), (0.0, tall), (0.0, 0.0)];
    made.line(Size::FINE, k, ring.map(|(x, y)| on(x, y)));
    for (i, row) in rows.iter().enumerate() {
        let (left, right, mid) = (GAP, GAP + SAMPLE.0, tall - GAP - ROW * (i as f64 + 0.5));
        // On its layer, so it prints just as what it stands for.
        let layered = Some(Layered { layer: LayerId(row.layer.meta.id.clone()), own: Own::default() });
        let sample = match &row.area {
            Some((item, area)) => {
                let (low, top) = (mid - SAMPLE.1 / 2.0, mid + SAMPLE.1 / 2.0);
                let boundary = [(left, low), (right, low), (right, top), (left, top)].map(|(x, y)| on(x, y)).to_vec();
                let said = format!("{}/{}/{}", item.meta.id, item.meta.version, item.meta.nonce);
                let made = made.add(item.size, Body::Hatch(Hatch { boundary, ..area.clone() }), &said);
                (made.medium, made.opacity, made.colour) = (item.medium, item.opacity, item.colour);
                Some((made, item.on.clone()))
            }
            None => made.line(Size::FINE, k, [on(left, mid), on(right, mid)]).map(|made| (made, layered)),
        };
        if let Some((sample, on)) = sample {
            sample.on = on;
        }
        let name = &row.layer.def.name;
        made.add(
            Size::FINE,
            Body::Note(Note::standing(name.clone(), on(right + GAP, mid - LETTERS / 2.0), LETTERS * k)),
            name,
        );
    }
    made.out
}

/// The layers of the page that were drawn in colours of their own, with one weight and one dash, and that print in one
/// colour in `print`: a reader of the paper cannot tell them apart. In words, or `None` where there are none.
pub fn alike(book: &Book, sheet: &Sheet, print: &Print) -> Option<String> {
    let shown = shown(book, sheet);
    let look = |s: &Shown| {
        (s.layer.def.weight, s.layer.def.dash, s.area.is_some(), print.colour(print.line(s.layer), s.layer))
    };
    let mut said: Vec<String> = Vec::new();
    for (i, first) in shown.iter().enumerate() {
        if shown[..i].iter().any(|s| look(s) == look(first)) {
            continue;
        }
        let same: Vec<&Shown> = shown[i..].iter().filter(|s| look(s) == look(first)).collect();
        let drawn: Option<Colour> = first.layer.def.colour;
        if same.iter().all(|s| s.layer.def.colour == drawn) {
            continue;
        }
        let names: Vec<&str> = same.iter().take(NAMED).map(|s| s.layer.def.name.as_str()).collect();
        let more = same.len() - names.len();
        said.push(match (more, names.split_last()) {
            (0, Some((last, rest))) => format!("{} and {last}", joined(rest, ", ")),
            _ => format!("{} and {} more", joined(&names, ", "), more),
        });
    }
    let one = if said.is_empty() { None } else { Some(joined(&said, "; ")) };
    one.map(|said| format!("told apart by colour alone, these now print the same: {said}"))
}
