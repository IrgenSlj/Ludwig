//! A body cut by a plane: closed loops of straight pieces and arcs, each on the face it cuts.
//!
//! The cut is taken just above the plane, on the side its normal points to: a corner within its own tolerance of the
//! plane counts as below, and so does the lowest or highest point of an arc. So a plane through a floor, a sill or a
//! head has one meaning, and the loops always close.
//!
//! A plane level with a cylinder cuts its face in arcs, one upright to it in straight lines, and one that slants in
//! parts of an ellipse (`slant.rs`). A turned face is cut level, in circles, or through its axis, in its meridian. Any
//! other plane cuts a ball in a circle and a cone in an ellipse or an open curve (`cone.rs`). A ring's, and a face's
//! that rises as it turns, is followed round and drawn in cubics (`rising.rs`).

mod cone;
mod rising;
mod slant;
mod turned;

use crate::body::{Body, Course};
use crate::draft::{Cylinder, Surface};
use crate::surface::{Chart, SLANT, parallel};
use ludwig_math::area::{Span, loop_area};
use ludwig_math::curve::{Arc3, Plane};
use ludwig_math::free::Way;
use ludwig_math::num::{acos, atan2, bracketed_root, cos, normalize_angle, sin};
use ludwig_math::oval::{Form, OvalArc};
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::{MAX_TOL, RESOLUTION, Tol};
use ludwig_math::vec::{Point3, Vec2, Vec3};
use std::f64::consts::PI;
use std::fmt;

/// What a bent piece of a section follows, the way it runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CutArc {
    Round(Arc3),
    Oval(OvalArc),
    /// A cubic between the piece's ends, by its two control points.
    Bent([Point3; 2]),
}

/// One closed loop of a section. Seen with the plane's normal towards the eye, the solid lies on its left: an outline
/// runs counter-clockwise and a hole clockwise.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CutLoop {
    pub points: Vec<Point3>,
    /// The face each piece lies on, by its number: piece `i` runs from point `i` to the next.
    pub faces: Vec<usize>,
    /// The arc each piece follows; a straight one has none.
    pub arcs: Vec<Option<CutArc>>,
}

/// A body's section by a plane, and its area in mm².
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub loops: Vec<CutLoop>,
    pub area: f64,
}

/// Why a plane does not cut a body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unclear {
    /// The plane passes two joined corners of this face within their tolerances, and these say it goes between them
    /// where their places say it does not. Only corners of unlike tolerance can.
    Corners { face: usize },
    /// The plane goes so nearly along the axis of this cylinder that it cuts it in an ellipse too long to keep.
    Steep { face: usize },
}

impl fmt::Display for Unclear {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unclear::Corners { face } => {
                write!(
                    f,
                    "the plane passes corners of face {face} too closely for their tolerances to tell where it cuts"
                )
            }
            Unclear::Steep { face } => {
                write!(f, "the plane goes almost, but not quite, along the axis of the round face {face}")
            }
        }
    }
}

impl std::error::Error for Unclear {}

/// A plane cuts an arc twice at the most, a helix that goes less than once round three times, and the curve that two round bodies have
/// in common four times.
const CUTS: usize = 4;

/// A curve in space that the plane may cut more than twice: its two ends and, between them, where it stands still across the plane.
struct Bent<A, B> {
    stops: Vec<f64>,
    at: A,
    /// Which way it goes at a parameter, and how it bends there.
    bends: B,
}

/// Where the plane cuts an edge.
#[derive(Clone, Copy)]
struct Hit {
    /// [`CUTS`] times the lower of the edge's two coedges, so both its faces name it alike, and one to three more for
    /// the next places where the plane cuts a curved one.
    place: usize,
    at: Point3,
    /// The way the edge goes there, to the side above the plane.
    up: Vec3,
    /// How an arc bends there: to its centre, by one over its radius. `up` is then of length one.
    bend: Option<Vec3>,
    /// Whether this face's loop goes up through the plane here. With the face on its left, that is where a line along
    /// the cut leaves it.
    leaves: bool,
    /// How far from the true cut it may be: the looser tolerance of the edge's ends.
    tol: f64,
}

/// One piece of the section: from the cut it starts at to the place it ends at.
#[derive(Clone, Copy)]
struct Piece {
    from: Point3,
    tol: f64,
    to: usize,
    face: usize,
    /// Its place in the list of arcs.
    arc: Option<usize>,
}

/// How a plane goes round a cylinder.
enum Around<'a> {
    Level(&'a Cylinder),
    /// In this ellipse.
    Slanting(OvalArc),
}

/// The plane, and how high each vertex lies over it.
struct Cut<'a> {
    body: &'a Body,
    plane: &'a Plane,
    height: Vec<f64>,
}

impl Body {
    pub fn section(&self, cut: &Plane) -> Result<Section, Unclear> {
        let height = self.vertices.iter().map(|v| cut.signed_distance(v.at)).collect();
        let c = Cut { body: self, plane: cut, height };
        // Each cut edge starts the piece in one of its faces and ends the piece in the other.
        let mut fresh = CUTS * self.coedges.len();
        let mut pieces: Vec<Option<Piece>> = vec![None; fresh];
        let mut arcs = vec![];
        for (face, f) in self.faces.iter().enumerate() {
            let mut hits = vec![];
            for i in f.loops.iter().cloned().flatten() {
                let found = c.hits(i).ok_or(Unclear::Corners { face })?;
                hits.extend(found.into_iter().flatten().map(|h| (i, h)));
            }
            // Even without a cut edge: the plane may cut a round piece out of the middle.
            let found = match &f.surface {
                Surface::Turned(t) => Some(c.turned(t, face, std::mem::take(&mut hits), &mut fresh)?),
                Surface::Rising(r) => Some(c.risen(r, face, std::mem::take(&mut hits), &mut fresh)?),
                _ => None,
            };
            if let Some(found) = found {
                pieces.resize(fresh, None);
                for ([from, to], arc) in found {
                    arcs.extend(arc);
                    let arc = arc.map(|_| arcs.len() - 1);
                    pieces[from.place] = Some(Piece { from: from.at, tol: from.tol, to: to.place, face, arc });
                }
                continue;
            }
            if hits.is_empty() {
                continue;
            }
            let (lines, round) = match &f.surface {
                Surface::Plane(p) => (vec![c.on_plane(p, hits)], None),
                // On a wide one a plane that is level but for rounding may still go through a rim.
                Surface::Cylinder(r)
                    if parallel(r.axis.z(), cut.normal())
                        && hits.iter().all(|(i, h)| {
                            h.bend.is_none()
                                || matches!(c.body.course(*i), Course::Oval(_) | Course::Helix(_) | Course::Fitted(_))
                        }) =>
                {
                    (vec![c.level(r, face, hits)], Some(Around::Level(r)))
                }
                Surface::Cylinder(r) if r.axis.z().dot(cut.normal()).abs() <= SLANT => {
                    (c.upright(r, face, hits)?.to_vec(), None)
                }
                Surface::Cylinder(r) => {
                    let (hits, whole) = c.slanting(r, face, hits)?;
                    (vec![hits], Some(Around::Slanting(whole)))
                }
                Surface::Turned(_) | Surface::Rising(_) => unreachable!("cut above"),
            };
            // In and out take turns: a checked body keeps its edges far enough apart for rounding never to swap two.
            for pair in lines.iter().flat_map(|l| l.chunks_exact(2)) {
                debug_assert!(!pair[0].leaves && pair[1].leaves, "face {face}");
                let arc = round.as_ref().and_then(|r| {
                    arcs.push(match r {
                        Around::Level(r) => {
                            let on = r.axis.to_local(pair[0].at).z;
                            let axis = if r.hollow { -cut.normal() } else { cut.normal() };
                            CutArc::Round(Arc3::between(r.axis.origin + r.axis.z() * on, axis, pair[0].at, pair[1].at)?)
                        }
                        Around::Slanting(whole) => slant::between(whole, &pair[0], &pair[1]),
                    });
                    Some(arcs.len() - 1)
                });
                let Hit { at: from, tol, place, .. } = pair[0];
                pieces[place] = Some(Piece { from, tol, to: pair[1].place, face, arc });
            }
        }
        let mut section = Section { loops: vec![], area: 0.0 };
        for start in 0..pieces.len() {
            let Some((l, area)) = chain(&mut pieces, &arcs, start, cut)? else { continue };
            section.area += area;
            section.loops.push(l);
        }
        Ok(section)
    }
}

impl Cut<'_> {
    fn above(&self, v: usize) -> bool {
        self.height[v] > self.body.vertices[v].tol.mm()
    }

    /// Where the plane cuts an edge: once when its ends lie on two sides, and an arc twice or not at all when they lie
    /// on one. Worked out from the edge as it is stored, so both its faces get the same bits. `None` when the
    /// tolerances of its ends tell another story than their places.
    fn hits(&self, coedge: usize) -> Option<[Option<Hit>; CUTS]> {
        let c = &self.body.coedges[coedge];
        let ends = [c.from, self.body.coedges[c.next].from];
        let place = CUTS * coedge.min(c.twin);
        let tol = ends.iter().fold(0.0, |t, v| self.body.vertices[*v].tol.mm().max(t));
        if let Some(a) = c.arc {
            let along = self.body.along(coedge);
            let (n, ends) = (self.plane.normal().vec(), self.body.arcs[a].ends);
            match &self.body.arcs[a].curve {
                Course::Helix(h) => {
                    let way = Bent { stops: h.still(n), at: |t| h.at(t), bends: |t| h.bends(t) };
                    return Some(self.on_way(&way, ends, place, tol, along));
                }
                Course::Fitted(f) => {
                    let form = Form { origin: self.plane.origin(), squares: vec![], line: n, level: 0.0 };
                    let way = Bent { stops: f.stops(&form), at: |t| f.at(t), bends: |t| f.bends(t) };
                    return Some(self.on_way(&way, ends, place, tol, along));
                }
                _ => {}
            }
            let [one, two] = self.on_arc(a, place, tol, along)?;
            return Some([one, two, None, None]);
        }
        let [from, to] = ends.map(|v| self.above(v));
        if from == to {
            return Some([None; CUTS]);
        }
        let [low, high] = if to { ends } else { [ends[1], ends[0]] };
        let (l, h) = (&self.body.vertices[low], &self.body.vertices[high]);
        let rise = self.height[high] - self.height[low];
        // Ends of unlike tolerance may count as below and above while they lie the other way round.
        (rise > 0.0).then(|| {
            let at = self.at_corner(low, l.at.lerp(h.at, (-self.height[low] / rise).max(0.0)));
            [Some(Hit { place, at, up: h.at - l.at, bend: None, leaves: to, tol }), None, None, None]
        })
    }

    /// The cut of an edge that goes up from a corner: the corner itself when it is no further from it than its
    /// tolerance. All edges of a corner go by this one rule, so they are cut in the order they leave it.
    fn at_corner(&self, v: usize, cut: Point3) -> Point3 {
        let v = &self.body.vertices[v];
        if cut.distance(v.at) <= v.tol.mm() { v.at } else { cut }
    }

    /// Along an arc or an ellipse the height is that of its centre and a cosine: `h + reach · cos(angle − top)`.
    fn on_arc(&self, a: usize, place: usize, tol: f64, along: bool) -> Option<[Option<Hit>; 2]> {
        let (arc, ends) = (self.body.arcs[a].curve.oval()?, self.body.arcs[a].ends);
        let n = self.plane.normal().vec();
        let (x, y) = (n.dot(arc.long), n.dot(arc.short));
        let (reach, top) = (Vec2::new(x, y).length(), atan2(y, x));
        let h = self.plane.signed_distance(arc.center);
        let sides = ends.map(|v| self.above(v));
        let level = reach <= tol;
        // Whether it goes up at its first and at its second cut.
        let ways = match sides {
            [false, true] | [true, false] if level => return None,
            [from, to] if from != to => [Some(to), None],
            [false, _] if !level && arc.spans(top) && h + reach > tol => [Some(true), Some(false)],
            [true, _] if !level && arc.spans(top + PI) && h - reach <= tol => [Some(false), Some(true)],
            _ => [None, None],
        };
        // How far from its top it goes through the plane; at its lowest point when that lies a tolerance above.
        let c = (-h / reach).clamp(-1.0, 1.0);
        let half = acos(c);
        // Two cuts nearer than the resolution are one point, to the last bit: rounding must not swap them. An arc with
        // both ends below goes the long way between them, so its cuts are never near.
        let touches = sides != [false; 2] && (PI - half) * arc.long.length() < RESOLUTION;
        let hit = |k: usize, up: bool| {
            // The end below. One that lies a little above the plane still counts as below, and is then the nearest cut.
            let end = usize::from(!up);
            let (v, turn) = (ends[end], if up { -1.0 } else { 1.0 });
            let angle = if touches {
                arc.within(top + PI)
            } else if sides == [false; 2] {
                // From its top back to the one end and on to the other.
                arc.from + (normalize_angle(top - arc.from) + turn * half).clamp(0.0, arc.sweep)
            } else {
                arc.within(top + turn * half)
            };
            let at = self.at_corner(v, arc.at(angle));
            let (on, back) = (arc.short * cos(angle) - arc.long * sin(angle), arc.center - arc.at(angle));
            let way = on * (1.0 / on.length());
            // What of the way back to the centre is square to it: all, on a circle.
            let bend = (back - way * back.dot(way)) * (1.0 / on.length_squared());
            Hit { place: place + k, at, up: way * -turn, bend: Some(bend), leaves: up == along, tol }
        };
        Some([0, 1].map(|k| ways[k].map(|up| hit(k, up))))
    }

    /// A helix or a fitted curve goes up or down from one place where it stands still to the next: it is cut on every stretch between
    /// two that lie on two sides. As with an arc, a lowest place that lies a tolerance above the plane still counts as
    /// below, and is then the cut.
    fn on_way<A: Fn(f64) -> Point3, B: Fn(f64) -> [Vec3; 2]>(
        &self,
        h: &Bent<A, B>,
        ends: [usize; 2],
        place: usize,
        tol: f64,
        along: bool,
    ) -> [Option<Hit>; CUTS] {
        let high = |t: f64| self.plane.signed_distance((h.at)(t));
        let stops = &h.stops;
        let last = stops.len() - 1;
        let above = |i: usize| match i {
            0 => self.above(ends[0]),
            i if i == last => self.above(ends[1]),
            i => high(stops[i]) > tol,
        };
        let mut cuts = (1..=last).filter(|i| above(i - 1) != above(*i)).map(|i| {
            let up = above(i);
            let low = if up { i - 1 } else { i };
            let t = bracketed_root(high, stops[i - 1], stops[i], 1e-15).unwrap_or(stops[low]);
            // Two cuts nearer than the resolution are one point, to the last bit.
            let t = if low != 0 && low != last && (h.at)(t).distance((h.at)(stops[low])) < 0.5 * RESOLUTION {
                stops[low]
            } else {
                t
            };
            let at = match low {
                0 => self.at_corner(ends[0], (h.at)(t)),
                i if i == last => self.at_corner(ends[1], (h.at)(t)),
                _ => (h.at)(t),
            };
            let [on, back] = (h.bends)(t);
            Hit { place, at, up: if up { on } else { -on }, bend: Some(back), leaves: up == along, tol }
        });
        let mut all = [None; CUTS];
        for (k, slot) in all.iter_mut().enumerate() {
            *slot = cuts.next().map(|hit| Hit { place: place + k, ..hit });
        }
        all
    }

    /// The cuts of a flat face along the line where it meets the plane.
    fn on_plane(&self, p: &Plane, hits: Vec<(usize, Hit)>) -> Vec<Hit> {
        let n = self.plane.normal().vec();
        let along = n.cross(p.normal().vec());
        let o = hits[0].1.at;
        // Cuts at one corner part as the plane rises.
        let key = |h: &Hit| [(h.at - o).dot(along), h.gone(n, along)];
        sorted(hits.into_iter().map(|(_, h)| (key(&h), h)).collect())
    }

    /// The cuts of a cylinder's face by a level plane, on its upright edges and its ellipses: in order round it.
    fn level(&self, c: &Cylinder, face: usize, hits: Vec<(usize, Hit)>) -> Vec<Hit> {
        let f = &self.body.faces[face];
        let flat = self.body.flat(f);
        let chart = Chart::new(&f.surface, &flat[0]);
        let way = c.axis.z().dot(self.plane.normal()).signum();
        let key = |(i, h): (usize, Hit)| {
            let l = f.loops.iter().position(|l| l.contains(&i)).expect("a coedge of this face");
            let at = i - f.loops[l].start;
            let x = match flat[l].wave(at) {
                None => flat[l].points[at].x,
                Some(_) => chart.flat(h.at).x,
            };
            let around = c.axis.z().vec().cross(h.at - c.axis.origin) * (c.way() * way / c.radius);
            ([x * way, h.gone(self.plane.normal().vec(), around)], h)
        };
        sorted(hits.into_iter().map(key).collect())
    }

    /// The cuts by a plane along the axis, on its arcs: on one upright line where the plane goes into the cylinder and
    /// on another where it comes out, each in order of height.
    fn upright(&self, c: &Cylinder, face: usize, hits: Vec<(usize, Hit)>) -> Result<[Vec<Hit>; 2], Unclear> {
        let z = c.axis.z();
        let mut lines = [vec![], vec![]];
        for (_, h) in hits {
            // An upright edge that counts as cut lies along the plane.
            if h.bend.is_none() {
                return Err(Unclear::Corners { face });
            }
            let q = c.axis.to_local(h.at);
            let round = z.vec().cross(c.axis.x() * q.x + c.axis.y() * q.y);
            let rises = h.up.dot(round) > 0.0;
            let way = if rises != c.hollow { -1.0 } else { 1.0 };
            lines[usize::from(rises)].push(([q.z * way, 0.0], h));
        }
        Ok(lines.map(sorted))
    }
}

fn sorted(mut hits: Vec<([f64; 2], Hit)>) -> Vec<Hit> {
    sort_by(&mut hits, |(a, _), (b, _)| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    hits.into_iter().map(|h| h.1).collect()
}

/// Takes the loop that starts at a cut, with its area. `None` when there is none, or the solid only touches the plane
/// there: the loop is no wider than its tolerance.
fn chain(
    pieces: &mut [Option<Piece>],
    arcs: &[CutArc],
    start: usize,
    cut: &Plane,
) -> Result<Option<(CutLoop, f64)>, Unclear> {
    let (mut l, mut at, mut tol) = (CutLoop::default(), start, 0.0f64);
    while let Some(p) = pieces[at].take() {
        // A step of no length, between two edges cut at the corner they share, is no piece.
        if l.points.last() == Some(&p.from) {
            l.faces.pop();
            l.arcs.pop();
        } else {
            l.points.push(p.from);
        }
        l.faces.push(p.face);
        l.arcs.push(p.arc.map(|a| arcs[a]));
        tol = tol.max(p.tol);
        at = p.to;
    }
    if l.points.len() > 1 && l.points.first() == l.points.last() {
        l.points.pop();
        l.faces.pop();
        l.arcs.pop();
    }
    let flat: Vec<_> = l.points.iter().map(|p| cut.to_uv(*p)).collect();
    let own = |v: Vec3| cut.to_uv(cut.origin() + v) - cut.to_uv(cut.origin());
    let span = |a: &Option<CutArc>| match a {
        None => Span::Line,
        Some(CutArc::Oval(a)) => Span::Free { way: a.way(cut.to_uv(a.center), own) },
        Some(CutArc::Bent(by)) => {
            let [a, b] = by.map(|p| cut.to_uv(p));
            Span::Free { way: Way::Cubic { a, b } }
        }
        Some(CutArc::Round(a)) => {
            let f = &a.circle.frame;
            Span::Arc { center: cut.to_uv(f.origin), ccw: f.z().dot(cut.normal()) > 0.0 }
        }
    };
    let spans: Vec<Span> = l.arcs.iter().map(span).collect();
    // One point alone is where the plane only touches it.
    let (Some(face), true) = (l.faces.first().copied(), l.points.len() > 1) else { return Ok(None) };
    let within = Tol::new(MAX_TOL).expect("the loosest there is");
    let area = loop_area(&flat, &spans, within).map_err(|_| Unclear::Corners { face })?;
    let length: f64 = (0..l.points.len()).map(|i| l.points[i].distance(l.points[(i + 1) % l.points.len()])).sum();
    Ok((area.abs() > tol * length).then_some((l, area)))
}
