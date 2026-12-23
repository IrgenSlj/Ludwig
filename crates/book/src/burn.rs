//! What a laser does to a line or an area (PLAN A6): cut through, scored, or engraved. As a light is, it is of the pen: the
//! line stays exact, a copy keeps it, and the file for the machine is made from the line, never from the look (`crate::laser`).
//!
//! How deep an engraving goes is the pen's size, from a mark to a relief. No watts and no speed: the same depth takes other
//! numbers on every machine and in every wood, so those are set at the machine.

use crate::hatch;
use crate::hit::Bounds;
use crate::json::names;
use crate::model::{Hatch, Place};
use crate::paint::{Geom, Part, Rgba};
use crate::pen::{Dash, Medium, Pen, Size};
use crate::{Point2, Vec2, screen};
use ludwig_plane::path::Path;

/// One of the three jobs of a laser, in the order a machine does them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Burn {
    /// An area is burnt away line by line, or a line is drawn into the face.
    Engrave,
    /// A thin line into the face, to fold at or to read.
    Score,
    /// Right through.
    #[default]
    Cut,
}

names!(Burn { Engrave: "engrave", Score: "score", Cut: "cut" });

/// Burnt wood: what is left of it in a cut, the brown of its edge, and the light the far edge of a hollow catches.
const COAL: Rgba = Rgba(0x1f12_0aff);
const BROWN: Rgba = Rgba(0x7446_1eff);
const GLINT: Rgba = Rgba(0xffef_d066);
/// How far apart the lines of an engraving are, mm, and the most of them.
const PITCH: f64 = 0.5;
const LINES: f64 = 600.0;

impl Burn {
    /// The drawer, as a hand asks for them: the cut first.
    pub const ALL: [Burn; 3] = [Burn::Cut, Burn::Score, Burn::Engrave];

    /// The pen it draws with: a thin line, and for an engraving how deep it goes.
    pub fn pen(self, deep: Size) -> Pen {
        let size = if self == Burn::Engrave { deep } else { Size::default() };
        Pen { medium: Medium::Pen, size, burn: Some(self), ..Pen::default() }
    }
}

const fn at(Rgba(colour): Rgba, alpha: u32) -> Rgba {
    Rgba(colour & !0xff | alpha)
}

/// How dark an engraving is, of 255: from a mark to a relief.
fn tone(deep: Size) -> u32 {
    deep.through(80.0, 130.0, 185.0).clamp(50.0, 230.0).round() as u32
}

/// Lines burnt together, `width` wide on the sheet.
pub fn lines(paths: &[&Path], place: Place, width: f64, pen: Pen, burn: Burn) -> Vec<Part> {
    let mut out = Vec::new();
    let mut line = |wide: f64, colour: Rgba| {
        for p in paths {
            let geom = Geom::Path { path: (*p).clone(), place, width: wide * width, dash: Dash::Solid };
            out.push(Part { geom, colour });
        }
    };
    match burn {
        Burn::Cut => {
            line(4.5, at(BROWN, 0x1e));
            line(2.6, at(BROWN, 0x50));
            line(1.0, COAL);
        }
        Burn::Score => {
            line(2.4, at(BROWN, 0x28));
            line(0.8, at(BROWN, 0xd8));
        }
        Burn::Engrave => {
            line(2.2, at(BROWN, tone(pen.size)));
            line(1.0, at(BROWN, tone(pen.size)));
        }
    }
    out
}

/// An engraved area: the brown floor with the lines it was burnt in, the shadow of its upper edge and the light on the lower.
pub(crate) fn area(h: &Hatch, pen: Pen, place: &dyn Fn(Point2) -> Point2, k: f64) -> Vec<Part> {
    let mm = hatch::PX_PER_MM * h.scale * k;
    let rings: Vec<Vec<Point2>> =
        hatch::drawn(h, h.scale).into_iter().map(|r| r.into_iter().map(place).collect()).collect();
    let Some(b) = Bounds::of(rings.iter().flatten().copied()) else { return Vec::new() };
    let deep = mm * pen.size.through(0.25, 0.5, 0.9).clamp(0.1, 1.2);
    let pitch = (PITCH * mm).max((b.max.y - b.min.y) / LINES);
    let count = ((b.max.y - b.min.y) / pitch).round().max(1.0) as u32;
    let row = |i: u32| b.max.y - (f64::from(i) + 0.5) * pitch;
    let segs = (0..count).map(|i| [Point2::new(b.min.x, row(i)), Point2::new(b.max.x, row(i))]).collect();
    // All round the area but for the area itself, moved: what of that lies in the area is the shade of its edge.
    let edge = |by: Vec2| {
        let (lo, hi) = (b.min - Vec2::new(1.0, 1.0) * (4.0 * deep), b.max + Vec2::new(1.0, 1.0) * (4.0 * deep));
        let round = vec![lo, Point2::new(hi.x, lo.y), hi, Point2::new(lo.x, hi.y)];
        let moved = rings.iter().map(|r| r.iter().map(|&p| p + by).collect());
        Geom::Rings([round].into_iter().chain(moved).collect())
    };
    let shade = |by: f64, colour| Part { geom: edge(Vec2::new(by, -by)), colour };
    vec![
        Part { geom: Geom::Clip(screen::stencil(&rings)), colour: BROWN },
        Part { geom: Geom::Rings(rings.clone()), colour: at(BROWN, tone(pen.size)) },
        Part { geom: Geom::Lines { segs, width: 0.4 * pitch }, colour: at(COAL, tone(pen.size) / 3) },
        shade(deep, at(COAL, 0x48)),
        shade(0.5 * deep, at(COAL, 0x60)),
        shade(-0.4 * deep, GLINT),
        Part { geom: Geom::Clip(Vec::new()), colour: BROWN },
    ]
}
