//! Ground over an outline, between the heights one gives (4.16): flat triangles from height to height, and one face where several
//! lie in one plane.
//!
//! The heights alone are joined first, each to its neighbours (Delaunay). That says how high the corners of the outline lie:
//! between the heights on a triangle of them, and beyond the outermost as high as the nearest place on their edge, so ground
//! never climbs or falls further than one said. Then the outline is filled with triangles over its corners and the heights in
//! it. Which side of a line a corner lies on is exact, and which of two diagonals is the better one is worked out in the same few
//! sums everywhere, so the same heights give the same ground.

use ludwig_math::area::polygon_area;
use ludwig_math::predicates::{Orientation, orient2d};
use ludwig_math::sorted::sort_by;
use ludwig_math::vec::Point2;
use std::fmt;

/// The most heights of one ground: the work grows with their square.
pub const MOST_HEIGHTS: usize = 500;
/// Places closer than this are one, mm.
pub const NEAR: f64 = 1.0;
/// Triangles whose corners lie this near to one plane are one face, mm.
const FLAT: f64 = 1e-6;

/// The faces of a piece of ground, whose corners they share.
#[derive(Clone, Debug, PartialEq)]
pub struct Terrain {
    /// Each corner in the plan, and how high it lies. Those of the outline come first, in its order.
    pub corners: Vec<(Point2, f64)>,
    /// Each face, counter-clockwise as seen from above, as numbers of the corners.
    pub faces: Vec<Vec<usize>>,
    /// For each side of the outline the corners along it, as it runs, from its first one on; its last one begins the next side.
    pub sides: Vec<Vec<usize>>,
}

/// Why there is no ground over an outline. Heights are counted from 0, and told from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ungrounded {
    /// No height at all.
    Bare,
    /// More heights than [`MOST_HEIGHTS`].
    Many,
    /// Two heights at one place.
    Twice(usize, usize),
    /// The outline crosses itself or has no width.
    Unclear,
}

impl fmt::Display for Ungrounded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Ungrounded::Bare => write!(f, "ground needs one height at least"),
            Ungrounded::Many => write!(f, "one ground takes {MOST_HEIGHTS} heights at most"),
            Ungrounded::Twice(a, b) => write!(f, "heights {} and {} differ at one place", a + 1, b + 1),
            Ungrounded::Unclear => write!(f, "the outline crosses itself or has no width"),
        }
    }
}

impl std::error::Error for Ungrounded {}

/// Triangles that share their edges.
#[derive(Default)]
struct Net {
    at: Vec<Point2>,
    /// Counter-clockwise.
    all: Vec<[usize; 3]>,
    /// For each corner the edges that run from it: where each ends, and the triangle to its left.
    left: Vec<Vec<(usize, usize)>>,
}

/// Whether `d` surely lies inside the circle through `a`, `b` and `c`, which run counter-clockwise. What lies on it, or nearer to it
/// than these sums can tell, does not: either diagonal is as good there. An exact answer costs each module of the page 17 KB.
fn inside(a: Point2, b: Point2, c: Point2, d: Point2) -> bool {
    /// More than the sums can be off, as a share of what they add up (Shewchuk 1997: 10 roundings and a little).
    const OFF: f64 = 11.0 * f64::EPSILON;
    let [a, b, c] = [a, b, c].map(|p| p - d);
    let mut whole = (0.0, 0.0);
    for (p, q, r) in [(a, b, c), (b, c, a), (c, a, b)] {
        let (one, other) = (q.x * r.y, r.x * q.y);
        whole.0 += p.length_squared() * (one - other);
        whole.1 += p.length_squared() * (one.abs() + other.abs());
    }
    whole.0 > OFF * whole.1
}

impl Net {
    fn turn(&self, a: usize, b: usize, c: usize) -> Orientation {
        orient2d(self.at[a], self.at[b], self.at[c])
    }

    fn set(&mut self, t: usize, [a, b, c]: [usize; 3]) {
        if t == self.all.len() {
            self.all.push([a, b, c]);
        } else {
            self.all[t] = [a, b, c];
        }
        self.left.resize(self.at.len(), Vec::new());
        for (a, b) in [(a, b), (b, c), (c, a)] {
            self.cut(a, b);
            self.left[a].push((b, t));
        }
    }

    /// Takes an edge away.
    fn cut(&mut self, a: usize, b: usize) {
        self.left[a].retain(|edge| edge.0 != b);
    }

    fn edges(&self) -> impl Iterator<Item = (usize, usize)> {
        self.left.iter().enumerate().flat_map(|(a, to)| to.iter().map(move |edge| (a, edge.0)))
    }

    /// The corner across from an edge of the triangle to its left.
    fn across(&self, a: usize, b: usize) -> Option<(usize, usize)> {
        let t = self.left.get(a)?.iter().find(|edge| edge.0 == b)?.1;
        let c = self.all[t].into_iter().find(|k| *k != a && *k != b)?;
        Some((t, c))
    }

    /// Fills a ring of corners, counter-clockwise and none of them in line with its neighbours.
    fn fill(&mut self, mut ring: Vec<usize>) -> Option<()> {
        while ring.len() > 2 {
            let n = ring.len();
            let clear = |i: &usize| {
                let [a, b, c] = [ring[(i + n - 1) % n], ring[*i], ring[(i + 1) % n]];
                let outside = |p: usize| {
                    [(a, b), (b, c), (c, a)].into_iter().any(|(p0, p1)| self.turn(p0, p1, p) == Orientation::Negative)
                };
                self.turn(a, b, c) == Orientation::Positive && ring.iter().all(|p| [a, b, c].contains(p) || outside(*p))
            };
            let i = (0..n).find(clear)?;
            self.set(self.all.len(), [ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]]);
            ring.remove(i);
        }
        Some(())
    }

    /// Puts the corner `p` on the edge from `a` to `b`.
    fn split(&mut self, a: usize, b: usize, p: usize) {
        for (a, b) in [(a, b), (b, a)] {
            if let Some((t, c)) = self.across(a, b) {
                self.cut(a, b);
                self.set(t, [a, p, c]);
                self.set(self.all.len(), [p, b, c]);
            }
        }
    }

    /// The triangle that holds a place, its edges too.
    fn holding(&self, p: Point2) -> Option<usize> {
        let in_it = |t: &[usize; 3]| {
            let [a, b, c] = t.map(|k| self.at[k]);
            [(a, b), (b, c), (c, a)].into_iter().all(|(a, b)| orient2d(a, b, p) != Orientation::Negative)
        };
        self.all.iter().position(in_it)
    }

    /// Puts a corner in; nothing where no triangle holds it.
    fn insert(&mut self, p: usize) {
        let Some(t) = self.holding(self.at[p]) else { return };
        let [a, b, c] = self.all[t];
        for (a, b) in [(a, b), (b, c), (c, a)] {
            if self.turn(a, b, p) == Orientation::Zero {
                return self.split(a, b, p);
            }
        }
        self.set(t, [a, b, p]);
        self.set(self.all.len(), [b, c, p]);
        self.set(self.all.len(), [c, a, p]);
    }

    /// Turns edges until no triangle's circle surely holds the corner across.
    fn settle(&mut self) {
        let mut open: Vec<(usize, usize)> = self.edges().collect();
        while let Some((a, b)) = open.pop() {
            let (Some((t, c)), Some((s, d))) = (self.across(a, b), self.across(b, a)) else { continue };
            let [pa, pb, pc, pd] = [a, b, c, d].map(|k| self.at[k]);
            if inside(pa, pb, pc, pd) {
                self.cut(a, b);
                self.cut(b, a);
                self.set(t, [a, d, c]);
                self.set(s, [d, b, c]);
                open.extend([(a, d), (d, b), (b, c), (c, a)]);
            }
        }
    }

    /// The edges that have a triangle on one side alone.
    fn rim(&self) -> impl Iterator<Item = (usize, usize)> {
        self.edges().filter(|(a, b)| self.across(*b, *a).is_none())
    }
}

/// The heights joined to each other.
struct Land<'a> {
    net: Net,
    /// The edges that hold what lies beyond them.
    edge: Vec<(usize, usize)>,
    heights: &'a [(Point2, f64)],
}

impl<'a> Land<'a> {
    fn new(heights: &'a [(Point2, f64)]) -> Self {
        let mut net = Net { at: heights.iter().map(|h| h.0).collect(), ..Net::default() };
        let mut row: Vec<usize> = (0..heights.len()).collect();
        sort_by(&mut row, |a, b| {
            let [a, b] = [a, b].map(|k| net.at[*k]);
            a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y))
        });
        let half = |way: &mut dyn Iterator<Item = usize>| {
            let mut out: Vec<usize> = Vec::new();
            for p in way {
                while let [.., a, b] = out[..]
                    && net.turn(a, b, p) != Orientation::Positive
                {
                    out.pop();
                }
                out.push(p);
            }
            out.pop();
            out
        };
        let hull = [half(&mut row.iter().copied()), half(&mut row.iter().rev().copied())].concat();
        // All in one line, they are a way from the first to the last.
        let mut edge: Vec<(usize, usize)> = row.windows(2).map(|w| (w[0], w[1])).collect();
        if hull.len() > 2 && net.fill(hull.clone()).is_some() {
            row.iter().filter(|p| !hull.contains(p)).for_each(|p| net.insert(*p));
            net.settle();
            edge = net.rim().collect();
        }
        Self { net, edge, heights }
    }

    fn at(&self, p: Point2) -> f64 {
        if let Some(t) = self.net.holding(p) {
            let [(a, ha), (b, hb), (c, hc)] = self.net.all[t].map(|k| self.heights[k]);
            let whole = (b - a).cross(c - a);
            return ha + ((p - a).cross(c - a) * (hb - ha) + (b - a).cross(p - a) * (hc - ha)) / whole;
        }
        let near = |(a, b): &(usize, usize)| {
            let [(a, ha), (b, hb)] = [a, b].map(|k| self.heights[*k]);
            let t = along(a, b, p);
            (a.lerp(b, t).distance(p), ha + (hb - ha) * t)
        };
        let all = self.edge.iter().map(near);
        all.reduce(|a, b| if b.0 < a.0 { b } else { a }).map_or(self.heights[0].1, |n| n.1)
    }
}

/// How far along the line from `a` to `b` the place nearest to `p` lies, from 0 to 1.
fn along(a: Point2, b: Point2, p: Point2) -> f64 {
    ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0)
}

/// The triangles of `net` as faces: those in one plane are one, as long as it stays one ring.
fn faces(net: &Net, high: &[f64]) -> Vec<Vec<usize>> {
    let area = |t: usize| polygon_area(&net.all[t].map(|k| net.at[k]));
    let mut order: Vec<usize> = (0..net.all.len()).collect();
    sort_by(&mut order, |a, b| area(*b).total_cmp(&area(*a)));
    let mut free = vec![true; net.all.len()];
    let mut out = Vec::new();
    for first in order {
        if !std::mem::take(&mut free[first]) {
            continue;
        }
        let [a, b, c] = net.all[first];
        let (ab, ac) = (net.at[b] - net.at[a], net.at[c] - net.at[a]);
        let whole = ab.cross(ac);
        let off = |k: usize| {
            let p = net.at[k] - net.at[a];
            high[a] + (p.cross(ac) * (high[b] - high[a]) + ab.cross(p) * (high[c] - high[a])) / whole - high[k]
        };
        let mut ring = vec![a, b, c];
        let mut i = 0;
        // Round the ring until nothing beside it joins any more.
        let mut still = 0;
        while still < ring.len() {
            let n = ring.len();
            i %= n;
            let (p, q) = (ring[i], ring[(i + 1) % n]);
            let next = net.across(q, p).filter(|(t, k)| free[*t] && off(*k).abs() <= FLAT);
            still += 1;
            match next {
                Some((t, k)) if !ring.contains(&k) => {
                    free[t] = false;
                    ring.insert(i + 1, k);
                    still = 0;
                }
                // It fills the corner at `q`, which then lies inside.
                Some((t, k)) if n > 3 && ring[(i + 2) % n] == k => {
                    free[t] = false;
                    ring.remove((i + 1) % n);
                    still = 0;
                }
                _ => i += 1,
            }
        }
        out.push(ring);
    }
    out
}

/// The ground over `outline`, which may run either way, between the heights at these places. One that lies beyond the outline
/// counts, and one within [`NEAR`] of a side or a corner lies on it.
pub fn terrain(outline: &[Point2], heights: &[(Point2, f64)]) -> Result<Terrain, Ungrounded> {
    let n = outline.len();
    if heights.is_empty() {
        return Err(Ungrounded::Bare);
    } else if heights.len() > MOST_HEIGHTS {
        return Err(Ungrounded::Many);
    }
    let mut given: Vec<(Point2, f64)> = Vec::with_capacity(heights.len());
    for (i, h) in heights.iter().enumerate() {
        match heights[..i].iter().position(|g| g.0.distance(h.0) < NEAR) {
            Some(j) if heights[j].1 != h.1 => return Err(Ungrounded::Twice(j, i)),
            Some(_) => {}
            None => given.push(*h),
        }
    }
    let land = Land::new(&given);
    let here = |p: &Point2| given.iter().find(|g| g.0.distance(*p) < NEAR).map_or_else(|| land.at(*p), |g| g.1);
    let mut high: Vec<f64> = outline.iter().map(here).collect();

    let mut net = Net { at: outline.to_vec(), ..Net::default() };
    let area = polygon_area(outline);
    let round: Vec<usize> = if area > 0.0 { (0..n).collect() } else { (0..n).rev().collect() };
    if n < 3 || area == 0.0 {
        return Err(Ungrounded::Unclear);
    }
    // Corners in line with their neighbours are left out, and put back on their side.
    let mut ring = round.clone();
    while let Some(i) = (0..ring.len()).find(|i| {
        let m = ring.len();
        m > 3 && net.turn(ring[(i + m - 1) % m], ring[*i], ring[(i + 1) % m]) == Orientation::Zero
    }) {
        ring.remove(i);
    }
    net.fill(ring.clone()).ok_or(Ungrounded::Unclear)?;
    for (k, a) in ring.iter().enumerate() {
        let (b, mut from) = (ring[(k + 1) % ring.len()], *a);
        let start = round.iter().position(|c| c == a).unwrap_or(0);
        for c in round.iter().cycle().skip(start + 1).take_while(|c| **c != b) {
            net.split(from, b, *c);
            from = *c;
        }
    }
    let mut on: Vec<Vec<(f64, usize)>> = vec![Vec::new(); n];
    let mut inside = Vec::new();
    for (p, h) in &given {
        if outline.iter().any(|c| c.distance(*p) < NEAR) {
            continue;
        }
        let foot = |i: usize| {
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            let t = along(a, b, *p);
            (t, a.lerp(b, t))
        };
        let (k, side) = (net.at.len(), (0..n).find(|i| foot(*i).1.distance(*p) < NEAR));
        let p = side.map_or(*p, |i| foot(i).1);
        if side.is_none() && net.holding(p).is_none() {
            continue;
        }
        net.at.push(p);
        high.push(*h);
        match side {
            Some(i) => on[i].push((foot(i).0, k)),
            None => inside.push(k),
        }
    }
    let mut sides = Vec::with_capacity(n);
    for (i, all) in on.iter_mut().enumerate() {
        sort_by(all, |a, b| a.0.total_cmp(&b.0));
        let mut side = vec![i];
        for (_, k) in all {
            let (a, b) = (side[side.len() - 1], (i + 1) % n);
            net.split(a, b, *k);
            side.push(*k);
        }
        sides.push(side);
    }
    inside.iter().for_each(|k| net.insert(*k));
    net.settle();
    let mut faces = faces(&net, &high);
    // A corner inside a flat face is no corner any more.
    let mut used = vec![false; net.at.len()];
    sides.iter().chain(&faces).flatten().for_each(|k| used[*k] = true);
    let mut now = Vec::with_capacity(used.len());
    let mut corners = Vec::new();
    for (k, used) in used.iter().enumerate() {
        now.push(corners.len());
        if *used {
            corners.push((net.at[k], high[k]));
        }
    }
    sides.iter_mut().chain(&mut faces).flatten().for_each(|k| *k = now[*k]);
    Ok(Terrain { corners, faces, sides })
}
