//! What a page draws beside its drawing: the title block ([`crate::title`]), the legend of its print look
//! ([`crate::legend`]), its lists of parts ([`crate::list`]) and the titles of its views ([`crate::view_title`]); and what a
//! figure draws only the profile of ([`crate::length`]) and of the building's grid ([`crate::grid::shown`]). Each is
//! derived as plain items, lines, areas and labels, so every painter and writer draws it as it draws those. They are in no sheet, so no tool picks, moves or erases them, and none can be out of date.

use crate::hit::{Bounds, Shape};
use crate::model::{Body, Book, Item, Meta, Path, Place, Sheet};
use crate::off::Mark;
use crate::order::OrderKey;
use crate::pen::{Dash, Medium, Opacity, Outline, Size};
use crate::placed::PAPER;
use crate::{Point2, grid, legend, length, list, title, view_title};
use ludwig_math::tol::Tol;
use ludwig_plane::path::Span;

/// From the paper's edges to what stands in its corner, in mm.
pub const MARGIN: f64 = 10.0;

/// All that `sheet` draws beside its own items, in paint order. Only the titles of its views stand on paper without a size.
pub fn items(book: &Book, sheet: &Sheet) -> Vec<Item> {
    let mut out = own(book, sheet);
    out.extend(of_figure(book, sheet, None));
    out
}

/// The same for a screen, which draws the names of the building's grid itself, at one size whatever the zoom ([`grid::shown::ends`]).
pub fn on_screen(book: &Book, sheet: &Sheet) -> Vec<Item> {
    let mut out = own(book, sheet);
    out.extend(length::items(book, sheet));
    out.extend(grid::shown::nameless(book, sheet));
    out
}

fn own(book: &Book, sheet: &Sheet) -> Vec<Item> {
    let mut out = title::items(book, sheet);
    out.extend(legend::items(book, sheet));
    out.extend(list::items(book, sheet));
    out.extend(view_title::items(book, sheet));
    out
}

/// What a figure draws beside its items: parts by their profile alone, and the building's grid, sized for 1:`n` or for the scale
/// it is drawn for.
pub fn of_figure(book: &Book, figure: &Sheet, n: Option<f64>) -> Vec<Item> {
    let mut out = length::items(book, figure);
    out.extend(grid::shown::items(book, figure, n));
    out
}

/// What the title block, the legend and the lists of `sheet` take up on it, each of their lines and labels by itself.
pub fn boxes(book: &Book, sheet: &Sheet) -> Vec<Bounds> {
    let all = [title::items(book, sheet), legend::items(book, sheet), list::items(book, sheet)];
    all.iter().flatten().filter_map(|i| Shape::of(book, i).bounds()).collect()
}

/// Items being made, drawn again when what they say or where they lie differs: their state is what they are made of.
pub(crate) struct Made {
    /// What their ids begin with.
    of: &'static str,
    from: Vec<u8>,
    pub out: Vec<Item>,
}

impl Made {
    /// `at` are the numbers their place follows from.
    pub fn new(of: &'static str, at: &[f64]) -> Self {
        let mut made = Self { of, from: Vec::new(), out: Vec::new() };
        made.at(at);
        made
    }

    /// The numbers that the place of what is added from now on follows from too.
    pub fn at(&mut self, at: &[f64]) {
        self.from.extend(at.iter().flat_map(|x| x.to_bits().to_le_bytes()));
    }

    pub fn add(&mut self, size: Size, body: Body, said: &str) -> &mut Item {
        let nonce = (self.from.iter().copied().chain(said.bytes()))
            .fold(0x811c_9dc5, |h: u32, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
        let id = format!("{}/{}", self.of, self.out.len());
        let meta = Meta { id, version: 1, nonce, deleted: false, order: OrderKey::first(), at_ms: 0 };
        self.out.push(Item {
            meta,
            medium: Medium::TechnicalPen,
            size,
            dash: Dash::Solid,
            colour: None,
            opacity: Opacity::FULL,
            outline: Outline::None,
            light: None,
            burn: None,
            rubs: false,
            on: None,
            tied: None,
            high: None,
            mark: Mark::default(),
            stood: false,
            veil: None,
            place: Place::IDENTITY,
            body,
        });
        let last = self.out.len() - 1;
        &mut self.out[last]
    }

    /// A line through `points`, its pen `k` times as wide as on paper.
    pub fn line(&mut self, size: Size, k: f64, points: impl IntoIterator<Item = Point2>) -> Option<&mut Item> {
        let mut points = points.into_iter();
        let start = points.next()?;
        let spans: Vec<Span> = points.map(|to| Span::Line { to }).collect();
        let path = ludwig_plane::path::Path::new(start, &spans, Tol::RESOLUTION).ok()?;
        Some(self.add(size, Body::Path(Path::new(path, PAPER * k)), ""))
    }
}
