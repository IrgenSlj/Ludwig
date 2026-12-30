//! A roof over an outline, each side with a slope of its own (6.2; the method and its trial: weighted straight skeletons).
//!
//! The outline shrinks as it rises: each side goes inward by its own run for each mm of height, and one that runs nowhere is a gable,
//! an upright end. Where sides meet, split or are used up lie the hips, the valleys and the ridges. **One rule for every event:** at its
//! height all sides are cut where they touch, what runs both ways is a ridge and goes, and the rings are traced anew by the sharpest
//! turn. So two events at once, the rule in a building, need no case of their own.

use ludwig_math::area::polygon_area;
use ludwig_math::sorted::sort_by;
use ludwig_math::vec::{Dir2, Point2, Vec2};
use std::fmt;

/// The most sides of an outline: the work grows with their cube.
pub const MOST_SIDES: usize = 256;
/// Points closer than this are one, mm.
const NEAR: f64 = 4e-6;

/// The faces of a roof, whose corners they share.
#[derive(Clone, Debug, PartialEq)]
pub struct Roof {
    /// Each corner in the plan, and how high it lies over it.
    pub corners: Vec<(Point2, f64)>,
    pub faces: Vec<Face>,
}

/// What rises from one side of the outline.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    /// The ring and the side it rises from, as they were given.
    pub side: (usize, usize),
    /// Its outline, counter-clockwise as seen from outside, then its holes the other way, as numbers of the corners.
    pub loops: Vec<Vec<usize>>,
}

/// Why there is no roof over an outline. Rings and sides are counted from 0, and told from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unroofed {
    /// Not one run for each side, or one below zero or no number.
    Runs,
    /// More sides than [`MOST_SIDES`].
    Many,
    /// This side has no length.
    Short { ring: usize, side: usize },
    /// This side lies in one line with the next, and slopes otherwise.
    Bent { ring: usize, side: usize },
    /// The upright ends let the others never meet.
    Open,
    /// The outline crosses itself, or its parts lie too close to tell them apart.
    Unclear,
}

impl fmt::Display for Unroofed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let side = |ring: usize, side: usize| match ring {
            0 => format!("side {} of the outline", side + 1),
            _ => format!("side {} of hole {ring}", side + 1),
        };
        match *self {
            Unroofed::Runs => write!(f, "every side of a roof needs a slope"),
            Unroofed::Many => write!(f, "a roof has at most {MOST_SIDES} sides"),
            Unroofed::Short { ring, side: at } => write!(f, "{} has no length", side(ring, at)),
            Unroofed::Bent { ring, side: at } => {
                write!(f, "{} and the next lie in one line, so they need one slope", side(ring, at))
            }
            Unroofed::Open => write!(f, "with these upright ends the other sides never meet"),
            Unroofed::Unclear => write!(f, "the outline crosses itself, or comes too close to itself for a roof"),
        }
    }
}

impl std::error::Error for Unroofed {}

/// A side of the outline: the line it lies on, inward to its left.
struct Side {
    from: Point2,
    along: Dir2,
    /// Inward so far for each mm of height.
    run: f64,
    side: (usize, usize),
}

impl Side {
    fn inward(&self) -> Vec2 {
        self.along.perp().vec() * self.run
    }

    fn straight_on(&self, next: &Side) -> bool {
        self.along.cross(next.along).abs() < 1e-9 && self.along.dot(next.along) > 0.0
    }

    /// How the corner between this side and the next goes for each mm of height; none where they run against each other.
    fn corner(&self, next: &Side) -> Option<Vec2> {
        if self.straight_on(next) {
            return Some(self.inward());
        }
        let turn = self.along.cross(next.along);
        (turn.abs() >= 1e-9).then(|| (next.along.vec() * self.run - self.along.vec() * next.run) * (1.0 / turn))
    }
}

/// A corner of the outline on its way up, and the side that begins there.
#[derive(Clone, Copy)]
struct Corner {
    at: usize,
    side: usize,
}

/// A piece of the outline at one height, from a corner to a corner.
#[derive(Clone, Copy, PartialEq)]
struct Piece {
    from: usize,
    to: usize,
    side: usize,
}

struct Rising {
    sides: Vec<Side>,
    corners: Vec<(Point2, f64)>,
    /// The edges round what rises from each side, counter-clockwise.
    round: Vec<Vec<(usize, usize)>>,
}

/// The roof over the inside of `rings`, the outline first, then its holes. `runs` says for each side, which goes from its corner to the next,
/// how far it goes inward for each mm of height: the cotangent of its slope, and nought for a gable. The rings may run either way.
pub fn roof(rings: &[Vec<Point2>], runs: &[Vec<f64>]) -> Result<Roof, Unroofed> {
    let alike = rings.len() == runs.len() && rings.iter().zip(runs).all(|(r, w)| r.len() == w.len() && r.len() > 2);
    if !alike || !runs.iter().flatten().all(|w| w.is_finite() && *w >= 0.0) {
        return Err(Unroofed::Runs);
    }
    if rings.iter().map(Vec::len).sum::<usize>() > MOST_SIDES {
        return Err(Unroofed::Many);
    }
    let mut up = Rising { sides: vec![], corners: vec![], round: vec![] };
    let mut front = rings.iter().zip(runs).enumerate().map(|(i, r)| up.start(i, r)).collect::<Result<Vec<_>, _>>()?;
    let (mut height, most) = (0.0, 20 * up.sides.len());
    for _ in 0..most {
        if front.is_empty() {
            return up.faces();
        }
        let ways = up.ways(&front)?;
        let by = up.next(&front, &ways).ok_or(Unroofed::Open)?;
        height += by;
        front = up.rise(&front, &ways, by, height)?;
    }
    Err(Unroofed::Unclear)
}

impl Rising {
    /// One ring as it lies in the plan, its inside to the left, from the corner furthest left on, so that where it starts and which way it was
    /// drawn changes no bit.
    fn start(&mut self, ring: usize, (points, runs): (&Vec<Point2>, &Vec<f64>)) -> Result<Vec<Corner>, Unroofed> {
        let n = points.len();
        let forward = (polygon_area(points) > 0.0) == (ring == 0);
        let least = |a: &usize, b: &usize| {
            let (a, b) = (points[*a], points[*b]);
            a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y))
        };
        let first = (0..n).min_by(least).unwrap_or(0);
        let (corner, side) = (self.corners.len(), self.sides.len());
        for k in 0..n {
            let (at, span) = if forward {
                ((first + k) % n, (first + k) % n)
            } else {
                ((first + n - k) % n, (first + 2 * n - k - 1) % n)
            };
            let to = points[if forward { (at + 1) % n } else { (at + n - 1) % n }];
            let along = Dir2::new(to - points[at]).filter(|_| to.distance(points[at]) > NEAR);
            let along = along.ok_or(Unroofed::Short { ring, side: span })?;
            self.corners.push((points[at], 0.0));
            self.sides.push(Side { from: points[at], along, run: runs[span], side: (ring, span) });
            self.round.push(vec![(corner + k, corner + (k + 1) % n)]);
        }
        let new = &self.sides[side..];
        for (k, a) in new.iter().enumerate() {
            let b = &new[(k + 1) % n];
            if a.straight_on(b) && a.run != b.run {
                return Err(Unroofed::Bent { ring, side: if forward { a.side.1 } else { b.side.1 } });
            }
        }
        Ok((0..n).map(|k| Corner { at: corner + k, side: side + k }).collect())
    }

    /// How each corner goes.
    fn ways(&self, front: &[Vec<Corner>]) -> Result<Vec<Vec<Vec2>>, Unroofed> {
        let way = |ring: &Vec<Corner>, k: usize| {
            let before = ring[(k + ring.len() - 1) % ring.len()].side;
            self.sides[before].corner(&self.sides[ring[k].side]).ok_or(Unroofed::Unclear)
        };
        front.iter().map(|ring| (0..ring.len()).map(|k| way(ring, k)).collect()).collect()
    }

    /// How far up the next side is used up, or the next corner comes to a side of the outline.
    fn next(&self, front: &[Vec<Corner>], ways: &[Vec<Vec2>]) -> Option<f64> {
        let mut pieces = vec![];
        for (ring, ways) in front.iter().zip(ways) {
            let n = ring.len();
            for k in 0..n {
                let end = |k: usize| (ring[k].at, self.corners[ring[k].at].0, ways[k]);
                pieces.push((ring[k].side, ring[(k + n - 1) % n].side, end(k), end((k + 1) % n)));
            }
        }
        let mut best = f64::INFINITY;
        for (side, _, (_, a, u), (_, b, v)) in &pieces {
            let along = self.sides[*side].along.vec();
            let shrinks = (*v - *u).dot(along);
            if shrinks < -1e-12 {
                best = best.min((-(*b - *a).dot(along) / shrinks).max(0.0));
            }
        }
        for (side, before, (at, p, way), _) in &pieces {
            for (of, _, (from, a, u), (to, b, v)) in &pieces {
                // Those that share a point have met: from there on they only part.
                if of == side || of == before || at == from || at == to {
                    continue;
                }
                let line = &self.sides[*of];
                let inward = line.along.perp().vec();
                let (off, comes) = ((*p - *a).dot(inward), way.dot(inward) - line.run);
                if off < -NEAR || comes > -1e-12 {
                    continue;
                }
                let by = (-off / comes).max(0.0);
                if by >= best {
                    continue;
                }
                let (p, a, b) = (*p + *way * by, *a + *u * by, *b + *v * by);
                let along = line.along.vec();
                if (p - a).dot(along) > -NEAR && (b - p).dot(along) > -NEAR {
                    best = by;
                }
            }
        }
        best.is_finite().then_some(best)
    }

    /// The corner here at this height: one that is there already, or a new one.
    fn corner(&mut self, at: Point2, height: f64) -> usize {
        let near = |c: &(Point2, f64)| (c.1 - height).abs() <= NEAR && c.0.distance(at) < NEAR;
        self.corners.iter().rposition(near).unwrap_or_else(|| {
            self.corners.push((at, height));
            self.corners.len() - 1
        })
    }

    /// The outline `by` further up, traced anew; what the sides went over is told to their faces.
    fn rise(
        &mut self,
        front: &[Vec<Corner>],
        ways: &[Vec<Vec2>],
        by: f64,
        height: f64,
    ) -> Result<Vec<Vec<Corner>>, Unroofed> {
        let mut pieces = vec![];
        for (ring, ways) in front.iter().zip(ways) {
            let n = ring.len();
            let tops: Vec<usize> =
                ring.iter().zip(ways).map(|(c, way)| self.corner(self.corners[c.at].0 + *way * by, height)).collect();
            for (k, c) in ring.iter().enumerate() {
                self.edge(c.side, tops[k], c.at);
                self.edge(ring[(k + n - 1) % n].side, c.at, tops[k]);
                pieces.push(Piece { from: tops[k], to: tops[(k + 1) % n], side: c.side });
            }
        }
        let mut live: Vec<Piece> = vec![];
        for piece in self.cut(&pieces) {
            // What runs both ways is a ridge.
            if let Some(k) = live.iter().position(|o| (o.from, o.to) == (piece.to, piece.from)) {
                let back = live.remove(k);
                self.edge(piece.side, piece.to, piece.from);
                self.edge(back.side, back.to, back.from);
            } else if live.iter().any(|o| (o.from, o.to) == (piece.from, piece.to)) {
                return Err(Unroofed::Unclear);
            } else {
                live.push(piece);
            }
        }
        let at = |k: usize| self.corners[k].0;
        let rings = trace(live, |p| (p.from, p.to), at).ok_or(Unroofed::Unclear)?;
        Ok(rings.into_iter().filter_map(|ring| self.joined(ring)).collect())
    }

    fn edge(&mut self, side: usize, from: usize, to: usize) {
        if from != to {
            self.round[side].push((from, to));
        }
    }

    /// The pieces cut at every corner that lies on them.
    fn cut(&self, pieces: &[Piece]) -> Vec<Piece> {
        let mut corners: Vec<usize> = pieces.iter().map(|p| p.from).collect();
        sort_by(&mut corners, usize::cmp);
        corners.dedup();
        let mut cut = vec![];
        for piece in pieces {
            let (a, b) = (self.corners[piece.from].0, self.corners[piece.to].0);
            let Some(along) = Dir2::new(b - a).filter(|_| piece.from != piece.to) else { continue };
            let mut on: Vec<(f64, usize)> = vec![];
            for &k in corners.iter().filter(|k| **k != piece.from && **k != piece.to) {
                let to = self.corners[k].0 - a;
                let t = to.dot(along.vec());
                if t > 0.0 && t < a.distance(b) && along.vec().cross(to).abs() < NEAR {
                    on.push((t, k));
                }
            }
            sort_by(&mut on, |a, b| a.0.total_cmp(&b.0));
            let mut from = piece.from;
            for to in on.into_iter().map(|(_, k)| k).chain([piece.to]) {
                cut.push(Piece { from, to, ..*piece });
                from = to;
            }
        }
        cut
    }

    /// A ring with the pieces of one side as one again. Of two sides that have come into one line the one that runs faster goes on, and
    /// the other ends there. None where nothing is left inside.
    fn joined(&mut self, mut ring: Vec<Piece>) -> Option<Vec<Corner>> {
        let mut k = 0;
        while ring.len() > 2 && k < ring.len() {
            let next = (k + 1) % ring.len();
            let (a, b) = (ring[k], ring[next]);
            let (p, q) = (&self.sides[a.side], &self.sides[b.side]);
            if a.side != b.side && (!p.straight_on(q) || p.run == q.run) {
                k += 1;
                continue;
            }
            let (goes_on, ends) = if p.run >= q.run { (a.side, b) } else { (b.side, a) };
            if a.side != b.side {
                self.edge(ends.side, ends.to, ends.from);
                self.edge(goes_on, ends.from, ends.to);
            }
            ring[k] = Piece { from: a.from, to: b.to, side: goes_on };
            ring.remove(next);
            k = 0;
        }
        (ring.len() > 2).then(|| ring.iter().map(|p| Corner { at: p.from, side: p.side }).collect())
    }

    /// The faces, from the edges round each.
    fn faces(self) -> Result<Roof, Unroofed> {
        let mut round: Vec<Vec<(usize, usize)>> = vec![];
        for edges in &self.round {
            let mut left: Vec<(usize, usize)> = vec![];
            for &(a, b) in edges {
                match left.iter().position(|e| *e == (b, a)) {
                    Some(k) => drop(left.remove(k)),
                    None => left.push((a, b)),
                }
            }
            round.push(left);
        }
        // Where only one edge goes on in another nothing happened.
        let mut meets: Vec<Vec<usize>> = vec![vec![]; self.corners.len()];
        for &(a, b) in round.iter().flatten() {
            for (at, to) in [(a, b), (b, a)] {
                if !meets[at].contains(&to) {
                    meets[at].push(to);
                }
            }
        }
        let mut faces = vec![];
        for (side, edges) in self.sides.iter().zip(round) {
            // Along the side and up: so an upright end is seen from outside as well.
            let at = |k: usize| {
                let (p, up) = self.corners[k];
                Point2::new((p - side.from).dot(side.along.vec()), up)
            };
            let rings = trace(edges, |e| *e, at).ok_or(Unroofed::Unclear)?;
            let mut loops: Vec<Vec<usize>> = vec![];
            for ring in rings {
                let ring: Vec<usize> = ring.into_iter().map(|e| e.0).filter(|k| meets[*k].len() > 2).collect();
                if ring.len() < 3 {
                    return Err(Unroofed::Unclear);
                }
                loops.push(ring);
            }
            let area = |ring: &Vec<usize>| polygon_area(&ring.iter().map(|k| at(*k)).collect::<Vec<_>>());
            let (outer, holes): (Vec<_>, Vec<_>) = loops.into_iter().partition(|ring| area(ring) > 0.0);
            match (outer.len(), holes.len()) {
                (0, _) | (2.., 1..) => return Err(Unroofed::Unclear),
                (1, _) => faces.push(Face { side: side.side, loops: outer.into_iter().chain(holes).collect() }),
                _ => faces.extend(outer.into_iter().map(|ring| Face { side: side.side, loops: vec![ring] })),
            }
        }
        Ok(Roof { corners: self.corners, faces }.tidy())
    }
}

impl Roof {
    /// Without the corners that no face has, and by the sides as they were given.
    fn tidy(mut self) -> Roof {
        sort_by(&mut self.faces, |a, b| a.side.cmp(&b.side));
        let mut now: Vec<Option<usize>> = vec![None; self.corners.len()];
        let mut corners = vec![];
        for k in self.faces.iter_mut().flat_map(|f| &mut f.loops).flatten() {
            *k = *now[*k].get_or_insert_with(|| {
                corners.push(self.corners[*k]);
                corners.len() - 1
            });
        }
        Roof { corners, faces: self.faces }
    }
}

/// Closed rings from edges that each go from a corner to a corner: where several go on, the one that turns most to the left, so that a ring
/// that touches itself comes as two. None when one does not close.
fn trace<T: Copy>(
    mut left: Vec<T>,
    ends: impl Fn(&T) -> (usize, usize),
    at: impl Fn(usize) -> Point2,
) -> Option<Vec<Vec<T>>> {
    let mut rings = vec![];
    while !left.is_empty() {
        let mut ring = vec![left.remove(0)];
        let start = ends(&ring[0]).0;
        loop {
            let (from, to) = ends(ring.last()?);
            if to == start {
                break;
            }
            let came = at(to) - at(from);
            let turn = |e: &T| {
                let goes = at(ends(e).1) - at(to);
                left_turn(came, goes)
            };
            let on = (0..left.len()).filter(|k| ends(&left[*k]).0 == to);
            let best = on.max_by(|a, b| turn(&left[*a]).total_cmp(&turn(&left[*b])))?;
            ring.push(left.remove(best));
        }
        rings.push(ring);
    }
    Some(rings)
}

/// How far to the left `goes` turns from `came`: from -2, all the way back by the right, to 2, all the way back by the left. It grows
/// with the angle, and needs no arc of it.
fn left_turn(came: Vec2, goes: Vec2) -> f64 {
    let (side, on) = (came.cross(goes), came.dot(goes));
    let share = side / (side.abs() + on.abs());
    if on >= 0.0 {
        share
    } else if side >= 0.0 {
        2.0 - share
    } else {
        -2.0 - share
    }
}
