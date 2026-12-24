//! A screen print (PLAN A5): a hatch whose fill is ink pushed through a screen. Its rings are the stencil, exactly; its colour is
//! the pen's. What shows is derived here.
//!
//! Every ink has a screen of its own, and a printer never lays two of them down quite in the same place: all of one ink is
//! moved by the same hair, which follows from its colour. Inks are transparent, so one over another multiplies. Dust leaves
//! pinholes. A tone is dots on a turned grid, as large as the tone asks, cut off by the stencil.

use crate::grain::hash3;
use crate::hatch;
use crate::hit::Bounds;
use crate::model::{Fill, Hatch};
use crate::paint::{Geom, Part, colour};
use crate::pen::Pen;
use crate::{Point2, Vec2};
use ludwig_math::area::polygon_area;
use ludwig_math::sorted::sort_by;
use ludwig_plane::snip::Ring;

/// How the squeegee laid the ink.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pulled {
    /// In dots: from where the tone is full to where it has run out. `None` lays an even film.
    pub tone: Option<[Point2; 2]>,
}

/// How far an ink's screen may lie from its place, mm at the scale it was laid: a hair.
const HAIR: f64 = 0.4;
/// The dots' pitch, mm, and the part of the paper they cover at the full tone, where they just do not touch, and at the end.
const PITCH: f64 = 1.5;
const FULL: f64 = 0.76;
const FAINT: f64 = 0.05;
/// How many sizes of dot there are, and the most cells a print is worked out in.
const SIZES: usize = 12;
const CELLS: f64 = 20_000.0;
/// The grids an ink may lie on: directions whose sides are whole numbers, so they are exact.
const TURNS: [[f64; 3]; 6] =
    [[1.0, 0.0, 1.0], [4.0, 3.0, 5.0], [12.0, 5.0, 13.0], [3.0, 4.0, 5.0], [5.0, 12.0, 13.0], [15.0, 8.0, 17.0]];

/// A print through a stencil with these rings.
pub fn print(rings: Vec<Ring>, pulled: Pulled, scale: f64) -> Hatch {
    let mut rings = rings.into_iter().map(|r| r.into_iter().map(|(p, _)| p).collect());
    Hatch {
        fill: Fill::Screen(pulled),
        boundary: rings.next().unwrap_or_default(),
        holes: rings.collect(),
        spans: Vec::new(),
        scale,
    }
}

pub(crate) fn fault(pulled: &Pulled) -> Option<&'static str> {
    let ran = |[a, b]: [Point2; 2]| a.is_finite() && b.is_finite() && a.distance(b) > 0.0;
    pulled.tone.is_some_and(|t| !ran(t)).then_some("a tone runs from one point to another")
}

/// How far all of this ink lies from its place, mm.
pub fn astray(pen: Pen) -> Vec2 {
    let [u, v, w] = hash3(colour(pen).0 >> 8, 29, 3).map(part);
    let way = Vec2::new(u - 0.5, v - 0.5);
    let l = way.length();
    if l == 0.0 { way } else { way * (HAIR * (0.4 + 0.6 * w) / l) }
}

/// A hash as a number in 0..1.
fn part(v: u32) -> f64 {
    f64::from(v & 0xffff) / 65_536.0
}

/// The corners of the cells of a grid over a box.
pub(crate) fn cells(b: &Bounds, cell: f64) -> impl Iterator<Item = (i32, i32)> {
    let to = |v: f64| (v / cell).floor() as i32;
    let us = to(b.min.x)..=to(b.max.x);
    (to(b.min.y)..=to(b.max.y)).flat_map(move |v| us.clone().map(move |u| (u, v)))
}

/// A cell's size, larger where the box would need more than about `most`. One of no size at all is as small as can be
/// first, so that this ends.
pub(crate) fn sized(b: &Bounds, cell: f64, most: f64) -> f64 {
    let size = b.max - b.min;
    let mut cell = cell.max(f64::MIN_POSITIVE);
    while (size.x / cell + 2.0) * (size.y / cell + 2.0) > most {
        cell *= 1.5;
    }
    cell
}

/// The dots of a tone: a radius and its places, for each size. One that the stencil cuts off still prints what lies within,
/// so a row of dots takes all that its middle line, or one a dot's radius to either side, passes through.
fn dots(rings: &[Vec<Point2>], [from, to]: [Point2; 2], pen: Pen, b: &Bounds, mm: f64) -> Vec<(f64, Vec<Point2>)> {
    let pitch = sized(b, PITCH * mm, CELLS);
    let [x, y, l] = TURNS[hash3(colour(pen).0 >> 8, 7, 1)[0] as usize % TURNS.len()];
    let (along, run) = (Vec2::new(x / l, y / l), to - from);
    let radius = |i: usize| {
        let covers = FULL + (FAINT - FULL) * i as f64 / (SIZES - 1) as f64;
        pitch * (covers / std::f64::consts::PI).sqrt()
    };
    let mut out: Vec<_> = (0..SIZES).map(|i| (radius(i), Vec::new())).collect();
    // Along the rows and across them, in dots.
    let reach = radius(0) / pitch;
    let on = |p: &Point2| Vec2::new(p.to_vec().dot(along), p.to_vec().dot(along.perp())) * (1.0 / pitch);
    let across = || rings.iter().flatten().map(|p| on(p).y);
    let (low, high) = (across().fold(f64::MAX, f64::min), across().fold(f64::MIN, f64::max));
    let first = (low - reach).floor() as i32;
    let mut crossed =
        vec![[const { Vec::<f64>::new() }; 3]; ((high + reach).ceil() as i32 - first + 1).max(0) as usize];
    for ring in rings {
        for (i, p) in ring.iter().enumerate() {
            let (a, c) = (on(p), on(&ring[(i + 1) % ring.len()]));
            for (k, off) in [-reach, 0.0, reach].into_iter().enumerate() {
                let row = |y: f64| (y - off).ceil() as i32;
                for v in row(a.y.min(c.y))..row(a.y.max(c.y)) {
                    let t = (f64::from(v) + off - a.y) / (c.y - a.y);
                    crossed[(v - first) as usize][k].push(a.x + (c.x - a.x) * t);
                }
            }
        }
    }
    for (v, lines) in (first..).zip(&mut crossed) {
        let mut spans = Vec::new();
        for line in lines {
            sort_by(line, f64::total_cmp);
            spans.extend(line.chunks_exact(2).map(|w| [w[0] - reach, w[1] + reach]));
        }
        sort_by(&mut spans, |a, b| a[0].total_cmp(&b[0]));
        let mut next = i32::MIN;
        for [lo, hi] in spans {
            for u in next.max(lo.ceil() as i32)..=hi.floor() as i32 {
                let p = Point2::ORIGIN + (along * f64::from(u) + along.perp() * f64::from(v)) * pitch;
                let t = ((p - from).dot(run) / run.dot(run)).clamp(0.0, 1.0);
                out[(t * (SIZES - 1) as f64).round() as usize].1.push(p);
                next = u + 1;
            }
        }
    }
    out.retain(|(_, places)| !places.is_empty());
    out
}

/// Where dust kept the ink off: small rings that lie wholly in the print.
fn pinholes(h: &Hatch, b: &Bounds, mm: f64) -> Vec<Vec<Point2>> {
    let cell = sized(b, 4.5 * mm, CELLS);
    let mut out = Vec::new();
    for (x, y) in cells(b, cell) {
        let [u, v, w] = hash3(x as u32, y as u32, 41);
        if w & 3 != 0 {
            continue;
        }
        let at = Point2::new((f64::from(x) + part(u)) * cell, (f64::from(y) + part(v)) * cell);
        let r = mm * (0.05 + 0.17 * part(w >> 8) * part(w >> 8));
        let (long, wide) = (r * (1.0 + part(u >> 16)), r);
        let way = [(long, 0.0), (0.6 * long, 0.8 * wide), (-0.5 * long, 0.9 * wide), (-long, 0.1 * wide), (0.0, -wide)];
        let hole: Vec<Point2> = way.iter().map(|&(x, y)| at + Vec2::new(x, y)).collect();
        if hole.iter().all(|&p| hatch::contains(h, p)) {
            out.push(hole);
        }
    }
    out
}

/// The rings as one closed line to clip to: out along the first, with a way in to every hole and back, holes turned against it.
pub(crate) fn stencil(rings: &[Vec<Point2>]) -> Vec<Point2> {
    let Some((outer, holes)) = rings.split_first() else { return Vec::new() };
    let mut out = outer.clone();
    out.extend(outer.first());
    let ccw = polygon_area(outer) > 0.0;
    for hole in holes {
        let turned = (polygon_area(hole) > 0.0) == ccw;
        if turned {
            out.extend(hole.iter().rev())
        } else {
            out.extend(hole)
        }
        out.extend(if turned { hole.last() } else { hole.first() });
        out.extend(outer.first());
    }
    out
}

/// What a print draws: `place` lays its points on the sheet and `k` is how much larger it lies there.
pub(crate) fn parts(h: &Hatch, pulled: &Pulled, pen: Pen, place: &dyn Fn(Point2) -> Point2, k: f64) -> Vec<Part> {
    let mm = hatch::PX_PER_MM * h.scale;
    let ink = colour(pen);
    let by = astray(pen) * (mm * k);
    let lay = |ps: Vec<Point2>| -> Vec<Point2> { ps.into_iter().map(|p| place(p) + by).collect() };
    let mut rings = hatch::drawn(h, h.scale);
    let Some(b) = Bounds::of(rings.iter().flatten().copied()) else { return Vec::new() };
    let mut out = vec![Geom::Press(true)];
    match pulled.tone {
        None => {
            rings.extend(pinholes(h, &b, mm));
            out.push(Geom::Rings(rings.into_iter().map(lay).collect()));
        }
        Some(tone) => {
            out.push(Geom::Clip(lay(stencil(&rings))));
            out.extend(dots(&rings, tone, pen, &b, mm).into_iter().map(|(r, at)| Geom::Dots { at: lay(at), r: r * k }));
            out.push(Geom::Clip(Vec::new()));
        }
    }
    out.push(Geom::Press(false));
    out.into_iter().map(|geom| Part { geom, colour: ink }).collect()
}
