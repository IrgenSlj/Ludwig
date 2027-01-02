//! How two bodies stand to each other: how far apart, and between which two points; touching; or one in the other, and in what.
//!
//! The nearest points are looked for on triangles that lie as close to the faces as asked, and found on the faces themselves:
//! from every pair of faces that may hold them, each point goes to the nearest one of the other face until neither moves. So
//! the distance is always one between two points of the bodies, and never a triangle's.

use crate::body::{Body, Course};
use crate::boolean::{Join, Joined, Refusal, join};
use crate::draft::{Meridian, Surface};
use crate::parts::Parts;
use crate::triangles::Fineness;
use crate::turned::{half, spoke};
use ludwig_math::curve::Arc3;
use ludwig_math::interval::Box3;
use ludwig_math::num::atan2;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::{RESOLUTION, Tol};
use ludwig_math::vec::{Dir3, Point2, Point3, Vec2, Vec3};
use std::ops::Range;

/// The nearest two points of two bodies, the face of each it lies on, and the distance between them, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    pub distance: f64,
    pub at: [Point3; 2],
    pub faces: [usize; 2],
}

/// How two bodies stand to each other.
#[derive(Clone, Debug, PartialEq)]
pub enum Stand {
    Apart(Gap),
    /// They have a point, a line or a face in common, and nothing more.
    Touching(Gap),
    /// They take up the same room: this much of it.
    Clashing(Box<Joined>),
    /// They meet, and what they share is a shape the kernel does not make.
    Unjudged(Refusal),
}

/// What triangles take up: their box, and from where to where they go along the way from the one body to the other. Square to a way that
/// is at a slant their boxes reach far over them, and tens of thousands of pairs looked nearer to each other than the nearest.
#[derive(Clone, Copy)]
struct Room {
    boxed: Box3,
    along: [f64; 2],
}

impl Room {
    fn around(at: [Point3; 3], way: &Way) -> Room {
        let along = at.map(|p| (p - way.from).dot(way.to));
        let boxed = Box3::around(at).expect("three points");
        Room { boxed, along: [along[0].min(along[1]).min(along[2]), along[0].max(along[1]).max(along[2])] }
    }

    fn union(self, o: Room) -> Room {
        let along = [self.along[0].min(o.along[0]), self.along[1].max(o.along[1])];
        Room { boxed: self.boxed.union(o.boxed), along }
    }

    /// How far apart two are at the least, `on` being of the body that the way goes to.
    fn apart(&self, on: &Room) -> f64 {
        between(&self.boxed, &on.boxed).max(on.along[0] - self.along[1])
    }
}

/// The way from one body to another: where it starts, and 1 mm of it; nothing where they meet.
struct Way {
    from: Point3,
    to: Vec3,
}

/// A box that lies as its tiles do: its middle, and the ways from there to three of its sides, the longest first. A long face that
/// leans is drawn in slivers as long as itself: an upright box around one holds half the room beside it, and this one the sliver alone.
struct Crate {
    middle: Point3,
    half: [Vec3; 3],
}

/// Only runs of up to so many tiles have one: it takes several looks at each tile, and a longer run is seldom slender or flat.
const CRATED: usize = 256;

impl Crate {
    /// Along the second side of a tile, and as flat as the run is beside it: the two tiles that share their longest side fill such a box,
    /// and a box along that side is twice as large and reaches past them.
    fn around(tiles: &[Tile]) -> Option<Crate> {
        let all = || tiles.iter().flat_map(|t| t.at);
        let [p, q, r] = tiles[0].at;
        let mut sides = [q - p, r - q, p - r];
        sort_by(&mut sides, |a, b| b.length_squared().total_cmp(&a.length_squared()));
        let long = Dir3::new(sides[1])?.vec();
        let off = all().map(|at| (at - p) - long * (at - p).dot(long));
        let wide = Dir3::new(off.max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))?)?.vec();
        let mut middle = p;
        let mut half = [long, wide, long.cross(wide)].map(|axis| {
            let along = all().map(|at| (at - p).dot(axis));
            let [low, high] =
                along.fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], at| [low.min(at), high.max(at)]);
            middle = middle + axis * low.midpoint(high);
            axis * ((high - low) / 2.0)
        });
        sort_by(&mut half, |a, b| b.length_squared().total_cmp(&a.length_squared()));
        Some(Crate { middle, half })
    }

    /// How far it goes to either side of its middle along a way, times the length of that.
    fn reach(&self, way: Vec3) -> f64 {
        self.half.iter().map(|h| h.dot(way).abs()).sum()
    }

    /// How far apart two are at the least: along the way between their middle lines, where they come nearest to each other.
    fn apart(&self, on: &Crate) -> f64 {
        let core = |c: &Crate| [c.middle - c.half[0], c.middle + c.half[0]];
        let [p, q] = segments(core(self), core(on));
        let Some(way) = Dir3::new(q - p).map(Dir3::vec) else { return 0.0 };
        (on.middle - self.middle).dot(way) - self.reach(way) - on.reach(way)
    }
}

/// A triangle, the face it stands for, and what it takes up.
struct Tile {
    at: [Point3; 3],
    face: usize,
    room: Room,
}

impl Tile {
    /// How far apart two are at the least: along the way between their middles. A box around one reaches past it, and this tells two apart
    /// in a fraction of the time that it takes to measure them.
    fn apart(&self, on: &Tile) -> f64 {
        let middle = |t: &Tile| t.at[0] + ((t.at[1] - t.at[0]) + (t.at[2] - t.at[0])) * (1.0 / 3.0);
        let from = middle(self);
        let Some(way) = Dir3::new(middle(on) - from) else { return 0.0 };
        let along = |t: &Tile| t.at.map(|p| (p - from).dot(way.vec()));
        let ([a, b, c], [d, e, f]) = (along(self), along(on));
        d.min(e).min(f) - a.max(b).max(c)
    }
}

/// Tiles by halves, each run halved when the search comes to it: of hundreds of thousands it looks at a few hundred.
struct Tree {
    tiles: Vec<Tile>,
    nodes: Vec<Node>,
}

/// What a run of tiles takes up, and where its halves are once it has them.
struct Node {
    room: Room,
    lies: Option<Crate>,
    /// The face that all of them stand for, if it is one.
    face: Option<usize>,
    run: Range<usize>,
    halves: Option<[usize; 2]>,
}

impl Node {
    /// How far apart the tiles of two are at the least, `on` being of the body that the way goes to.
    fn apart(&self, on: &Node) -> f64 {
        let room = self.room.apart(&on.room);
        self.lies.as_ref().zip(on.lies.as_ref()).map_or(room, |(a, b)| room.max(a.apart(b)))
    }

    /// Whether it reaches farther than another along the way between the two. By as much may it be farther off than it looks, so it is
    /// the one to halve: a plate of a few metres far from a ring of kilometres is, though every triangle of the ring is larger.
    fn reaches_past(&self, on: &Node) -> bool {
        let middle = |n: &Node| n.lies.as_ref().map_or(centre(&n.room.boxed), |lies| lies.middle);
        let way = middle(on) - middle(self);
        let reach = |n: &Node| {
            let size = n.room.boxed.size() * 0.5;
            let upright = size.x * way.x.abs() + size.y * way.y.abs() + size.z * way.z.abs();
            n.lies.as_ref().map_or(upright, |lies| lies.reach(way))
        };
        reach(self) >= reach(on)
    }
}

impl Tree {
    fn new(tiles: Vec<Tile>) -> Tree {
        let mut tree = Tree { nodes: vec![], tiles };
        tree.node(0..tree.tiles.len());
        tree
    }

    fn node(&mut self, run: Range<usize>) -> usize {
        let tiles = &self.tiles[run.clone()];
        let room = tiles.iter().map(|t| t.room).reduce(Room::union).expect("a body has faces");
        let lies = (tiles.len() <= CRATED).then(|| Crate::around(tiles)).flatten();
        let face = Some(tiles[0].face).filter(|face| tiles.iter().all(|t| t.face == *face));
        self.nodes.push(Node { room, lies, face, run, halves: None });
        self.nodes.len() - 1
    }

    /// The two halves of a node with more than one tile: on either side of the middle of where their own middles lie, across the side on
    /// which these lie farthest apart. To put them in order first took longer than the search.
    fn halves(&mut self, of: usize) -> [usize; 2] {
        let Node { ref run, halves, .. } = self.nodes[of];
        if let Some(halves) = halves {
            return halves;
        }
        let run = run.clone();
        let place = |t: &Tile| centre(&t.room.boxed);
        let places = Box3::around(self.tiles[run.clone()].iter().map(place)).expect("more than one");
        let size = places.size();
        let along = |p: Point3| match size {
            _ if size.x >= size.y && size.x >= size.z => p.x,
            _ if size.y >= size.z => p.y,
            _ => p.z,
        };
        let half = along(centre(&places));
        let mut middle = run.start;
        for k in run.clone() {
            if along(place(&self.tiles[k])) < half {
                self.tiles.swap(k, middle);
                middle += 1;
            }
        }
        // All in one place: any half of them.
        if middle == run.start {
            middle += run.len() / 2;
        }
        let halves = [self.node(run.start..middle), self.node(middle..run.end)];
        self.nodes[of].halves = Some(halves);
        halves
    }
}

fn centre(boxed: &Box3) -> Point3 {
    boxed.min.lerp(boxed.max, 0.5)
}

/// How far apart two boxes are.
fn between(a: &Box3, b: &Box3) -> f64 {
    let (p, q) = (b.min - a.max, a.min - b.max);
    Vec3::new(p.x.max(q.x).max(0.0), p.y.max(q.y).max(0.0), p.z.max(q.z).max(0.0)).length()
}

/// The nearest points of a segment and another. The ends first, so what is told of parallel ones is an end's.
fn segments(s: [Point3; 2], t: [Point3; 2]) -> [Point3; 2] {
    let ends = [
        [s[0], Course::Straight(t).nearest(s[0])],
        [s[1], Course::Straight(t).nearest(s[1])],
        [Course::Straight(s).nearest(t[0]), t[0]],
        [Course::Straight(s).nearest(t[1]), t[1]],
    ];
    let (u, v, w) = (s[1] - s[0], t[1] - t[0], s[0] - t[0]);
    let n = u.cross(v);
    let n2 = n.length_squared();
    let (i, j) = (v.cross(w).dot(n) / n2, u.cross(w).dot(n) / n2);
    let passing = (n2 > 0.0 && (0.0..=1.0).contains(&i) && (0.0..=1.0).contains(&j))
        .then(|| [s[0].lerp(s[1], i), t[0].lerp(t[1], j)]);
    ends.into_iter().chain(passing).min_by(|a, b| wide(a).total_cmp(&wide(b))).expect("four at least")
}

fn wide([p, q]: &[Point3; 2]) -> f64 {
    p.distance(*q)
}

/// Where a line square to a triangle, or a segment that goes through it, meets it.
fn through(t: &[Point3; 3], [p, q]: [Point3; 2]) -> Option<Point3> {
    let n = (t[1] - t[0]).cross(t[2] - t[0]);
    let (a, b) = ((p - t[0]).dot(n), (q - t[0]).dot(n));
    if a == b || a * b > 0.0 {
        return None;
    }
    let at = p.lerp(q, a / (a - b));
    (0..3).all(|i| (t[(i + 1) % 3] - t[i]).cross(at - t[i]).dot(n) >= 0.0).then_some(at)
}

/// The nearest points of two triangles: on an edge of each, at a corner of one, or where an edge goes through.
fn tiles(a: &[Point3; 3], b: &[Point3; 3]) -> [Point3; 2] {
    let edge = |t: &[Point3; 3], i: usize| [t[i], t[(i + 1) % 3]];
    let mut best = segments(edge(a, 0), edge(b, 0));
    let mut keep = |c: [Point3; 2]| {
        if wide(&c) < wide(&best) {
            best = c;
        }
    };
    for i in 0..3 {
        (0..3).for_each(|j| keep(segments(edge(a, i), edge(b, j))));
        for (t, o, first) in [(a, b, true), (b, a, false)] {
            let side = |p: Point3, q: Point3| if first { [p, q] } else { [q, p] };
            if let Some(p) = through(o, edge(t, i)) {
                keep([p, p]);
            }
            let n = (o[1] - o[0]).cross(o[2] - o[0]);
            let foot = t[i] - n * ((t[i] - o[0]).dot(n) / n.length_squared().max(f64::MIN_POSITIVE));
            if (0..3).all(|k| (o[(k + 1) % 3] - o[k]).cross(foot - o[k]).dot(n) >= 0.0) {
                keep(side(t[i], foot));
            }
        }
    }
    best
}

impl Course {
    /// The point of it nearest to another.
    pub fn nearest(&self, p: Point3) -> Point3 {
        match self {
            Course::Straight([a, b]) => {
                let d = *b - *a;
                let l2 = d.length_squared();
                if l2 > 0.0 { a.lerp(*b, ((p - *a).dot(d) / l2).clamp(0.0, 1.0)) } else { *a }
            }
            Course::Round(arc) => on_arc(arc, p),
            Course::Oval(arc) => arc.at(arc.nearest(p)),
            Course::Helix(h) => h.at(h.nearest(p)),
            Course::Fitted(f) => f.at(f.nearest(p)),
        }
    }
}

fn on_arc(arc: &Arc3, p: Point3) -> Point3 {
    let l = arc.circle.frame.to_uv(p);
    let angle = atan2(l.y, l.x);
    if arc.spans(angle) {
        return arc.at(arc.within(angle));
    }
    let [a, b] = arc.ends();
    if p.distance(a) <= p.distance(b) { a } else { b }
}

impl Surface {
    /// The point of the whole surface nearest to another; `None` when it is the tip of a cone.
    fn nearest(&self, p: Point3) -> Option<Point3> {
        if let Surface::Plane(plane) = self {
            return Some(plane.project(p));
        }
        let t = self.round()?;
        let (q, angle) = half(&t.axis, p);
        let on: Point2 = match &t.meridian {
            Meridian::Line(l) => l.at(l.param(q)),
            Meridian::Arc { circle, .. } => {
                let out = q - circle.center;
                let l = out.length();
                circle.center + if l > 0.0 { out * (circle.radius / l) } else { Vec2::new(circle.radius, 0.0) }
            }
        };
        (on.x >= 0.0).then(|| t.axis.origin + spoke(&t.axis, angle) * on.x + t.axis.z() * on.y)
    }
}

impl Parts<'_> {
    /// The point of a face nearest to another: where the surface comes nearest, if that is on the face, or on an edge.
    fn nearest(&self, f: usize, p: Point3) -> Point3 {
        let face = &self.body.faces[f];
        if let Some(q) = face.surface.nearest(p).filter(|q| self.covers(f, *q)) {
            return q;
        }
        let edges = face.loops.iter().cloned().flatten().map(|c| self.body.course(c).nearest(p));
        edges.min_by(|a, b| a.distance(p).total_cmp(&b.distance(p))).expect("a face has edges")
    }
}

/// So close do the triangles lie to flat and once bent faces, and to those bent both ways, where there are many more, mm.
const NEAR: [f64; 2] = [1e-3, 0.05];

/// The triangles of a body, and how far they may lie from its faces.
fn tree(body: &Body, way: &Way) -> Option<(Tree, f64)> {
    let twice = body.faces.iter().any(|f| f.surface.patch().is_some());
    let fine = body.eased(Fineness { bow: NEAR[usize::from(twice)], turn: 0.5 });
    let drawing = body.draw(fine)?;
    let mut all = vec![];
    for (face, f) in drawing.faces.iter().enumerate() {
        all.extend(f.triangles.iter().map(|t| {
            let at = t.map(|i| f.points[i]);
            Tile { at, face, room: Room::around(at, way) }
        }));
    }
    let tree = Tree::new(all);
    // A very large arc is drawn in so many parts and no more.
    let most = 4e-7 * tree.nodes[0].room.boxed.size().length();
    let flat = body.arcs.is_empty();
    Some((tree, if flat { RESOLUTION } else { fine.bow + most }))
}

/// The nearest two points of two bodies, or where they meet one point of both, the first that is found. `None` when a body
/// cannot be drawn, or has a face that rises as it turns: the nearest point of such a face is not worked out yet.
pub fn gap(first: &Body, second: &Body) -> Option<Gap> {
    if first.rising().or(second.rising()).is_some() {
        return None;
    }
    let sides = [Parts::new(first), Parts::new(second)];
    let guess = guessed(&sides);
    let [from, to] = guess.at;
    let way = Way { from, to: Dir3::new(to - from).map_or(Vec3::ZERO, Dir3::vec) };
    let ((mut a, near), (mut b, far)) = (tree(first, &way)?, tree(second, &way)?);
    let slack = 2.0 * (near + far);
    if guess.distance <= RESOLUTION {
        return Some(guess);
    }
    // The nearest tiles so far of each pair of faces.
    let mut found = vec![(guess.faces, guess.at)];
    let mut least = guess.distance;
    // Tiles of two faces that are farther than this change nothing: of each two faces only the nearest two tiles count.
    let most = |found: &[([usize; 2], [Point3; 2])], least: f64, one: &Node, other: &Node| {
        let pair = one.face.zip(other.face).map(|(f, g)| [f, g]);
        let known = found.iter().find(|f| Some(f.0) == pair);
        known.map_or(least + slack, |f| wide(&f.1).min(least + slack))
    };
    let mut open = vec![(0, 0, a.nodes[0].apart(&b.nodes[0]))];
    while let Some((i, j, apart)) = open.pop() {
        let (one, other) = (&a.nodes[i], &b.nodes[j]);
        if apart > most(&found, least, one, other) {
            continue;
        }
        let (many, others) = (one.run.len() > 1, other.run.len() > 1);
        let mut next: Vec<(usize, usize, f64)> = if many && (!others || one.reaches_past(other)) {
            a.halves(i).map(|i| (i, j, 0.0)).to_vec()
        } else if others {
            b.halves(j).map(|j| (i, j, 0.0)).to_vec()
        } else {
            vec![]
        };
        next.iter_mut().for_each(|(i, j, d)| *d = a.nodes[*i].apart(&b.nodes[*j]));
        // The nearer one is looked at first.
        sort_by(&mut next, |p, q| q.2.total_cmp(&p.2));
        if !next.is_empty() {
            open.extend(next);
            continue;
        }
        let (s, t) = (&a.tiles[a.nodes[i].run.start], &b.tiles[b.nodes[j].run.start]);
        if s.apart(t) > most(&found, least, &a.nodes[i], &b.nodes[j]) {
            continue;
        }
        let (pair, at) = ([s.face, t.face], tiles(&s.at, &t.at));
        least = least.min(wide(&at));
        let was = found.iter_mut().find(|f| f.0 == pair);
        // Nothing is nearer than faces that meet, and solids that cross have thousands of tiles that do. Two faces are
        // tried once: where their tiles meet, they themselves may still pass each other.
        if wide(&at) <= RESOLUTION && was.as_ref().is_none_or(|f| wide(&f.1) > RESOLUTION) {
            let met = settled(&sides, pair, at);
            if met.distance <= RESOLUTION {
                return Some(met);
            }
        }
        match was {
            Some(f) if wide(&at) < wide(&f.1) => f.1 = at,
            Some(_) => {}
            None => found.push((pair, at)),
        }
    }
    found.retain(|f| wide(&f.1) <= least + slack);
    let gaps = found.into_iter().map(|(faces, at)| settled(&sides, faces, at));
    gaps.min_by(|a, b| a.distance.total_cmp(&b.distance))
}

/// A first guess, from the middle between two bodies, or of what their boxes share: a point of each goes to the nearest one of the
/// other, a few times. Two that cross or touch have mostly met by then. For others it is a distance that nothing farther needs to
/// be looked at for: among boxes that overlap, the search would go down any of them first.
fn guessed(sides: &[Parts; 2]) -> Gap {
    let nearest = |side: usize, p: Point3| {
        let all = (0..sides[side].body.faces.len()).map(|f| (f, sides[side].nearest(f, p)));
        all.min_by(|a, b| a.1.distance(p).total_cmp(&b.1.distance(p))).expect("a body has faces")
    };
    let [a, b] = [0, 1].map(|side| sides[side].body.bounds());
    let low = Point3::new(a.min.x.max(b.min.x), a.min.y.max(b.min.y), a.min.z.max(b.min.z));
    let high = Point3::new(a.max.x.min(b.max.x), a.max.y.min(b.max.y), a.max.z.min(b.max.z));
    let mut two = [(0, low.lerp(high, 0.5)); 2];
    for _ in 0..GUESSES {
        two[0] = nearest(0, two[1].1);
        two[1] = nearest(1, two[0].1);
    }
    settled(sides, two.map(|t| t.0), two.map(|t| t.1))
}

/// So often the points of a first guess may come to another pair of faces.
const GUESSES: usize = 4;

/// From two points near two faces, the points of the faces that are nearest to each other there.
fn settled(sides: &[Parts; 2], faces: [usize; 2], [_, q]: [Point3; 2]) -> Gap {
    let mut p = sides[0].nearest(faces[0], q);
    let mut q = sides[1].nearest(faces[1], p);
    let mut distance = p.distance(q);
    for _ in 0..10_000 {
        let next = sides[0].nearest(faces[0], q);
        let other = sides[1].nearest(faces[1], next);
        let now = next.distance(other);
        if now >= distance {
            break;
        }
        let less = distance - now;
        (p, q, distance) = (next, other, now);
        if less <= 1e-6 * RESOLUTION {
            break;
        }
    }
    Gap { distance, at: [p, q], faces }
}

/// How two bodies stand to each other. `None` when one of them cannot be drawn.
pub fn stand(first: &Body, second: &Body) -> Option<Stand> {
    let refused = if first.bounds().intersects(second.bounds(), Tol::RESOLUTION) {
        match join(first, second, Join::Common) {
            Ok(both) => return Some(Stand::Clashing(Box::new(both))),
            Err(why) => Some(why).filter(|why| *why != Refusal::Nothing),
        }
    } else {
        None
    };
    let gap = gap(first, second)?;
    Some(match refused {
        None if gap.distance <= RESOLUTION => Stand::Touching(gap),
        Some(why) if gap.distance <= RESOLUTION => Stand::Unjudged(why),
        _ => Stand::Apart(gap),
    })
}
