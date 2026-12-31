//! What is drawn on the views of the building, where it lies in the model (V153, VC2): the lines alone, for 3D to show among
//! the solids. A section or an elevation stands there with the lines it got from the solids, as any other figure.
//!
//! A mark is as it is on the 2D view, on its layer and in its colour, with its dashes. What has no line is not there: a dot, a
//! picture, and a text in the hand's font. An area shows its rim, or the lines it is hatched with.
//!
//! The lines that make no solid are of the model as the solids are, so 3D shows them as it opens ([`loose`], V227); the rest of
//! what is drawn is a switch of the view.

mod open;

pub use open::section;

use crate::cache::Derived;
use crate::dash;
use crate::frame::Frame;
use crate::hit::Shape;
use crate::model::{Anchor, Body, Book, Item, Place, Sheet};
use crate::outline::{self, Node};
use crate::paint::{self, Geom, Part, Rgba};
use crate::pen::Dash;
use crate::placed::{self, eye_under};
use crate::{Point2, Point3};
use ludwig_plane::path::Path;

/// One straight piece in the model, mm, and its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece3 {
    pub ends: [Point3; 2],
    pub colour: Rgba,
}

/// The pieces of every live view of the building, in the order of the stack.
pub fn pieces(book: &Book) -> Vec<Piece3> {
    let mut out = Vec::new();
    let shown = placed::figures(book).filter(|s| placed::seen_as(s).is_some());
    shown.for_each(|sheet| of(book, sheet, sheet.live(), &mut out));
    grid(book, &mut out);
    out
}

/// The pieces of the lines that no solid is made from, and of the blocks that lie among them. None is of a hidden sheet, nor of
/// one that is filled from the solids: it says nothing that they don't.
pub fn loose(book: &Book) -> Vec<Piece3> {
    let mut out = Vec::new();
    let drawn = |s: &&Sheet| placed::seen_as(s).is_some() && s.head.shows.is_none() && !s.head.hidden;
    for sheet in placed::figures(book).filter(drawn) {
        let mut made = Vec::new();
        for part in book.parts.iter().filter(|p| !p.meta.deleted && p.def.of.0 == sheet.head.meta.id) {
            made.extend(part.def.drawn().map(|line| &line.0));
        }
        let line = |i: &&Item| matches!(i.body, Body::Stroke(_) | Body::Line(_) | Body::Path(_) | Body::View(_));
        of(book, sheet, sheet.live().filter(line).filter(|i| !made.contains(&&i.meta.id)), &mut out);
    }
    grid(book, &mut out);
    out
}

/// The same as a painter takes it.
pub fn bytes(book: &Book) -> Vec<u8> {
    packed(&pieces(book))
}

/// For each end x, y, z as `f32`, then the colour's red, green, blue and alpha, a byte each.
pub fn packed(pieces: &[Piece3]) -> Vec<u8> {
    let mut out = Vec::new();
    for piece in pieces {
        for end in piece.ends {
            [end.x, end.y, end.z].iter().for_each(|n| out.extend((*n as f32).to_le_bytes()));
            out.extend(piece.colour.0.to_be_bytes());
        }
    }
    out
}

/// The building's grid lies on the ground, once.
fn grid(book: &Book, out: &mut Vec<Piece3>) {
    on(book, &Frame::plan(Point3::default()), crate::grid::shown::ground(book).iter(), out);
}

fn of<'a>(book: &Book, sheet: &Sheet, items: impl Iterator<Item = &'a Item>, out: &mut Vec<Piece3>) {
    // A sketch over a view of the model is seen from there alone, not in it.
    if let Anchor::View { frame: frame @ Frame::Plane { .. }, .. } = &sheet.head.anchor
        && eye_under(sheet).is_none()
    {
        on(book, frame, items, out);
    }
}

fn on<'a>(book: &Book, frame: &Frame, items: impl Iterator<Item = &'a Item>, out: &mut Vec<Piece3>) {
    let mut put = |ends: [Point2; 2], colour| {
        if let [Some(a), Some(b)] = ends.map(|p| frame.to_world(p)) {
            out.push(Piece3 { ends: [a, b], colour });
        }
    };
    for item in items {
        let derived = Derived::of(book, item);
        // A line of the hand by its middle, not round its ink.
        let pen = || book.dressed(item, None).pen();
        if let Shape::Line(nodes) = &derived.shape {
            let pen = pen();
            along(nodes, pen.dash, &mut |ends| put(ends, paint::colour(pen)));
            continue;
        }
        // Nor one of a line type made by hand by its strengths, whose dashes would lie apart where they are laid longer.
        if let (Body::Path(body), Some(first)) = (&item.body, derived.parts.first())
            && let (Dash::Made(_), Geom::Path { place, width, .. }) = (pen().dash, &first.geom)
        {
            along(&noded(&body.path, *place, *width), pen().dash, &mut |ends| put(ends, paint::colour(pen())));
            continue;
        }
        for Part { geom, colour } in &derived.parts {
            let mut put = |ends| put(ends, *colour);
            match geom {
                Geom::Lines { segs, .. } => segs.iter().for_each(|ends| put(*ends)),
                Geom::Path { path, place, width, dash } => {
                    along(&noded(path, *place, *width), *dash, &mut put);
                }
                Geom::Ink(ring) => round(ring, &mut put),
                Geom::Rings(rings) | Geom::Stretches { rings, .. } => rings.iter().for_each(|r| round(r, &mut put)),
                _ => {}
            }
        }
    }
}

fn noded(path: &Path, place: Place, width: f64) -> Vec<Node> {
    outline::points(path).into_iter().map(|p| Node { at: place.apply(p), r: width / 2.0 }).collect()
}

fn along(nodes: &[Node], dash: Dash, put: &mut impl FnMut([Point2; 2])) {
    for run in dash::seen(nodes, dash) {
        run.windows(2).for_each(|pair| put([pair[0].at, pair[1].at]));
    }
}

fn round(ring: &[Point2], put: &mut impl FnMut([Point2; 2])) {
    (0..ring.len()).for_each(|i| put([ring[i], ring[(i + 1) % ring.len()]]));
}
