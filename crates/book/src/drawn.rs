//! What a painter is handed: shapes with a colour, whatever they were made from.

use crate::bounds::path_bounds;
use crate::dry::Dry;
use crate::media;
use crate::pen::{Dash, Pen};
use crate::place::Place;
use crate::{Point2, Vec2};

pub use crate::rgba::Rgba;

/// The pen colour and its stored opacity. The medium supplies the colour when omitted.
pub fn colour(pen: Pen) -> Rgba {
    let m = media::of(pen.medium);
    Rgba((pen.colour.unwrap_or(m.ink).0 & 0xff_ffff) << 8 | u32::from(pen.opacity.alpha()))
}

/// One thing to draw.
#[derive(Clone, Debug, PartialEq)]
pub enum Geom {
    /// A closed outline, filled with the non-zero rule.
    Ink(Vec<Point2>),
    /// The stretches of one stroke that crossed papers: closed outlines filled together with the non-zero rule, so
    /// its ink stays even where they cross. `cut`: the painter shows only what lies on the sheet's paper.
    Stretches { rings: Vec<Vec<Point2>>, cut: bool },
    /// What a stick left. The painter lays its paint down, together with that of the sticks before it.
    Dry(Dry),
    /// Closed rings, filled together with the even-odd rule.
    Rings(Vec<Vec<Point2>>),
    /// Separate segments stroked at a width in sheet units.
    Lines { segs: Vec<[Point2; 2]>, width: f64 },
    /// An analytic centreline with a uniform nib. The painter strokes its circular arcs.
    Path { path: ludwig_plane::path::Path, place: Place, width: f64, dash: Dash },
    /// A line without end through `at`, or from there along `along` alone, as wide on the screen at any zoom. The painter draws
    /// what the window shows of it, and nothing on a print.
    Endless { at: Point2, along: Vec2, both: bool },
    /// Round dots of a radius in sheet units.
    Dots { at: Vec<Point2>, r: f64 },
    /// A closed outline stroked thin and dashed (a lasso, a selection).
    Frame(Vec<Point2>),
    /// Lines of text. `frame` is the first line's top left, then that point moved one em along the line and one
    /// em down the page, all placed: the painter sets text at size 1 in that frame. `corners` bound it.
    Text { frame: [Point2; 3], corners: [Point2; 4], text: String },
    /// A round lens of radius `r` about `c`: the painter shows what lies beneath it `power` times larger, under
    /// the part's colour as a tint, and smaller through a thick glass edge `edge` wide inside the rim (0 for none).
    Lens { c: Point2, r: f64, power: f64, edge: f64 },
    /// A kept picture: the painter lays the bytes named by `hash` on its corners, clockwise from the top left.
    Image { corners: [Point2; 4], hash: String },
    /// What follows shows only inside this closed ring, until an empty one.
    Clip(Vec<Point2>),
    /// What follows is printed: each ink multiplies with what lies under it, until this says no more.
    Press(bool),
    /// The lines that follow are picked, until this says no more: on the screen each is wide enough to stand out at any zoom.
    Lit(bool),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub geom: Geom,
    pub colour: Rgba,
}

impl Part {
    /// Every point of the part, for bounds.
    pub fn points(&self) -> Box<dyn Iterator<Item = Point2> + '_> {
        match &self.geom {
            Geom::Ink(p) | Geom::Frame(p) | Geom::Clip(p) | Geom::Dots { at: p, .. } => Box::new(p.iter().copied()),
            Geom::Rings(rings) | Geom::Stretches { rings, .. } => Box::new(rings.iter().flatten().copied()),
            Geom::Dry(dry) => Box::new(dry.corners()),
            Geom::Lines { segs, .. } => Box::new(segs.iter().flatten().copied()),
            Geom::Path { path, place, .. } => Box::new(
                std::iter::once(place.apply(path.start()))
                    .chain(path_bounds(path, *place).into_iter().flat_map(|b| [b.min, b.max])),
            ),
            Geom::Press(_) | Geom::Lit(_) => Box::new(std::iter::empty()),
            Geom::Endless { at, .. } => Box::new(std::iter::once(*at)),
            Geom::Text { frame, corners, .. } => Box::new(frame.iter().chain(corners).copied()),
            Geom::Lens { c, r, .. } => Box::new([*c - Vec2::new(*r, *r), *c + Vec2::new(*r, *r)].into_iter()),
            Geom::Image { corners, .. } => Box::new(corners.iter().copied()),
        }
    }

    /// The part moved by `d`.
    pub fn moved(&self, d: Vec2) -> Part {
        let f = |p: &Point2| *p + d;
        let all = |ps: &[Point2]| ps.iter().map(f).collect();
        let geom = match &self.geom {
            Geom::Ink(p) => Geom::Ink(all(p)),
            Geom::Frame(p) => Geom::Frame(all(p)),
            Geom::Clip(p) => Geom::Clip(all(p)),
            Geom::Press(on) => Geom::Press(*on),
            Geom::Lit(on) => Geom::Lit(*on),
            Geom::Rings(rings) => Geom::Rings(rings.iter().map(|r| all(r)).collect()),
            Geom::Stretches { rings, cut } => {
                Geom::Stretches { rings: rings.iter().map(|r| all(r)).collect(), cut: *cut }
            }
            Geom::Dry(dry) => Geom::Dry(dry.moved(d)),
            Geom::Lines { segs, width } => {
                Geom::Lines { segs: segs.iter().map(|s| s.map(|p| f(&p))).collect(), width: *width }
            }
            Geom::Path { path, place, width, dash } => {
                Geom::Path { path: path.clone(), place: Place::translate(d).after(place), width: *width, dash: *dash }
            }
            Geom::Endless { at, along, both } => Geom::Endless { at: f(at), along: *along, both: *both },
            Geom::Dots { at, r } => Geom::Dots { at: all(at), r: *r },
            Geom::Text { frame, corners, text } => {
                Geom::Text { frame: frame.map(|p| f(&p)), corners: corners.map(|p| f(&p)), text: text.clone() }
            }
            Geom::Lens { c, r, power, edge } => Geom::Lens { c: f(c), r: *r, power: *power, edge: *edge },
            Geom::Image { corners, hash } => Geom::Image { corners: corners.map(|p| f(&p)), hash: hash.clone() },
        };
        Part { geom, colour: self.colour }
    }
}
