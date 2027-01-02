//! What is drawn on the views of the building, where it lies in the model (V153, VC2): its lines, its filled areas
//! and its texts, for 3D to show among the solids. A section or an elevation stands there with the lines it got from the solids, as any other figure.
//!
//! A mark is as it is on the 2D view, on its layer and in its colour, with its dashes. A text in the hand's font has the strokes of our
//! lettering ([`letters`]). A picture is not there.
//!
//! The lines that make no solid, the hatches and the texts are of the model as the solids are, so 3D shows them as it opens ([`loose`], V227); the rest of
//! what is drawn is a switch of the view.

mod fill;
mod letters;
mod open;
mod under;

pub use open::section;
pub use under::{Drawn, Eye, Met, Pyramid, drawn, edges, under, within};

use crate::across;
use crate::cache::Derived;
use crate::dash;
use crate::frame::Frame;
use crate::hit::Shape;
use crate::layer::DrawnOn;
use crate::model::{Body, Book, Fill, Item, Place, Sheet};
use crate::outline::{self, Node};
use crate::paint::{self, Geom, Part, Rgba};
use crate::pen::Dash;
use crate::placed;
use crate::section;
use crate::{Point2, Point3, Vec2};
use ludwig_plane::path::Path;

/// One straight piece in the model, mm, and its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece3 {
    pub ends: [Point3; 2],
    pub colour: Rgba,
}

/// One triangle of a filled area in the model, and its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face3 {
    pub corners: [Point3; 3],
    pub colour: Rgba,
}

/// What 3D paints of what is drawn.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Painted {
    /// The filled areas, those on one plane together and in the order they are drawn: one hides what it covers on its own plane, and
    /// the solids and the planes hide each other by how deep they lie.
    pub areas: Vec<(Frame, Vec<Face3>)>,
    pub pieces: Vec<Piece3>,
}

/// The pieces of every live view of the building, in the order of the stack.
pub fn pieces(book: &Book) -> Vec<Piece3> {
    painted(book, true).pieces
}

/// The pieces of the lines that no solid is made from, and of the hatches, texts and blocks that lie among them. None is of a hidden sheet, nor of
/// one that is filled from the solids: it says nothing that they don't.
pub fn loose(book: &Book) -> Vec<Piece3> {
    painted(book, false).pieces
}

/// The box in the model, from its least corner to its greatest, of each thing that 3D paints: `all` as in [`pieces`], or as in [`loose`].
/// What a view shows when it is to show everything. The building's grid has none, as on a drawing.
pub fn reach(book: &Book, all: bool) -> Vec<[Point3; 2]> {
    let both = |a: Point3, b: Point3, of: fn(f64, f64) -> f64| Point3::new(of(a.x, b.x), of(a.y, b.y), of(a.z, b.z));
    let (mut boxes, mut its) = (Vec::new(), Vec::new());
    each(book, all, &mut |_, frame, item| {
        its.clear();
        on(book, frame, item, &mut its);
        let ends = its.iter().flat_map(|piece: &Piece3| piece.ends).map(|p| [p, p]);
        boxes.extend(ends.reduce(|[a, b], [c, d]| [both(a, c, f64::min), both(b, d, f64::max)]));
    });
    boxes
}

/// All that is drawn there, or only what makes no solid.
pub fn painted(book: &Book, all: bool) -> Painted {
    let mut out = Painted::default();
    each(book, all, &mut |_, frame, item| out.add(book, frame, std::iter::once(item)));
    // The building's grid lies on the ground, once.
    out.add(book, &Frame::plan(Point3::default()), crate::grid::shown::lying(book).iter());
    out
}

/// What 3D shows of what is drawn, item by item with the plane it lies on: `all` of it, or only what makes no solid.
fn each<'a>(book: &'a Book, all: bool, take: &mut impl FnMut(&'a Sheet, &Frame, &'a Item)) {
    // A sketch over a view of the model is seen from there alone, not in it: it is no figure.
    for sheet in placed::figures(book).filter(|s| placed::seen_as(s).is_some() && (all || across::of_model(s))) {
        let mut on = |item| {
            if let Some(plane) = section::plane_of(sheet, item) {
                take(sheet, &plane, item);
            }
        };
        if all {
            // A line of another drawing is there once, where it is drawn.
            sheet.own().for_each(&mut on);
        } else {
            across::loose(book, sheet).for_each(&mut on);
        }
    }
}

impl Painted {
    fn add<'a>(&mut self, book: &Book, frame: &Frame, items: impl Iterator<Item = &'a Item>) {
        for item in items {
            let derived = Derived::of(book, item);
            stroked(book, frame, item, &derived, &mut self.pieces);
            for part in &derived.parts {
                let Geom::Rings(rings) = &part.geom else { continue };
                let corners = fill::filled(rings).into_iter().filter_map(|t| {
                    let [Some(a), Some(b), Some(c)] = t.map(|p| frame.to_world(p)) else { return None };
                    Some(Face3 { corners: [a, b, c], colour: part.colour })
                });
                match self.areas.last_mut() {
                    Some((on, faces)) if on == frame => faces.extend(corners),
                    _ => self.areas.push((*frame, corners.collect())),
                }
            }
        }
    }

    /// As a painter takes it, little endian: how many planes have areas, and how many corners those of each have, a `u32` each; then for
    /// each corner, and after them for each end of a piece, x, y, z as `f32` and the colour's red, green, blue and alpha, a byte each.
    pub fn bytes(&self) -> Vec<u8> {
        let corners = |faces: &Vec<Face3>| faces.len() as u32 * 3;
        let mut out = (self.areas.len() as u32).to_le_bytes().to_vec();
        out.extend(self.areas.iter().flat_map(|(_, faces)| corners(faces).to_le_bytes()));
        let mut put = |at: Point3, colour: Rgba| {
            [at.x, at.y, at.z].iter().for_each(|n| out.extend((*n as f32).to_le_bytes()));
            out.extend(colour.0.to_be_bytes());
        };
        let faces = self.areas.iter().flat_map(|(_, faces)| faces);
        faces.for_each(|face| face.corners.iter().for_each(|at| put(*at, face.colour)));
        self.pieces.iter().for_each(|piece| piece.ends.iter().for_each(|at| put(*at, piece.colour)));
        out
    }
}

/// The lines of an item and the rims of its filled areas.
fn on(book: &Book, frame: &Frame, item: &Item, out: &mut Vec<Piece3>) {
    let derived = Derived::of(book, item);
    stroked(book, frame, item, &derived, out);
    for part in &derived.parts {
        if let Geom::Rings(rings) = &part.geom {
            rings.iter().for_each(|r| round(r, &mut |ends| put(frame, ends, part.colour, out)));
        }
    }
}

fn put(frame: &Frame, ends: [Point2; 2], colour: Rgba, out: &mut Vec<Piece3>) {
    if let [Some(a), Some(b)] = ends.map(|p| frame.to_world(p)) {
        out.push(Piece3 { ends: [a, b], colour });
    }
}

/// The lines of an item.
fn stroked(book: &Book, frame: &Frame, item: &Item, derived: &Derived, out: &mut Vec<Piece3>) {
    let mut put = |ends, colour| put(frame, ends, colour, out);
    // A line of the hand by its middle, not round its ink.
    let pen = || book.dressed(item, DrawnOn::default()).pen();
    if let Shape::Line(nodes) = &derived.shape {
        let pen = pen();
        return along(nodes, pen.dash, &mut |ends| put(ends, paint::colour(pen)));
    }
    // Nor one of a line type made by hand by its strengths, whose dashes would lie apart where they are laid longer.
    if let (Body::Path(body), Some(first)) = (&item.body, derived.parts.first())
        && let (Dash::Made(_), Geom::Path { place, width, .. }) = (pen().dash, &first.geom)
    {
        return along(&noded(&body.path, *place, *width), pen().dash, &mut |ends| put(ends, paint::colour(pen())));
    }
    // Nor the outline of a hatch.
    let rings = match (&item.body, &derived.shape) {
        (Body::Hatch(h), Shape::Area(r) | Shape::Edge(r)) if matches!(h.fill, Fill::Pattern(_) | Fill::Section(_)) => {
            &r[..]
        }
        _ => &[],
    };
    let mut outline = None;
    for part in &derived.parts {
        match part.geom {
            Geom::Ink(_) if !rings.is_empty() => outline = Some(part.colour),
            _ => pieces_of(part, &mut |ends| put(ends, part.colour)),
        }
    }
    if let Some(colour) = outline {
        rings.iter().for_each(|ring| round(ring, &mut |ends| put(ends, colour)));
    }
}

/// The straight pieces of a part; none of what has no line.
fn pieces_of(part: &Part, put: &mut impl FnMut([Point2; 2])) {
    match &part.geom {
        // A dot as a short stroke, as in a line of dots.
        Geom::Dots { at, r } => at.iter().for_each(|p| put([*p - Vec2::new(*r, 0.0), *p + Vec2::new(*r, 0.0)])),
        Geom::Text { frame, corners, text } => letters::strokes(*frame, corners, text, put),
        Geom::Lines { segs, .. } => segs.iter().for_each(|ends| put(*ends)),
        Geom::Path { path, place, width, dash } => along(&noded(path, *place, *width), *dash, put),
        Geom::Ink(ring) => round(ring, put),
        Geom::Stretches { rings, .. } => rings.iter().for_each(|r| round(r, put)),
        _ => {}
    }
}

/// Parts that a tool shows on a sheet of this frame, as pieces in the model; the page writes its words itself.
pub fn shown(frame: &Frame, parts: &[Part]) -> Vec<[Point3; 2]> {
    let mut out = Vec::new();
    let mut put = |ends: [Point2; 2]| {
        if let [Some(a), Some(b)] = ends.map(|p| frame.to_world(p)) {
            out.push([a, b]);
        }
    };
    for part in parts {
        match &part.geom {
            Geom::Rings(rings) => rings.iter().for_each(|r| round(r, &mut put)),
            Geom::Text { .. } => {}
            _ => pieces_of(part, &mut put),
        }
    }
    out
}

fn noded(path: &Path, place: Place, width: f64) -> Vec<Node> {
    outline::points(path).into_iter().map(|p| Node::even(place.apply(p), width / 2.0)).collect()
}

fn along(nodes: &[Node], dash: Dash, put: &mut impl FnMut([Point2; 2])) {
    for run in dash::seen(nodes, dash) {
        run.windows(2).for_each(|pair| put([pair[0].at, pair[1].at]));
    }
}

fn round(ring: &[Point2], put: &mut impl FnMut([Point2; 2])) {
    (0..ring.len()).for_each(|i| put([ring[i], ring[(i + 1) % ring.len()]]));
}
