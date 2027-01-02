//! A body as triangles and polylines, for display. An arc is drawn in equal parts, the same in every face and edge it
//! belongs to, so faces meet without gaps. In a flat face holes are joined to the outline by bridges, then corners that
//! hold no other corner are cut off one by one (Held 2001, "FIST: fast industrial-strength triangulation of polygons").
//! A round face is unrolled first, and there the corner that is narrowest round the axis goes first: no triangle is then
//! much wider than a part of an arc, so all lie as close to the face as its arcs do. A turned face is drawn in rows,
//! unless it has an outline of its own.

mod ball;
mod cone;
mod net;

use crate::body::{Body, Course, Face, Joint};
use crate::draft::{Cylinder, Rising, Surface};
use crate::fitted::Drawn;
use crate::oval::Wave;
use crate::surface::{Flat, corners};
use crate::turned::RADIAN;
use ludwig_math::curve::Plane;
use ludwig_math::num::{asin, sin};
use ludwig_math::predicates::{Orientation, orient2d};
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::RESOLUTION;
use ludwig_math::vec::{Dir3, Point2, Point3, Vec2};
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::ops::Range;

/// How finely arcs are drawn: how far a chord may lie from its arc, mm, and how wide a part it may stand for, radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fineness {
    pub bow: f64,
    pub turn: f64,
}

/// One face for display.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facets {
    /// The points along its loops, in order, and which way the face looks at each.
    pub points: Vec<Point3>,
    pub normals: Vec<Dir3>,
    /// Counter-clockwise from outside, each three of the points. Every point is a corner of a triangle, those within a
    /// straight side too.
    pub triangles: Vec<[usize; 3]>,
}

/// A body for display: its faces by their numbers, and its edges as [`Body::joints`] lists them.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    pub faces: Vec<Facets>,
    pub edges: Vec<Vec<Point3>>,
}

/// The most parts an arc is drawn in.
const PARTS: f64 = 4096.0;

/// The most rows that the twist of a rising face asks for. A steep one close to its axis would ask for thousands.
const TWISTS: f64 = 32.0;

/// About the most triangles for all faces that bend both ways: a ball of 10 m to 0.05 mm. There are four times as many for
/// twice the parts, so of a ball of 1 km there would be a hundred million.
const MOST: usize = 1_000_000;

/// How far from a face that bends both ways its triangles may lie where they are only looked at, in shares of its radius: two thirds of a px where that
/// is as long as 1,000 px. So a ball of any size has about 7,000 of them. To 0.05 mm one of 4 m had 219,000, and nine crowns of trees were 96 % of
/// what a phone painted of a house (V576).
const LOOKED_AT: f64 = 1.0 / 1500.0;

impl Fineness {
    fn parts(&self, edge: &Course) -> usize {
        match edge {
            Course::Straight(_) => 1,
            Course::Round(arc) => self.count(arc.circle.radius, arc.sweep),
            Course::Oval(arc) => self.count(arc.long.length(), arc.sweep),
            Course::Helix(h) => self.count(h.radius, h.sweep),
            Course::Fitted(f) => f.chords(self.bow, self.turn).into_iter().sum(),
        }
    }

    /// How far along a curved edge it has the points it is drawn by, from 0 to 1: its ends are not among them.
    fn places(&self, edge: &Course) -> Vec<f64> {
        let even = |n: usize| (1..n).map(move |k| k as f64 / n as f64);
        let Course::Fitted(f) = edge else { return even(self.parts(edge)).collect() };
        let mut all = vec![];
        for (i, n) in f.chords(self.bow, self.turn).into_iter().enumerate() {
            all.extend((usize::from(i == 0)..n).map(|k| (i as f64 + k as f64 / n as f64) / f.whole()));
        }
        all
    }

    /// The number of parts of an arc. Two of one radius and sweep get the same number, whatever their last digits.
    fn count(&self, radius: f64, sweep: f64) -> usize {
        (sweep / self.widest(radius) - 1e-6).ceil().clamp(1.0, PARTS) as usize
    }

    /// The widest part of an arc, radians.
    fn widest(&self, radius: f64) -> f64 {
        // A part `a` wide bows out by 2r sin²(a/4).
        let s = (0.5 * self.bow / radius).clamp(0.0, 1.0);
        (4.0 * asin(s.sqrt())).min(self.turn)
    }

    /// The number of rows between two helices on one face, each rising by `climb` a radian: `near` and `far` from the axis, and
    /// `aside` from one to the other across the way out.
    fn rows(&self, climb: f64, [near, far]: [f64; 2], aside: f64) -> usize {
        // Two parts `a` wide at `r` and at `r + d` go up by the same, but the line across them is not at the same angle
        // all along: it lies off by climb · a/2 · d / (2r + d).
        let part = self.widest(near);
        let steep = 0.5 * climb.abs() * part / self.bow;
        let out = 0.5 * (steep - 1.0) * (far - near) / near;
        // Its two ends turn by `a`, so a part `s` aside is twisted by a · s, and lies off by a quarter of that.
        let twist = 0.25 * part * aside / self.bow;
        (out.max(twist) - 1e-6).ceil().clamp(1.0, TWISTS) as usize
    }
}

/// A face that bends both ways: how wide it is, how far round it goes, its edges from row to row, and how high it is on a ball that these do not tell.
struct Bent {
    wide: f64,
    turn: f64,
    edges: Vec<usize>,
    high: Option<f64>,
}

impl Body {
    /// This fineness, or a coarser one that looks the same: for a picture, not to measure by.
    pub fn looked_at(&self, fine: Fineness) -> Fineness {
        let wide = self.bent_twice().iter().fold(0.0, |most: f64, f| most.max(f.wide));
        self.eased(Fineness { bow: fine.bow.max(wide * LOOKED_AT), ..fine })
    }

    fn bent_twice(&self) -> Vec<Bent> {
        let turned = |f: &Face| {
            let r = f.surface.patch()?;
            let flat = self.flat(f);
            let (from, to) = corners(&flat[0]);
            // A cone's outline of its own asks for no rows.
            let high = if self.trimmed(f, &flat) { Some((to.y - from.y) / r.of.ball()?.1) } else { None };
            let wide = |k: u8| r.wide(r.of.meridian.at(from.y + (to.y - from.y) * f64::from(k) / 4.0));
            let rows: Vec<usize> = f.loops[0].clone().filter(|c| self.step(*c, &r).y != 0.0).collect();
            Some(Bent {
                wide: (0..=4).map(wide).fold(0.0, f64::max),
                turn: (to.x - from.x) / RADIAN,
                edges: rows,
                high,
            })
        };
        self.faces.iter().filter_map(turned).collect()
    }

    /// This fineness, or the finest under it with which the body has no more than about [`MOST`] triangles.
    pub fn eased(&self, mut fine: Fineness) -> Fineness {
        let faces = self.bent_twice();
        let count = |fine: &Fineness| -> usize {
            let rows = |all: &[usize]| all.iter().map(|c| self.parts(*c, fine)).max().unwrap_or(1);
            let each = faces.iter().map(|Bent { wide, turn, edges, high }| {
                let rows = high.map_or_else(|| rows(edges), |angle| fine.count(*wide, angle));
                2 * rows * fine.count(*wide, *turn)
            });
            each.sum()
        };
        while fine.bow.is_finite() && count(&fine) > MOST {
            fine.bow *= 2.0;
        }
        fine
    }

    /// The body drawn as finely as asked, or finer where chords of two arcs close to each other would cross. `None` when
    /// they would however finely it is drawn.
    pub fn draw(&self, fine: Fineness) -> Option<Drawing> {
        let tries = (0..12).map(|k| Fineness { bow: fine.bow * 0.25f64.powi(k), ..fine });
        tries.into_iter().find_map(|fine| {
            let faces = self.faces.iter().map(|f| self.facets(f, &fine)).collect::<Option<_>>()?;
            Some(Drawing { faces, edges: self.joints().map(|j| self.polyline(&j, &fine)).collect() })
        })
    }

    fn facets(&self, f: &Face, fine: &Fineness) -> Option<Facets> {
        let loops: Vec<Vec<Point3>> =
            f.loops.iter().map(|l| l.clone().flat_map(|c| self.along_edge(c, fine)).collect()).collect();
        let points: Vec<Point3> = loops.iter().flatten().copied().collect();
        match &f.surface {
            Surface::Plane(p) => flat(p, &loops, points),
            Surface::Cylinder(c) => self.bent(f, c, fine, points),
            Surface::Turned(t) if self.trimmed(f, &self.flat(f)) => {
                let Some((_, radius)) = t.ball() else { return cone::trimmed(self, f, t, fine) };
                // A triangle of equal sides so long bows as far as a square cell of a patch.
                ball::trimmed(t, &loops, 2.4 * sin(0.5 * fine.widest(radius)))
            }
            Surface::Turned(t) => self.patch(f, &(*t).into(), fine),
            Surface::Rising(r) => self.patch(f, r, fine),
        }
    }

    /// A turned face in rows, one a circle round the axis, or a helix where it rises, each in as many parts as its own
    /// radius asks for. The first and the last row and the ends of all are its edges' own points.
    fn patch(&self, f: &Face, r: &Rising, fine: &Fineness) -> Option<Facets> {
        let t = &r.of;
        // From the bottom left round to the left: a side that lies on the axis is missing.
        let mut sides: [Option<Vec<Point3>>; 4] = [None, None, None, None];
        for c in f.loops[0].clone() {
            let way = self.step(c, r);
            let mut all = self.along_edge(c, fine);
            all.push(self.vertices[self.coedges[self.coedges[c].next].from].at);
            sides[if way.y == 0.0 {
                if way.x > 0.0 { 0 } else { 2 }
            } else if way.y > 0.0 {
                1
            } else {
                3
            }] = Some(all);
        }
        let [low, right, top, left] = sides;
        let right = right.unwrap_or_default();
        let left: Vec<Point3> = left.unwrap_or_default().into_iter().rev().collect();
        let top: Option<Vec<Point3>> = top.map(|t| t.into_iter().rev().collect());
        let flat = &self.flat(f)[0];
        let (from, to) = corners(flat);
        let (angles, turn) = ([from.x / RADIAN, to.x / RADIAN], (to.x - from.x) / RADIAN);
        let last = left.len() - 1;
        // From pole to pole in one step there would be no room between.
        if low.is_none() && top.is_none() && last < 2 {
            return None;
        }
        let row = |k: usize| -> Vec<Point3> {
            let s = from.y + (to.y - from.y) * k as f64 / last as f64;
            let n = fine.count(r.wide(t.meridian.at(s)), turn);
            let within = (1..n).map(|i| r.at(angles[0] + turn * i as f64 / n as f64, s));
            std::iter::once(left[k]).chain(within).chain([right[k]]).collect()
        };
        let mut drawn = Facets::default();
        let mut below: Option<Vec<Point3>> = low;
        for k in 1..=last {
            let above = if k == last { top.clone() } else { Some(row(k)) };
            let first = drawn.points.len();
            // On the axis all points of a row are one, which looks as many ways as the row beside it has parts.
            let pole = |p: Point3, beside: &[Point3]| vec![p; beside.len() - 1];
            let (a, b) = match (&below, &above) {
                (Some(a), Some(b)) => (a.clone(), b.clone()),
                (None, Some(b)) => (pole(left[0], b), b.clone()),
                (Some(a), None) => (a.clone(), pole(left[last], a)),
                (None, None) => return None,
            };
            let (m, n) = (a.len(), b.len());
            match (&below, &above) {
                (Some(_), Some(_)) => zip(m - 1, n - 1, first, &mut drawn.triangles),
                (None, _) => drawn.triangles.extend((0..m).map(|i| [first + i, first + m + i + 1, first + m + i])),
                (_, None) => drawn.triangles.extend((0..n).map(|i| [first + i, first + i + 1, first + m + i])),
            }
            for (row, other, own) in [(&a, &b, &below), (&b, &a, &above)] {
                for (i, p) in row.iter().enumerate() {
                    // A point on the axis looks as the middle of its triangle does.
                    let at = if own.is_none() { other[i].lerp(other[i + 1], 0.5) } else { *p };
                    let looks = Dir3::new(if own.is_none() { t.tip(*p, at) } else { r.front(at) });
                    drawn.normals.push(looks.unwrap_or(t.axis.z()));
                }
            }
            drawn.points.extend(a.into_iter().chain(b));
            below = above;
        }
        // Where two rows are nearer than a chord bows, and one has a part more, the chord may pass under the other row.
        let turned_over = |t: &[usize; 3]| {
            let [a, b, c] = t.map(|i| drawn.points[i]);
            let front = (b - a).cross(c - a);
            t.iter().any(|i| front.dot(drawn.normals[*i].vec()) < 0.0)
        };
        (!drawn.triangles.iter().any(turned_over)).then_some(drawn)
    }

    /// How many parts a coedge is drawn in. A straight one has as many as the face on either side that rises asks for.
    fn parts(&self, coedge: usize, fine: &Fineness) -> usize {
        let c = &self.coedges[coedge];
        if c.arc.is_some() {
            return fine.parts(&self.course(coedge));
        }
        let rows = |face: usize| {
            let Surface::Rising(r) = &self.faces[face].surface else { return 1 };
            let [a, b] = [c.from, self.coedges[c.next].from].map(|v| r.of.axis.to_local(self.vertices[v].at));
            let [p, q] = [a, b].map(|p| Vec2::new(p.x, p.y).length());
            fine.rows(r.climb, [p.min(q), p.max(q)], 2.0 * (a.x * b.y - a.y * b.x).abs() / (p + q))
        };
        rows(c.face).max(rows(self.coedges[c.twin].face))
    }

    /// The points of a coedge, without the one where the next begins.
    fn along_edge(&self, coedge: usize, fine: &Fineness) -> Vec<Point3> {
        let c = &self.coedges[coedge];
        let from = self.vertices[c.from].at;
        let (mut all, n) = (vec![from], self.parts(coedge, fine));
        if let Some(a) = c.arc {
            let arc = &self.arcs[a].curve;
            let places = fine.places(arc).into_iter().map(|t| arc.at(t));
            if self.along(coedge) { all.extend(places) } else { all.extend(places.rev()) }
        } else if n > 1 {
            // From the same end for both faces, so that they have the same points.
            let to = self.vertices[self.coedges[c.next].from].at;
            let at = |k: usize| k as f64 / n as f64;
            if coedge < c.twin {
                all.extend((1..n).map(|k| from.lerp(to, at(k))));
            } else {
                all.extend((1..n).rev().map(|k| to.lerp(from, at(k))));
            }
        }
        all
    }

    fn polyline(&self, j: &Joint, fine: &Fineness) -> Vec<Point3> {
        let mut all = vec![self.vertices[j.ends[0]].at];
        if let Some(a) = j.arc {
            let arc = &self.arcs[a].curve;
            let places = fine.places(arc).into_iter().map(|t| arc.at(t));
            if self.arcs[a].ends[0] == j.ends[0] { all.extend(places) } else { all.extend(places.rev()) }
        }
        all.push(self.vertices[j.ends[1]].at);
        all
    }

    /// The points of an edge of cubics on an unrolled face, from `a` on, without the last.
    fn unrolled(&self, coedge: usize, w: &Drawn, a: Point2, fine: &Fineness) -> Vec<Point2> {
        let edge = self.course(coedge);
        let mut places = fine.places(&edge);
        let along = self.along(coedge);
        if !along {
            places.reverse();
        }
        let from = w.on(if along { 0.0 } else { edge.whole().angles[1] }).x;
        let on = |t: f64| w.on(t * edge.whole().angles[1]);
        std::iter::once(a).chain(places.into_iter().map(|t| Point2::new(a.x + on(t).x - from, on(t).y))).collect()
    }

    /// A round face, unrolled: there its arcs are level, its straight edges upright and its ellipses waves.
    fn bent(&self, f: &Face, c: &Cylinder, fine: &Fineness, points: Vec<Point3>) -> Option<Facets> {
        let flat = self.flat(f);
        if flat.iter().any(|l| !l.closed) {
            return None;
        }
        let ring = |(l, coedges): (&Flat, &Range<usize>)| {
            let corner = |i: usize| l.points[i % l.points.len()];
            let side = |(i, coedge): (usize, usize)| {
                let (a, b, n) = (corner(i), corner(i + 1), self.parts(coedge, fine));
                if let Some(Wave::Drawn(w)) = l.wave(i) {
                    return self.unrolled(coedge, w, a, fine);
                }
                let at = |k: usize| {
                    let x = a.x + (b.x - a.x) * k as f64 / n as f64;
                    Point2::new(x, l.wave(i).filter(|_| k > 0).map_or(a.y, |w| w.at(x)))
                };
                (0..n).map(at).collect()
            };
            coedges.clone().enumerate().flat_map(side).collect()
        };
        let mut loops: Vec<Vec<Point2>> = flat.iter().zip(&f.loops).map(ring).collect();
        let across = steady(loops.iter().flatten().map(|p| p.x).collect());
        let up = steady(loops.iter().flatten().map(|p| p.y).collect());
        for p in loops.iter_mut().flatten() {
            *p = Point2::new(across(p.x), up(p.y) * LOW);
        }
        let out = |q: &Point3| {
            let l = c.axis.to_uv(*q);
            Dir3::new((c.axis.x() * l.x + c.axis.y() * l.y) * c.way())
        };
        let normals = points.iter().map(out).collect::<Option<_>>()?;
        Some(Facets { triangles: Rings::joined(&loops)?.narrow(|_| false)?, normals, points })
    }
}

/// Triangles between two rows of `m` and `n` parts, the lower first: on from the row that is behind.
fn zip(m: usize, n: usize, first: usize, all: &mut Vec<[usize; 3]>) {
    let (mut i, mut j) = (0, 0);
    while i < m || j < n {
        let (a, b) = (first + i, first + m + 1 + j);
        if j == n || i < m && (i + 1) * n <= (j + 1) * m {
            all.push([a, a + 1, b]);
            i += 1;
        } else {
            all.push([a, b + 1, b]);
            j += 1;
        }
    }
}

/// An unrolled face is drawn this low, so that what is near round the axis is near. A power of two rounds nothing.
const LOW: f64 = 1.0 / (1u64 << 30) as f64;

/// Gives numbers that are the same but for rounding as one number, so what is level or upright is exactly so.
fn steady(mut all: Vec<f64>) -> impl Fn(f64) -> f64 {
    sort_by(&mut all, f64::total_cmp);
    all.dedup_by(|b, a| *b - *a <= RESOLUTION);
    move |x| all[all.partition_point(|a| *a <= x).max(1) - 1]
}

fn flat(p: &Plane, loops: &[Vec<Point3>], points: Vec<Point3>) -> Option<Facets> {
    let loops: Vec<Vec<Point2>> = loops.iter().map(|l| l.iter().map(|q| p.to_uv(*q)).collect()).collect();
    Some(Facets { triangles: Rings::joined(&loops)?.split()?, normals: vec![p.normal(); points.len()], points })
}

/// The corners of the loops, joined in rings. A bridge doubles both its ends, so a corner may have several nodes.
struct Rings {
    at: Vec<Point2>,
    /// The number of a node's corner, counted over all loops.
    corner: Vec<usize>,
    next: Vec<usize>,
    prev: Vec<usize>,
}

/// Points sorted into the squares of a grid, so that one corner is held only against those near it.
struct Grid {
    low: Point2,
    /// Squares to a unit, along x and y.
    per: [f64; 2],
    side: usize,
    /// Where each square's points begin in `points`, row by row, and where the last ends.
    first: Vec<usize>,
    points: Vec<Point2>,
}

impl Grid {
    fn new(points: &[Point2]) -> Grid {
        let (mut low, mut high) =
            (Point2::new(f64::INFINITY, f64::INFINITY), Point2::new(-f64::INFINITY, -f64::INFINITY));
        for p in points {
            (low.x, low.y) = (low.x.min(p.x), low.y.min(p.y));
            (high.x, high.y) = (high.x.max(p.x), high.y.max(p.y));
        }
        // About four squares to a point: along a curve few of them share one.
        let side = 2 * points.len().isqrt() + 1;
        let per = [high.x - low.x, high.y - low.y].map(|wide| if wide > 0.0 { side as f64 / wide } else { 0.0 });
        let mut grid = Grid { low, per, side, first: vec![0; side * side + 1], points: points.to_vec() };
        let squares: Vec<usize> = points.iter().map(|p| grid.square(*p)).map(|[x, y]| y * side + x).collect();
        for s in &squares {
            grid.first[s + 1] += 1;
        }
        for s in 0..side * side {
            grid.first[s + 1] += grid.first[s];
        }
        let mut next = grid.first.clone();
        for (p, s) in points.iter().zip(squares) {
            grid.points[next[s]] = *p;
            next[s] += 1;
        }
        grid
    }

    /// The square of a point, the nearest for one outside. It never falls as x or y grows, so what lies between two points
    /// lies between their squares.
    fn square(&self, p: Point2) -> [usize; 2] {
        let at = |x: f64, low: f64, per: f64| (((x - low) * per) as usize).min(self.side - 1);
        [at(p.x, self.low.x, self.per[0]), at(p.y, self.low.y, self.per[1])]
    }

    /// Whether `is` holds for a point of the squares from `low` to `high`; those have every point between the two.
    fn any(&self, low: Point2, high: Point2, is: impl Fn(Point2) -> bool) -> bool {
        let ([x0, y0], [x1, y1]) = (self.square(low), self.square(high));
        (y0..=y1).any(|y| {
            let row = y * self.side;
            self.points[self.first[row + x0]..self.first[row + x1 + 1]].iter().any(|p| is(*p))
        })
    }
}

fn left(a: Point2, b: Point2, c: Point2) -> bool {
    orient2d(a, b, c) == Orientation::Positive
}

impl Rings {
    fn new(loops: &[Vec<Point2>]) -> Rings {
        let at: Vec<Point2> = loops.iter().flatten().copied().collect();
        let (mut next, mut prev) = (vec![], vec![]);
        for l in loops {
            let (o, n) = (next.len(), l.len());
            next.extend((0..n).map(|i| o + (i + 1) % n));
            prev.extend((0..n).map(|i| o + (i + n - 1) % n));
        }
        Rings { corner: (0..at.len()).collect(), at, next, prev }
    }

    fn join(&mut self, a: usize, b: usize) {
        (self.next[a], self.prev[b]) = (b, a);
    }

    fn copy(&mut self, n: usize) -> usize {
        self.at.push(self.at[n]);
        self.corner.push(self.corner[n]);
        self.next.push(n);
        self.prev.push(n);
        self.at.len() - 1
    }

    /// The ring that `start` belongs to.
    fn ring(&self, start: usize) -> impl Iterator<Item = usize> + '_ {
        let after = move |n: &usize| Some(self.next[*n]).filter(|n| *n != start);
        std::iter::successors(Some(start), after)
    }

    /// Whether the corner turns left: less than a straight angle on the inside.
    fn sharp(&self, n: usize) -> bool {
        left(self.at[self.prev[n]], self.at[n], self.at[self.next[n]])
    }

    /// Whether `p` lies on the inside of the corner. Of the nodes at one corner, this holds for one.
    fn faces(&self, n: usize, p: Point2) -> bool {
        let (before, after) = (left(self.at[self.prev[n]], self.at[n], p), left(self.at[n], self.at[self.next[n]], p));
        if self.sharp(n) { before && after } else { before || after }
    }

    /// Whether the straight line between two corners meets no side and no other corner.
    fn sees(&self, a: Point2, b: Point2) -> bool {
        let (x, y) = ((a.x.min(b.x), a.x.max(b.x)), (a.y.min(b.y), a.y.max(b.y)));
        let beside = |p: f64, q: f64, span: (f64, f64)| p.max(q) < span.0 || p.min(q) > span.1;
        let meets = |n: usize| {
            let (p, q) = (self.at[n], self.at[self.next[n]]);
            if beside(p.x, q.x, x) || beside(p.y, q.y, y) {
                return false;
            }
            let (sp, sq) = (orient2d(a, b, p), orient2d(a, b, q));
            let on = sp == Orientation::Zero && p != a && p != b && (p - a).dot(p - b) < 0.0;
            let across = |s: Orientation, t: Orientation| s != t && s != Orientation::Zero && t != Orientation::Zero;
            on || across(sp, sq) && across(orient2d(p, q, a), orient2d(p, q, b))
        };
        !(0..self.at.len()).any(meets)
    }

    /// Joins the hole whose rightmost corner is `m` to the ring of `outline`, at the nearest corner in sight. There is
    /// one, as long as every hole that reaches farther right has been joined.
    fn bridge(&mut self, outline: usize, m: usize) -> Option<()> {
        let p = self.at[m];
        // From near to far; the nearest is seldom hidden.
        let mut last = (-1.0, 0);
        let n = loop {
            let ways = self.ring(outline).map(|n| ((self.at[n] - p).length_squared(), n));
            let next = ways
                .filter(|w| *w > last && self.faces(w.1, p))
                .fold(None, |best: Option<(f64, usize)>, w| if best.is_none_or(|b| w < b) { Some(w) } else { best });
            let next = next?;
            if self.sees(p, self.at[next.1]) {
                break next.1;
            }
            last = next;
        };
        let (after, last) = (self.next[n], self.prev[m]);
        let (n2, m2) = (self.copy(n), self.copy(m));
        self.join(n, m);
        self.join(last, m2);
        self.join(m2, n2);
        self.join(n2, after);
        Some(())
    }

    /// Whether the triangle at a corner can be cut off: the corner is sharp, and no blunt one lies in the triangle or
    /// on its sides. A sharp one there would have a blunt one with it. `any` asks whether a blunt corner between two points,
    /// the lowest and the highest of the triangle, is held by it.
    fn ear(&self, n: usize, any: impl FnOnce(Point2, Point2, &dyn Fn(Point2) -> bool) -> bool) -> bool {
        let [a, b, c] = [self.prev[n], n, self.next[n]].map(|i| self.at[i]);
        let (x, y) = ((a.x.min(b.x).min(c.x), a.x.max(b.x).max(c.x)), (a.y.min(b.y).min(c.y), a.y.max(b.y).max(c.y)));
        let holds = |p: Point2| {
            let near = p.x >= x.0 && p.x <= x.1 && p.y >= y.0 && p.y <= y.1;
            near && p != a && p != b && p != c && !left(b, a, p) && !left(c, b, p) && !left(a, c, p)
        };
        left(a, b, c) && !any(Point2::new(x.0, y.0), Point2::new(x.1, y.1), &holds)
    }

    /// Loops that neither cross nor touch, the first the outline and the others its holes, bridged into one ring.
    fn joined(loops: &[Vec<Point2>]) -> Option<Rings> {
        let mut r = Rings::new(loops);
        let mut o = 0;
        let mut holes = vec![];
        for l in loops {
            let right = (o..o + l.len()).max_by(|a, b| r.at[*a].x.total_cmp(&r.at[*b].x));
            holes.extend(right.filter(|_| o > 0));
            o += l.len();
        }
        sort_by(&mut holes, |a, b| r.at[*b].x.total_cmp(&r.at[*a].x));
        for m in holes {
            r.bridge(0, m)?;
        }
        Some(r)
    }

    /// Cutting corners off only ever sharpens the others, so this list may go stale but never lacks one.
    fn blunt(&self) -> Vec<usize> {
        self.ring(0).filter(|n| !self.sharp(*n)).collect()
    }

    /// Cuts a corner off: its triangle, by the numbers of the corners over all loops, and the nodes beside it.
    fn cut(&mut self, n: usize) -> ([usize; 3], usize, usize) {
        let (a, c) = (self.prev[n], self.next[n]);
        self.join(a, c);
        ([a, n, c].map(|i| self.corner[i]), a, c)
    }

    /// Adds the last triangle, at `n`. When the loops cross, it may be what is left and look the wrong way.
    fn finish(mut self, n: usize, left_over: usize, mut all: Vec<[usize; 3]>) -> Option<Vec<[usize; 3]>> {
        let [a, b, c] = [self.prev[n], n, self.next[n]].map(|i| self.at[i]);
        (left_over == 3 && orient2d(a, b, c) != Orientation::Negative).then(|| {
            all.push(self.cut(n).0);
            all
        })
    }

    /// The triangles of the ring. `None` when its loops do cross, as chords of arcs close to each other may.
    fn split(mut self) -> Option<Vec<[usize; 3]>> {
        let blunt: Vec<Point2> = self.blunt().into_iter().map(|n| self.at[n]).collect();
        let grid = Grid::new(&blunt);
        let mut left_over = self.ring(0).count();
        let mut triangles = Vec::with_capacity(left_over);
        let (mut n, mut tried) = (0, 0);
        while left_over > 3 && tried < left_over {
            if self.ear(n, |low, high, holds| grid.any(low, high, holds)) {
                let (t, _, c) = self.cut(n);
                triangles.push(t);
                left_over -= 1;
                // Not the neighbour at once: that would fan out from one corner.
                (n, tried) = (self.next[c], 0);
            } else {
                (n, tried) = (self.next[n], tried + 1);
            }
        }
        self.finish(n, left_over, triangles)
    }

    /// The triangles of the ring, the corner least wide along x cut off first, and one between three `last` corners after all others.
    fn narrow(mut self, last: impl Fn([usize; 3]) -> bool) -> Option<Vec<[usize; 3]>> {
        let mut blunt = self.blunt();
        sort_by(&mut blunt, |a, b| self.at[*a].x.total_cmp(&self.at[*b].x));
        let mut left_over = self.ring(0).count();
        let mut triangles = Vec::with_capacity(left_over);
        // How wide a corner is with the neighbours it has now. A width is never below zero, so its bits are in order.
        let wide = |r: &Rings, n: usize| {
            let three = [r.prev[n], n, r.next[n]];
            let x = three.map(|i| r.at[i].x);
            let width = x.iter().copied().fold(x[0], f64::max) - x.iter().copied().fold(x[0], f64::min);
            Reverse((last(three.map(|i| r.corner[i])), width.to_bits(), n, r.prev[n], r.next[n]))
        };
        let sharp = |r: &Rings, n: usize| r.sharp(n).then(|| wide(r, n));
        let mut next: BinaryHeap<_> = self.ring(0).filter_map(|n| sharp(&self, n)).collect();
        let mut hidden = vec![];
        // A corner that is still there; the first may be cut off.
        let mut live = 0;
        while left_over > 3 {
            let corner = next.pop()?;
            let Reverse((_, _, n, a, c)) = corner;
            // It has other neighbours since, or is gone: a node that is cut off is no one's neighbour.
            if (self.prev[n], self.next[n]) != (a, c) || self.next[a] != n {
                continue;
            }
            let xs = [a, n, c].map(|i| self.at[i].x);
            let (from, to) = (xs[0].min(xs[1]).min(xs[2]), xs[0].max(xs[1]).max(xs[2]));
            let first = blunt.partition_point(|i| self.at[*i].x < from);
            let last = blunt.partition_point(|i| self.at[*i].x <= to);
            if !self.ear(n, |_, _, holds| blunt[first..last].iter().any(|i| holds(self.at[*i]))) {
                hidden.push(corner);
                continue;
            }
            triangles.push(self.cut(n).0);
            (left_over, live) = (left_over - 1, c);
            next.extend(hidden.drain(..).chain([a, c].into_iter().filter_map(|i| sharp(&self, i))));
        }
        self.finish(live, left_over, triangles)
    }
}
