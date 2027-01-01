//! Bodies as they are seen from one side: the lines of an elevation, in closed form on the plane of the view.
//!
//! An edge shows where its faces meet at an angle, a round face where it turns away. Each such line is split where it
//! meets another, and one point near the middle of each piece decides for all of it: it is hidden when the solids cover it
//! on both its sides. Nothing is asked at a border, where the answer would hang on rounding. Of lines that lie on each
//! other the nearest is kept. What lies before the plane is cut away, and the cut hides what is behind it.
//!
//! An arc seen at a slant is a part of an ellipse. A turned face is seen along its axis or square to it; at a slant it is
//! refused by name.

mod changed;
mod laid;
mod oval;
mod rising;
mod scene;
mod tilted;
mod turned;

use crate::body::{Body, Course};
use crate::draft::{Cylinder, Surface};
use crate::near::each_close;
use crate::section::{CutArc, Unclear};
use crate::surface::{Flat, SLANT, across, covers, holds, rolled};
use ludwig_math::area::{Span, loop_crossings};
use ludwig_math::cubics::cubics_meet;
use ludwig_math::curve::{Arc3, Circle2, Line2, Plane};
use ludwig_math::free::{Free, Near, Way};
use ludwig_math::intersect::{Hits2, LineLine2, circle_circle_2d, line_circle_2d, line_line_2d};
use ludwig_math::interval::Box3;
use ludwig_math::num::{atan2, cos, normalize_angle, sin};
use ludwig_math::oval::Other;
use ludwig_math::sorted::{ranked, sort_by};
use ludwig_math::tol::{RESOLUTION, Tol};
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir2, Dir3, Point2, Point3, Vec2, Vec3};
use std::cell::OnceCell;
use std::f64::consts::{PI, TAU};
use std::fmt;

pub use laid::Laid;
pub use scene::Scene;

/// A line of the view, or a part of a circle or an ellipse, seen or hidden all along.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    /// Which of the bodies, and the two faces it lies between; the outline of a round face names that face twice.
    pub body: usize,
    pub faces: [usize; 2],
    /// In the view's own x and y.
    pub ends: [Point2; 2],
    /// How it goes from the one to the other.
    pub span: Span,
    /// How far before the plane of the view it lies, less than 0 behind it, where all of it lies as far.
    pub depth: Option<f64>,
    pub hidden: bool,
}

/// Why bodies cannot be drawn from a side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unseen {
    /// The plane of the view goes through this body and does not cut it.
    Uncut { body: usize, why: Unclear },
    /// So many lines cross in the view that it would take minutes.
    Much,
}

impl fmt::Display for Unseen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unseen::Uncut { why, .. } => why.fmt(f),
            Unseen::Much => f.write_str("too many lines cross behind it"),
        }
    }
}

impl std::error::Error for Unseen {}

/// Points of the view this near are one, mm.
const NEAR: f64 = 10.0 * RESOLUTION;
/// How far to each side of a line one looks whether it is covered, mm; two cuts nearer than twice this are one.
const BESIDE: f64 = 1e-4;
/// Where on a piece one asks whether it is covered, from 0 to 1. Not in its middle: over that a symmetric solid has the seam of
/// two round faces, which is no line and splits nothing, and by rounding neither of the two may cover a point right under it.
const ASKED: f64 = 0.4643;
/// A face whose normal is this near to square to the way of looking is seen edge on.
const EDGE_ON: f64 = 1e-9;
/// Two faces whose normals differ by less than this angle join smoothly, radians: under 0.002 degrees. Two of the arcs that stand
/// for a smooth curve may turn that much where it is nearly straight.
const SMOOTH: f64 = 3e-5;

/// The most work a view may be: two lines whose boxes meet count one, and four where one is an ellipse or a cubic, as that
/// takes four times as long or more. The largest that is taken is some seconds (X24).
const MOST: usize = 8_000_000;

/// Every line of the bodies that lie behind the plane of the view, where they stand. The view's z points to the eye.
pub fn seen(bodies: &[(&Body, Transform)], view: &Frame) -> Result<Vec<Seen>, Unseen> {
    let all: Vec<_> = bodies.iter().enumerate().map(|(i, (body, at))| (i, *body, *at)).collect();
    Scene::new(view).look(&all)
}

/// What the lines at the places `wanted` show, each one's pieces in order; the others only cross and cover them.
fn shown(
    placed: &[(&Body, &Placed)],
    all: &[&Strand],
    boxes: &[Box3],
    wanted: &[usize],
) -> Result<Vec<Vec<Seen>>, Unseen> {
    let shaded = shaded(all);
    let mut lines: Vec<Vec<Seen>> = vec![vec![]; wanted.len()];
    // The rest goes on without them, by its own numbers.
    let left: Vec<usize> = (0..all.len()).filter(|i| !shaded[*i]).collect();
    let mut number = vec![None; all.len()];
    left.iter().enumerate().for_each(|(n, i)| number[*i] = Some(n));
    let (slots, wanted): (Vec<usize>, Vec<usize>) =
        wanted.iter().enumerate().filter_map(|(slot, i)| Some((slot, number[*i]?))).unzip();
    let all: Vec<&Strand> = left.iter().map(|i| all[*i]).collect();
    let boxes: Vec<Box3> = left.iter().map(|i| boxes[*i]).collect();
    // Counted for all of the view and not for what is wanted: a look says the same whatever was looked at before.
    let mut work = 0;
    if 2 * all.len() * all.len() > MOST {
        let hard = |i: usize| matches!(all[i].bend, Some(Bend::Oval(_)));
        each_close(&boxes, &boxes, |i, j| work += if hard(i) || hard(j) { 4 } else { 1 });
    }
    // Each two were met from both sides.
    if work / 2 > MOST {
        return Err(Unseen::Much);
    }
    for (slot, found) in slots.into_iter().zip(drawn(placed, &all, &boxes, &wanted)) {
        lines[slot] = found;
    }
    Ok(lines)
}

/// Which strands lie wholly behind another one on the very same line of the view, as the rows of a floor's tiles do from the
/// front. Nothing of them shows, and where they would split or stand for a third, the one before them does.
fn shaded(all: &[&Strand]) -> Vec<bool> {
    let deep = |s: &Strand| if let (None, Depth::Straight(d)) = (&s.bend, &s.depth) { Some(*d) } else { None };
    // From the lower end on, with the depth at each.
    let laid = |s: &Strand| {
        let ([a, b], [near, far]) = (s.ends.map(|p| (p.x, p.y)), deep(s)?);
        Some(if a <= b { ([a, b], [near, far]) } else { ([b, a], [far, near]) })
    };
    let laid: Vec<_> = (0..all.len()).filter_map(|i| laid(all[i]).map(|(ends, depth)| (i, ends, depth))).collect();
    // Those of one line have one sum, and few others have it too: a long list is ranked by that, and only what is left sorted.
    let sum = |[a, b]: [(f64, f64); 2]| a.0 + 3.0 * a.1 + 5.0 * b.0 + 7.0 * b.1 + 0.0;
    let mut order: Vec<_> = ranked(laid.iter().map(|l| sum(l.1))).into_iter().map(|i| laid[i]).collect();
    let on = |[a, b]: [(f64, f64); 2]| [a.0, a.1, b.0, b.1];
    let along = |a: [f64; 4], b: [f64; 4]| {
        a.iter().zip(&b).map(|(a, b)| a.partial_cmp(b).expect("a finite point")).find(|o| o.is_ne())
    };
    for alike in order.chunk_by_mut(|a, b| sum(a.1) == sum(b.1)) {
        sort_by(alike, |a, b| along(on(a.1), on(b.1)).unwrap_or(a.0.cmp(&b.0)));
    }
    let mut shaded = vec![false; all.len()];
    for same in order.chunk_by(|a, b| a.1 == b.1).filter(|same| same.len() > 1) {
        // The nearest that the plane of the view leaves whole, and of those as near a cut or the earliest.
        let mut first: Option<&(usize, _, [f64; 2])> = None;
        for one in same.iter().filter(|s| s.2.iter().all(|d| *d <= NEAR)) {
            let nearer = |o: &&(usize, _, [f64; 2])| {
                let (a, b) = (one.2[0] + one.2[1], o.2[0] + o.2[1]);
                a > b || a == b && all[one.0].cut && !all[o.0].cut
            };
            if first.as_ref().is_none_or(nearer) {
                first = Some(one);
            }
        }
        let Some((first, _, near)) = first else { continue };
        for (i, _, far) in same.iter().filter(|s| s.0 != *first && !all[s.0].cut) {
            let before = [0, 1].map(|k| near[k] - far[k]);
            // Clearly nearer: a third that is as near as the one behind is then farther than the one before.
            shaded[*i] = before.iter().all(|d| *d > 2.0 * NEAR) || before == [0.0; 2] && (all[*first].cut || first < i);
        }
    }
    shaded
}

/// The same for strands none of which is shaded.
fn drawn(placed: &[(&Body, &Placed)], all: &[&Strand], boxes: &[Box3], wanted: &[usize]) -> Vec<Vec<Seen>> {
    let ready = Ready::of(all);
    let (cuts, beside) = meetings(&ready, boxes, wanted);
    let mut pieces = vec![];
    for (n, cuts) in cuts.into_iter().enumerate().filter(|(n, _)| !all[wanted[*n]].cut) {
        let s = all[wanted[n]];
        let mut from = 0.0;
        for to in cuts {
            let asked = from + (to - from) * ASKED;
            pieces.push(Piece { of: n, from, to, asked, at: s.at(asked), depth: s.depth(asked) });
            from = to;
        }
    }
    let covered = covered(placed, all, wanted, &pieces);
    let mut lines: Vec<Vec<Seen>> = vec![vec![]; wanted.len()];
    // The strand and the place on it where the last line ends, to go on from there.
    let mut open: Option<(usize, f64, f64)> = None;
    for (piece, hidden) in pieces.iter().zip(covered) {
        let (s, lines) = (all[wanted[piece.of]], &mut lines[piece.of]);
        let instead = |o: &usize| within(&boxes[*o], piece.at) && ready.stands_for(*o, wanted[piece.of], piece);
        if piece.depth > NEAR || !hidden && s.buried || beside[piece.of].iter().any(instead) {
            open = None;
            continue;
        }
        let from = match open {
            Some((of, from, to))
                if of == piece.of && to == piece.from && lines.last().is_some_and(|l| l.hidden == hidden) =>
            {
                lines.pop();
                from
            }
            _ => piece.from,
        };
        open = Some((piece.of, from, piece.to));
        lines.push(Seen {
            body: 0,
            faces: s.faces,
            ends: [s.at(from), s.at(piece.to)],
            span: s.span([from, piece.to]),
            depth: s.level(),
            hidden,
        });
    }
    lines
}

/// A line of the view before it is known how much of it shows, from 0 at its start to 1 at its end.
#[derive(PartialEq)]
struct Strand {
    faces: [usize; 2],
    ends: [Point2; 2],
    bend: Option<Bend>,
    depth: Depth,
    /// Where the plane of the view cuts a body: drawn by the section, and it hides what lies on it farther off.
    cut: bool,
    /// Its own body lies right before it. It shows only where the plane cuts that away and leaves less behind it than two
    /// lines are apart: there it parts nothing.
    buried: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Bend {
    Round {
        circle: Circle2,
        from: f64,
        /// Counter-clockwise above zero.
        sweep: f64,
    },
    Oval(Free),
}

/// How near the eye a strand is, above zero before the plane of the view.
#[derive(PartialEq)]
enum Depth {
    Straight([f64; 2]),
    /// A circle or an ellipse seen edge on: its centre's depth, how far out it reaches, how much nearer it is there and half way
    /// between, and how far along the line from the centre it starts and ends.
    Round {
        centre: f64,
        wide: f64,
        lean: f64,
        rise: f64,
        along: [f64; 2],
    },
    /// A cubic: its depth at its ends and at the two control points between them.
    Cubic([f64; 4]),
    /// One seen at a slant: its centre's depth, and how much nearer it is by the cosine and by the sine of the angle it is seen at.
    Swing {
        centre: f64,
        rise: [f64; 2],
    },
}

impl Strand {
    fn line(faces: [usize; 2], [a, b]: [Point3; 2]) -> Strand {
        let depth = Depth::Straight([a.z, b.z]);
        Strand { faces, ends: [flat(a), flat(b)], bend: None, depth, cut: false, buried: false }
    }

    fn at(&self, t: f64) -> Point2 {
        match self.bend {
            _ if t == 0.0 => self.ends[0],
            _ if t == 1.0 => self.ends[1],
            Some(Bend::Round { circle, from, sweep }) => circle.at(from + sweep * t),
            Some(Bend::Oval(oval)) => oval.at(t),
            None => self.ends[0].lerp(self.ends[1], t),
        }
    }

    /// What it follows between two of its places.
    fn span(&self, [from, to]: [f64; 2]) -> Span {
        match self.bend {
            Some(Bend::Round { circle, sweep, .. }) => Span::Arc { center: circle.center, ccw: sweep > 0.0 },
            Some(Bend::Oval(oval)) => Span::Free { way: oval.piece([from, to], self.at(from), self.at(to)).way() },
            None => Span::Line,
        }
    }

    fn depth(&self, t: f64) -> f64 {
        let mix = |[a, b]: [f64; 2]| a + (b - a) * t;
        match self.depth {
            Depth::Swing { centre, rise } => {
                let (from, sweep) = self.bend.map_or((0.0, 0.0), |b| b.turn());
                let angle = from + sweep * t;
                centre + rise[0] * cos(angle) + rise[1] * sin(angle)
            }
            Depth::Straight(ends) => mix(ends),
            Depth::Cubic(all) => rising::depth(all, t),
            Depth::Round { centre, wide, lean, rise, along } => {
                let w = mix(along) / wide;
                centre + lean * w + rise * ((1.0 - w) * (1.0 + w)).max(0.0).sqrt()
            }
        }
    }

    /// Between which depths it lies, the farthest first.
    fn depths(&self) -> [f64; 2] {
        let round = |centre: f64, a: f64, b: f64| [centre - a.abs() - b.abs(), centre + a.abs() + b.abs()];
        match self.depth {
            Depth::Straight([a, b]) => [a.min(b), a.max(b)],
            Depth::Cubic(all) => {
                [all.iter().fold(f64::INFINITY, |l, z| l.min(*z)), all.iter().fold(f64::NEG_INFINITY, |h, z| h.max(*z))]
            }
            Depth::Round { centre, lean, rise, .. } => round(centre, lean, rise),
            Depth::Swing { centre, rise } => round(centre, rise[0], rise[1]),
        }
    }

    /// How deep it lies, where all of it lies as deep.
    fn level(&self) -> Option<f64> {
        let [far, near] = self.depths();
        (near - far <= RESOLUTION).then_some(0.5 * (far + near))
    }

    fn length(&self) -> f64 {
        match &self.bend {
            Some(Bend::Round { circle, sweep, .. }) => circle.radius * sweep.abs(),
            Some(Bend::Oval(oval)) => oval.length(),
            None => self.ends[0].distance(self.ends[1]),
        }
    }

    /// Square to it at a place, of length one.
    fn aside(&self, t: f64) -> Vec2 {
        let v = match self.bend {
            Some(Bend::Round { circle, .. }) => self.at(t) - circle.center,
            Some(Bend::Oval(oval)) => oval.tangent(t).vec().perp(),
            None => (self.ends[1] - self.ends[0]).perp(),
        };
        v * (1.0 / v.length())
    }

    /// Where on it a point lies, when it does; `near` is its own curve made ready, once it was asked.
    fn on<'a>(&'a self, near: &OnceCell<Near<'a>>, p: Point2) -> Option<f64> {
        let (t, long) = match &self.bend {
            Some(Bend::Round { circle, from, sweep }) => {
                let r = p - circle.center;
                if (r.length() - circle.radius).abs() > NEAR {
                    return None;
                }
                let turn = normalize_angle((atan2(r.y, r.x) - from) * sweep.signum());
                // Just before its start is not nearly a whole turn on.
                let turn = if turn > 0.5 * (TAU + sweep.abs()) { turn - TAU } else { turn };
                (turn / sweep.abs(), self.length())
            }
            Some(Bend::Oval(oval)) => {
                let near = near.get_or_init(|| oval.near());
                let (t, at) = near.reaches(p, 2.0 * NEAR).then(|| near.nearest(p))?;
                return (at.distance(p) <= NEAR).then_some(t);
            }
            None => {
                let (d, long) = (self.ends[1] - self.ends[0], self.length());
                if d.cross(p - self.ends[0]).abs() > NEAR * long {
                    return None;
                }
                (d.dot(p - self.ends[0]) / (long * long), long)
            }
        };
        (t * long >= -NEAR && (t - 1.0) * long <= NEAR).then(|| t.clamp(0.0, 1.0))
    }

    /// Where the plane of the view cuts it.
    fn through(&self) -> Vec<f64> {
        match self.depth {
            Depth::Straight([a, b]) if (a > 0.0) != (b > 0.0) => vec![a / (a - b)],
            Depth::Round { centre, wide, lean, rise, along: [a, b] } => {
                let half = oval::level(centre, [lean, rise]).into_iter().filter(|k| sin(*k) >= 0.0);
                half.map(|k| (wide * cos(k) - a) / (b - a)).collect()
            }
            Depth::Swing { centre, rise } => {
                let (from, sweep) = self.bend.map_or((0.0, 1.0), |b| b.turn());
                let share = |k: f64| normalize_angle((k - from) * sweep.signum()) / sweep.abs();
                oval::level(centre, rise).into_iter().map(share).collect()
            }
            Depth::Cubic(all) => rising::levels(all),
            Depth::Straight(_) => vec![],
        }
    }

    fn bounds(&self) -> Box3 {
        let mut b = Box3::around(self.ends.map(|p| Point3::new(p.x, p.y, 0.0))).expect("two points");
        let mut with = |p: Point2| b = b.with(Point3::new(p.x, p.y, 0.0));
        match &self.bend {
            Some(Bend::Round { circle, from, sweep }) => {
                for quarter in 0..4 {
                    let angle = 0.5 * PI * f64::from(quarter);
                    if normalize_angle((angle - from) * sweep.signum()) <= sweep.abs() {
                        with(circle.at(angle));
                    }
                }
            }
            Some(Bend::Oval(oval)) => {
                let own = oval.bbox();
                [own.min, own.max].into_iter().for_each(with);
            }
            None => {}
        }
        b
    }
}

/// Strands whose curves are made ready once, each when it is first asked.
struct Ready<'a> {
    all: &'a [&'a Strand],
    nears: Vec<OnceCell<Near<'a>>>,
}

impl<'a> Ready<'a> {
    fn of(all: &'a [&'a Strand]) -> Self {
        Self { all, nears: all.iter().map(|_| OnceCell::new()).collect() }
    }

    /// Where on the strand `i` a place of the view lies.
    fn on(&self, i: usize, p: Point2) -> Option<f64> {
        self.all[i].on(&self.nears[i], p)
    }

    /// Whether the strand `own` is drawn in place of a piece of another, the strand `of`: it runs along it and lies nearer, or as
    /// near and is the earlier of the two.
    fn stands_for(&self, own: usize, of: usize, piece: &Piece) -> bool {
        self.on(own, piece.at).is_some_and(|t| {
            let depth = self.all[own].depth(t);
            let nearer = depth - piece.depth;
            depth <= NEAR && (nearer > NEAR || nearer >= -NEAR && (self.all[own].cut || own < of))
        })
    }
}

/// A part of a strand that no other line crosses.
struct Piece {
    /// Which of the wanted strands.
    of: usize,
    from: f64,
    to: f64,
    /// The place that decides for all of it, where that is in the view, and how near the eye.
    asked: f64,
    at: Point2,
    depth: f64,
}

fn flat(p: Point3) -> Point2 {
    Point2::new(p.x, p.y)
}

/// Where each of the wanted strands has to be split, its end last, and which others it meets.
fn meetings(ready: &Ready, boxes: &[Box3], wanted: &[usize]) -> (Vec<Vec<f64>>, Vec<Vec<usize>>) {
    let all = ready.all;
    let mut cuts: Vec<Vec<f64>> = wanted.iter().map(|i| all[*i].through()).collect();
    let mut beside = vec![vec![]; wanted.len()];
    let mut nth = vec![None; all.len()];
    for (n, i) in wanted.iter().enumerate() {
        nth[*i] = Some(n);
    }
    let own: Vec<Box3> = wanted.iter().map(|i| boxes[*i]).collect();
    each_close(&own, boxes, |n, other| {
        let one = wanted[n];
        // Two that are both wanted are found twice.
        if one == other || nth[other].is_some() && other < one {
            return;
        }
        let (i, j) = (one.min(other), one.max(other));
        let (a, b) = (all[i], all[j]);
        let mut met = false;
        let both = |p: &Point2| within(&boxes[i], *p) && within(&boxes[j], *p);
        for p in crossings(a, b).into_iter().chain(a.ends).chain(b.ends).filter(both) {
            if let (Some(s), Some(t)) = (ready.on(i, p), ready.on(j, p)) {
                nth[i].into_iter().for_each(|n: usize| cuts[n].push(s));
                nth[j].into_iter().for_each(|n: usize| cuts[n].push(t));
                met = true;
            }
        }
        if met {
            nth[i].into_iter().for_each(|n: usize| beside[n].push(j));
            nth[j].into_iter().for_each(|n: usize| beside[n].push(i));
        }
    });
    for (i, cuts) in wanted.iter().zip(&mut cuts) {
        let s = all[*i];
        let gap = 2.0 * BESIDE / s.length();
        cuts.retain(|t| *t > gap && *t < 1.0 - gap);
        sort_by(cuts, f64::total_cmp);
        cuts.dedup_by(|b, a| *b - *a <= gap);
        cuts.push(1.0);
    }
    (cuts, beside)
}

/// Whether a place of the view may lie on what has this box: outside it nothing does.
fn within(b: &Box3, p: Point2) -> bool {
    let hair = 2.0 * NEAR;
    p.x >= b.min.x - hair && p.x <= b.max.x + hair && p.y >= b.min.y - hair && p.y <= b.max.y + hair
}

/// Where the lines, circles or ellipses two strands run on meet, and with an ellipse a few places more.
fn crossings(a: &Strand, b: &Strand) -> Vec<Point2> {
    let line = |s: &Strand| Line2::through(s.ends[0], s.ends[1]);
    let hits = match (&a.bend, &b.bend) {
        (None, None) => {
            let (Some(k), Some(l)) = (line(a), line(b)) else { return vec![] };
            return match line_line_2d(&k, &l, Tol::RESOLUTION) {
                LineLine2::Point { at, .. } => vec![at],
                _ => vec![],
            };
        }
        (Some(Bend::Round { circle, .. }), None) => line(b).map(|l| line_circle_2d(&l, circle, Tol::RESOLUTION)),
        (None, Some(Bend::Round { circle, .. })) => line(a).map(|l| line_circle_2d(&l, circle, Tol::RESOLUTION)),
        (Some(Bend::Round { circle, .. }), Some(Bend::Round { circle: other, .. })) => {
            Some(circle_circle_2d(circle, other, Tol::RESOLUTION))
        }
        _ => {
            let whole = |s: &Strand| match &s.bend {
                Some(bend) => bend.whole().map(Other::Oval),
                None => line(s).map(Other::Line),
            };
            return match (whole(a), whole(b)) {
                (Some(Other::Oval(oval)), Some(other)) | (Some(other), Some(Other::Oval(oval))) => oval.meets(&other),
                (None, Some(other)) => a.cubic(&other),
                (Some(other), None) => b.cubic(&other),
                // Two cuts split no line.
                (None, None) if !(a.cut && b.cut) => match (a.points(), b.points()) {
                    (Some(a), Some(b)) => cubics_meet(&a, &b),
                    _ => vec![],
                },
                _ => vec![],
            };
        }
    };
    match hits {
        Some(Hits2::Tangent(p)) => vec![p],
        Some(Hits2::Two(p, q)) => vec![p, q],
        _ => vec![],
    }
}

/// Where a body stands before the eye.
struct Placed {
    /// From the view to the body's own coordinates, and the way to the eye there.
    own: Transform,
    eye: Vec3,
    /// What each face lies on, and its loops there.
    surfaces: Vec<Surface>,
    flats: Vec<Vec<Flat>>,
    /// The body's own box of each face in the view.
    boxes: Vec<Box3>,
    /// The loops the plane of the view cuts from it.
    cut: Vec<Flat>,
    /// Its faces hide nothing, as those of glass; where it is cut it hides as any other.
    clear: bool,
}

impl Placed {
    /// It with all the body's lines. `number` says which body it is where it cannot be drawn.
    fn new(number: usize, body: &Body, to: Transform, clear: bool) -> Result<(Self, Vec<Strand>), Unseen> {
        let mut all = vec![];
        let own = to.inverse();
        let eye = own.apply_vec(Vec3::new(0.0, 0.0, 1.0));
        let mut edges = vec![];
        let mut boxes: Vec<Option<Box3>> = vec![None; body.faces.len()];
        for j in body.joints() {
            let course = body.run(j.ends, j.arc);
            let b = bounds(&course, &to);
            for f in j.faces {
                boxes[f] = Some(boxes[f].map_or(b, |a| a.union(b)));
            }
            edges.push((j, course));
        }
        let boxes: Vec<Box3> = boxes.into_iter().map(|b| b.expect("a face has edges")).collect();
        let surfaces = body.faces.iter().map(|f| f.surface).collect();
        let flats = body.faces.iter().map(|f| body.flat(f)).collect();
        let mut placed = Placed { own, eye, surfaces, flats, boxes, cut: vec![], clear };
        for (face, f) in body.faces.iter().enumerate() {
            if f.surface.patch().is_some() {
                // It may bulge past its edges.
                let origin = own.apply_point(Point3::ORIGIN).to_vec();
                let [x, y, z] = [Dir3::X, Dir3::Y, Dir3::Z].map(|n| {
                    let n = own.apply_vec(n.vec());
                    let (low, high) = body.reach(f, &placed.flats[face], n);
                    (low - origin.dot(n), high - origin.dot(n))
                });
                placed.boxes[face] = Box3 { min: Point3::new(x.0, y.0, z.0), max: Point3::new(x.1, y.1, z.1) };
            }
        }
        let whole = placed.boxes.iter().copied().reduce(Box3::union).expect("a body has faces");
        // All of it before the plane.
        if whole.min.z >= -NEAR {
            placed.boxes.clear();
            return Ok((placed, all));
        }
        for (j, course) in &edges {
            let front = |f: usize, p: Point3| outward(&body.faces[f].surface, p);
            let [f, g] = j.faces.map(|f| front(f, course.middle()));
            // A smooth joint shows where the faces turn away all along it.
            let away = |t: f64| front(j.faces[0], course.at(t)).dot(eye).abs() <= SMOOTH;
            if f.cross(g).length() <= SMOOTH && f.dot(g) > 0.0 && ![0.25, 0.5, 0.75].into_iter().all(away) {
                continue;
            }
            match course {
                Course::Straight(ends) => {
                    // Along an edge of a twisted face the way it looks changes evenly: what holds at both ends holds between them.
                    let looks_away = |p: &Point3| j.faces.iter().all(|f| front(*f, *p).dot(eye) < -EDGE_ON);
                    let buried = ends.iter().all(looks_away);
                    all.push(Strand { buried, ..Strand::line(j.faces, ends.map(|p| to.apply_point(p))) });
                }
                Course::Round(arc) => {
                    all.extend(round(j.faces, arc, &to, eye));
                }
                Course::Oval(arc) => all.extend(oval::strands(j.faces, arc, &to)),
                Course::Helix(h) => all.extend(rising::helix(j.faces, h, &to)),
            }
        }
        for (face, f) in body.faces.iter().enumerate() {
            if let Some(of) = f.surface.patch() {
                let lines = match &f.surface {
                    Surface::Turned(t) if t.ball().is_some() && body.trimmed(f, &placed.flats[face]) => {
                        Some(turned::horizon(body, face, t, &placed.flats[face], &to, eye))
                    }
                    Surface::Turned(t) => turned::outline(face, t, &placed.flats[face], &to, eye),
                    _ => None,
                };
                all.extend(lines.unwrap_or_else(|| rising::outline(face, &of, &placed.flats[face], &to, eye)));
            }
            if let Surface::Cylinder(c) = &f.surface {
                let lines = outline(c, &placed.flats[face], eye);
                all.extend(lines.into_iter().map(|l| Strand::line([face; 2], l.map(|p| to.apply_point(p)))));
            }
        }
        if whole.max.z > NEAR {
            placed.cut_open(body, &to, &mut all).map_err(|why| Unseen::Uncut { body: number, why })?;
        }
        all.retain(|s| s.length() > 2.0 * BESIDE);
        Ok((placed, all))
    }

    /// Cuts it by the plane of the view.
    fn cut_open(&mut self, body: &Body, to: &Transform, all: &mut Vec<Strand>) -> Result<(), Unclear> {
        let away = Dir3::new(-self.eye).expect("a way to look");
        let section = body.section(&Plane::new(self.own.apply_point(Point3::ORIGIN), away))?;
        for l in &section.loops {
            let points: Vec<Point2> = l.points.iter().map(|p| flat(to.apply_point(*p))).collect();
            let mut spans = vec![];
            for (i, arc) in l.arcs.iter().enumerate() {
                let ends = [points[i], points[(i + 1) % points.len()]];
                let bend = arc.map(|a| match a {
                    CutArc::Round(a) => bend(&a, to, ends),
                    CutArc::Oval(a) => {
                        let lay = |v| to.apply_vec(v);
                        let way = a.way(flat(to.apply_point(a.center)), |v| Vec2::new(lay(v).x, lay(v).y));
                        Bend::Oval(Free::through(ends[0], way, ends[1]))
                    }
                    CutArc::Bent(by) => {
                        let [a, b] = by.map(|p| flat(to.apply_point(p)));
                        Bend::Oval(Free::through(ends[0], Way::Cubic { a, b }, ends[1]))
                    }
                });
                let depth = Depth::Straight([0.0; 2]);
                let strand = Strand { faces: [l.faces[i]; 2], ends, bend, depth, cut: true, buried: false };
                spans.push(strand.span([0.0, 1.0]));
                all.push(strand);
            }
            self.cut.push(Flat { points, spans, closed: true, waves: vec![] });
        }
        Ok(())
    }

    /// Whether a face lies before the point `p` of a line, as seen a little beside it at `q`. All in the body's coordinates.
    fn before(&self, body: &Body, face: usize, p: Point3, q: Point3, depth: f64) -> bool {
        let surface = &body.faces[face].surface;
        // It is no longer there before the plane of the view.
        let there = |t: f64| depth + t <= NEAR && covers(surface, &self.flats[face], q + self.eye * t);
        match surface {
            Surface::Plane(plane) => {
                let rate = plane.normal().vec().dot(self.eye);
                let (high, beside) = (plane.signed_distance(p), plane.signed_distance(q));
                rate.abs() > EDGE_ON && high.abs() > NEAR && -high / rate > 0.0 && there(-beside / rate)
            }
            Surface::Turned(t) if !t.follows(self.eye) => {
                t.sights(p, q, self.eye).into_iter().any(|t| t > 0.0 && there(t))
            }
            Surface::Turned(_) | Surface::Rising(_) => {
                let of = surface.patch().expect("one of the two");
                let b = &self.boxes[face];
                let (far, size) = (b.max.z.min(NEAR) - depth + NEAR, b.max.distance(b.min));
                // Up to its box there is nothing of the face: the ray begins there.
                let empty = b.min.z - depth - 1.0;
                if empty > 0.0 {
                    let from = q + self.eye * empty;
                    return far > empty
                        && of.pierced(from, self.eye, far - empty).into_iter().any(|(t, _)| there(empty + t));
                }
                far > 0.0 && of.sights([p, q], self.eye, far, size).into_iter().any(there)
            }
            Surface::Cylinder(c) => {
                let Some((middle, half)) = c.sight(p, self.eye, NEAR) else { return false };
                let on = (c.out(p) - c.radius).abs() <= NEAR;
                let mut ways = [-1.0, 1.0].map(|s| (s, middle + s * half));
                if ways[1].1.abs() < ways[0].1.abs() {
                    ways.swap(0, 1);
                }
                // On the surface itself the nearer of the two is the point one looks from.
                let ways = &ways[usize::from(on)..];
                let beside = c.sight(q, self.eye, 0.0);
                ways.iter().any(|(s, t)| *t > 0.0 && beside.is_some_and(|(m, h)| there(m + s * h)))
            }
        }
    }
}

impl Cylinder {
    /// Where a line of sight through `p` meets the round surface: how far along it the middle between the two places lies, and
    /// how far each is from there. `None` when it passes by more than `limit` outside, or looks along the axis.
    fn sight(&self, p: Point3, eye: Vec3, limit: f64) -> Option<(f64, f64)> {
        let (l, x, y) = (self.axis.to_uv(p).to_vec(), self.axis.x().vec().dot(eye), self.axis.y().vec().dot(eye));
        let way = Vec2::new(x, y);
        let rate = way.length();
        if rate <= EDGE_ON {
            return None;
        }
        let past = way.cross(l).abs() / rate;
        (past <= self.radius + limit).then(|| {
            let half = ((self.radius - past) * (self.radius + past)).max(0.0).sqrt();
            (-l.dot(way) / (rate * rate), half / rate)
        })
    }
}

/// Which way a surface looks at a point of it, out of the solid.
fn outward(s: &Surface, p: Point3) -> Vec3 {
    match s {
        Surface::Plane(p) => p.normal().vec(),
        Surface::Cylinder(c) => {
            let q = c.axis.to_uv(p);
            (c.axis.x() * q.x + c.axis.y() * q.y) * (c.way() / c.out(p))
        }
        Surface::Turned(t) => t.front(p),
        Surface::Rising(r) => r.front(p),
    }
}

/// The box of an edge in the view.
fn bounds(course: &Course, to: &Transform) -> Box3 {
    let back = to.inverse();
    let ways = [Dir3::X, Dir3::Y, Dir3::Z].map(|n| back.apply_vec(n.vec()));
    let (center, [x, y, z]) = match course {
        Course::Straight(ends) => return Box3::around(ends.map(|p| to.apply_point(p))).expect("two points"),
        Course::Round(arc) => (arc.circle.frame.origin, ways.map(|n| arc.reach(n))),
        Course::Oval(arc) => (arc.center, ways.map(|n| arc.reach(n))),
        Course::Helix(h) => (h.axis.origin, ways.map(|n| h.reach(n))),
    };
    let c = to.apply_point(center);
    Box3 { min: c + Vec3::new(x.0, y.0, z.0), max: c + Vec3::new(x.1, y.1, z.1) }
}

/// An arc seen face on, between its ends in the view.
fn bend(arc: &Arc3, to: &Transform, ends: [Point2; 2]) -> Bend {
    let center = flat(to.apply_point(arc.circle.frame.origin));
    let (from, mid) = (ends[0] - center, flat(to.apply_point(arc.middle())) - center);
    // Its middle lies less than half a turn on.
    let sweep = if from.cross(mid) > 0.0 { arc.sweep } else { -arc.sweep };
    Bend::Round { circle: Circle2 { center, radius: arc.circle.radius }, from: atan2(from.y, from.x), sweep }
}

/// The strands of an arc: one when it is seen face on or at a slant, or straight ones when it is seen edge on, each all
/// near or all far.
fn round(faces: [usize; 2], arc: &Arc3, to: &Transform, eye: Vec3) -> Vec<Strand> {
    let frame = &arc.circle.frame;
    let place = |angle: f64| to.apply_point(arc.at(angle));
    let across = frame.z().vec().cross(eye);
    if across.length() <= SLANT {
        let [a, b] = [place(0.0), place(arc.sweep)];
        let ends = [flat(a), flat(b)];
        let depth = Depth::Straight([a.z, b.z]);
        return vec![Strand { faces, ends, bend: Some(bend(arc, to, ends)), depth, cut: false, buried: false }];
    }
    oval::strands(faces, &oval::laid(arc, across), to)
}

/// The upright lines along which a round face turns away from the eye, in the body's coordinates.
fn outline(c: &Cylinder, flats: &[Flat], eye: Vec3) -> Vec<[Point3; 2]> {
    let across_eye = c.axis.z().vec().cross(eye);
    if across_eye.length() <= SLANT {
        return vec![];
    }
    let mut lines = vec![];
    let Some((least, most)) = across(&flats[0]) else { return lines };
    let turn = atan2(across_eye.dot(c.axis.y().vec()), across_eye.dot(c.axis.x().vec()));
    for angle in [turn, turn + PI] {
        let x = angle * c.radius * c.way();
        // The first turn in which it lies on the face, if it does.
        let x = x + ((least - x) / c.round()).ceil() * c.round();
        if x > most {
            continue;
        }
        lines.extend(stretches(flats, x).into_iter().map(|h| h.map(|y| rolled(c, Point2::new(x, y)))));
    }
    lines
}

/// From where to where an upright line lies within a face, in the face's own coordinates.
fn stretches(flats: &[Flat], x: f64) -> Vec<[f64; 2]> {
    let mut hits = vec![];
    for l in flats {
        // Square to `up` on the left is −x.
        if l.waves.is_empty() {
            loop_crossings(&l.points, &l.spans, Dir2::Y, -x, &mut hits);
        } else {
            hits.extend(l.heights(x));
        }
    }
    sort_by(&mut hits, f64::total_cmp);
    hits.chunks_exact(2).map(|h| [h[0], h[1]]).collect()
}

/// For each piece whether it is covered on both its sides.
fn covered(placed: &[(&Body, &Placed)], all: &[&Strand], wanted: &[usize], pieces: &[Piece]) -> Vec<bool> {
    let mut faces = vec![];
    let mut boxes = vec![];
    for (i, (_, p)) in placed.iter().enumerate().filter(|(_, (_, p))| !p.clear) {
        faces.extend((0..p.boxes.len()).map(|f| (i, f)));
        boxes.extend(p.boxes.iter().map(|b| b.expand(BESIDE)));
    }
    // From the point on towards the eye.
    let top = boxes.iter().fold(0.0, |t, b| b.max.z.max(t));
    let rays: Vec<Box3> = pieces
        .iter()
        .map(|p| Box3 { min: Point3::new(p.at.x, p.at.y, p.depth), max: Point3::new(p.at.x, p.at.y, top.max(p.depth)) })
        .collect();
    let sides = |p: &Piece| {
        let w = all[wanted[p.of]].aside(p.asked) * BESIDE;
        [p.at + w, p.at - w]
    };
    let whole = |p: &Placed| p.boxes.iter().copied().reduce(Box3::union);
    let cuts: Vec<(Box3, &Vec<Flat>)> =
        placed.iter().filter(|(_, p)| !p.cut.is_empty()).filter_map(|(_, p)| Some((whole(p)?, &p.cut))).collect();
    let cut = |q: Point2| cuts.iter().any(|(b, c)| within(b, q) && holds(c, q));
    let before = |i: usize, side: usize, k: usize| {
        let ((b, face), piece) = (faces[k], &pieces[i]);
        let (body, placed) = placed[b];
        let own = |q: Point2| placed.own.apply_point(Point3::new(q.x, q.y, piece.depth));
        placed.before(body, face, own(piece.at), own(sides(piece)[side]), piece.depth)
    };
    // Most lines that show do so on the side that is looked at first, and most faces that cover one side cover both.
    let mut found: Vec<[bool; 2]> = pieces.iter().map(|p| sides(p).map(cut)).collect();
    each_close(&rays, &boxes, |i, k| {
        if !found[i][0] && before(i, 0, k) {
            found[i] = [true, found[i][1] || before(i, 1, k)];
        }
    });
    let open: Vec<usize> = (0..pieces.len()).filter(|i| found[*i] == [true, false]).collect();
    let rays: Vec<Box3> = open.iter().map(|i| rays[*i]).collect();
    each_close(&rays, &boxes, |n, k| found[open[n]][1] = found[open[n]][1] || before(open[n], 1, k));
    found.into_iter().map(|s| s == [true; 2]).collect()
}
