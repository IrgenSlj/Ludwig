//! A solid as others write it: a face may go right round with a seam, and an edge may end where it starts. Our bodies have
//! neither, so a whole turn is parted into two, at places where nothing else is in the way.

use super::read::Unread;
use crate::draft::{Bend, Draft, DraftArc, DraftFace, Meridian, Step, Surface, Turned, Vertex};
use crate::fitted::{turns_back, wide};
use crate::oval::Turn;
use crate::turned::spoke;
use ludwig_math::fitted::Fitted;
use ludwig_math::num::{atan2, cos, normalize_angle, sin};
use ludwig_math::oval::{Form, OvalArc};
use ludwig_math::tol::Tol;
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir3, Point3, Vec3};
use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

/// A curved edge's centre, its axis and its bend: it goes round counter-clockwise.
pub(super) type Curve = (Point3, Dir3, Bend);

/// An edge as the file has it. Its two ends may be one.
#[derive(Clone, Debug)]
pub(super) struct Edge {
    pub ends: [usize; 2],
    pub curve: Option<Curve>,
}

/// Where an edge runs, from its one end to its other.
pub(super) enum Run {
    Straight([Point3; 2]),
    Oval(OvalArc),
    Fitted(Fitted),
}

impl Run {
    /// A place by the share of the edge before it.
    fn at(&self, part: f64) -> Point3 {
        match self {
            Run::Straight([a, b]) => a.lerp(*b, part),
            Run::Oval(arc) => arc.at(arc.from + arc.sweep * part),
            Run::Fitted(f) => f.at(f.whole() * part),
        }
    }

    /// So many pieces show how it goes.
    fn pieces(&self, round: u32) -> u32 {
        match self {
            Run::Straight(_) => 1,
            Run::Oval(_) => round,
            Run::Fitted(f) => round.max(4 * f.count() as u32),
        }
    }
}

/// An edge used by a face, and whether it runs forward there.
pub(super) type Use = (usize, bool);

/// A face as the file has it: its loops in any order, unless the first is told to be the outline.
#[derive(Clone, Debug)]
pub(super) struct Whole {
    /// The line it stands on.
    pub id: usize,
    pub name: String,
    pub surface: Surface,
    pub loops: Vec<Vec<Use>>,
    pub outlined: bool,
}

/// A solid as the file has it.
#[derive(Default)]
pub(super) struct Rough {
    pub vertices: Vec<Vertex>,
    pub edges: Vec<Edge>,
    pub faces: Vec<Whole>,
    /// The two parts of an edge that was parted.
    parts: BTreeMap<usize, [usize; 2]>,
    /// Nearer than this is the same place.
    pub within: f64,
}

/// What a face is parted across: round an axis, or round the bar of a ring.
#[derive(Clone, Copy)]
pub(super) enum Way {
    Round(Frame),
    Bar { axis: Frame, wide: f64 },
}

/// Where a loop passes an angle.
#[derive(Clone, Copy)]
enum Spot {
    Vertex(usize),
    On(usize, Point3),
}

/// The loops that go right round: the one that runs with the angle and the one that runs against it, or the tip in its place.
struct Belt {
    with: Rim,
    against: Rim,
    /// The loops that don't: holes.
    holes: Vec<Vec<Use>>,
}

enum Rim {
    Loop(Vec<Use>),
    Tip(Point3),
}

impl Way {
    pub fn angle(&self, p: Point3) -> f64 {
        let (Way::Round(axis) | Way::Bar { axis, .. }) = self;
        let at = axis.to_local(p);
        match self {
            Way::Round(_) => atan2(at.y, at.x),
            Way::Bar { wide, .. } => atan2(at.z, at.x.hypot(at.y) - wide),
        }
    }

    /// The way a point at this place moves as the angle grows.
    pub fn forward(&self, p: Point3) -> Vec3 {
        let (Way::Round(axis) | Way::Bar { axis, .. }) = self;
        let at = axis.to_local(p);
        let out = axis.x() * at.x + axis.y() * at.y;
        match self {
            Way::Round(_) => axis.z().vec().cross(out),
            Way::Bar { wide, .. } => {
                let far = out.length();
                axis.z() * (far - wide) - out * (at.z / far)
            }
        }
    }
}

impl Rough {
    /// The solid as a body wants it, and what each face is called.
    pub fn settled(mut self) -> Result<(Draft, Vec<String>), Unread> {
        let mut faces = vec![];
        for mut face in std::mem::take(&mut self.faces) {
            if !matches!(face.surface, Surface::Plane(_)) {
                face.loops = unseamed(&face.loops);
            }
            faces.extend(self.parted(face)?);
        }
        for e in 0..self.edges.len() {
            if self.edges[e].ends[0] == self.edges[e].ends[1] && !self.parts.contains_key(&e) {
                self.part(e, self.run(e).at(0.5));
            }
        }
        faces.iter().for_each(|f| self.one_way(f));
        for face in &mut faces {
            face.loops = face.loops.iter().map(|l| self.pieces(l)).collect();
            if !face.outlined {
                self.outline_first(face);
            }
        }
        Ok(self.draft(faces))
    }

    /// Parts the fitted edges of a round face where they turn back round its axis, and lets none go far round in one piece.
    fn one_way(&mut self, face: &Whole) {
        let axis = match &face.surface {
            Surface::Cylinder(c) => c.axis,
            Surface::Turned(t) => t.axis,
            Surface::Plane(_) | Surface::Rising(_) => return,
        };
        for (e, _) in face.loops.iter().flat_map(|l| self.pieces(l)).collect::<Vec<Use>>() {
            let Run::Fitted(f) = self.run(e) else { continue };
            let turns: Vec<Point3> = turns_back(&f, &axis).into_iter().map(|t| f.at(t)).collect();
            if let Some(short) = f.parted(|piece| wide(&axis, piece)) {
                self.edges[e].curve = fitted(short);
            }
            let mut last = e;
            for p in turns {
                if self.edges[last].ends.iter().all(|v| self.at(*v).distance(p) > self.within) {
                    self.part(last, p);
                    last = self.parts[&last][1];
                }
            }
        }
    }

    /// The faces with the vertices and arcs that they use, numbered as they were.
    fn draft(self, faces: Vec<Whole>) -> (Draft, Vec<String>) {
        let mut used = vec![false; self.vertices.len()];
        let mut curved = vec![false; self.edges.len()];
        for (e, _) in faces.iter().flat_map(|f| f.loops.iter().flatten()) {
            self.edges[*e].ends.iter().for_each(|v| used[*v] = true);
            curved[*e] = self.edges[*e].curve.is_some();
        }
        let count = |all: &[bool]| -> Vec<usize> {
            all.iter()
                .scan(0, |n, u| {
                    *n += usize::from(*u);
                    Some(n.saturating_sub(1))
                })
                .collect()
        };
        let (vertex, arc) = (count(&used), count(&curved));
        let vertices = self.vertices.iter().zip(&used).filter(|v| *v.1).map(|v| *v.0).collect();
        let arcs = self.edges.iter().zip(&curved).filter(|e| *e.1).filter_map(|(e, _)| {
            let (center, axis, bend) = e.curve.clone()?;
            Some(DraftArc { center, axis, ends: e.ends.map(|v| vertex[v]), bend })
        });
        let step =
            |u: &Use| Step { from: vertex[self.start(*u)], arc: self.edges[u.0].curve.is_some().then(|| arc[u.0]) };
        let mut names = vec![];
        let laid = faces.into_iter().map(|f| {
            names.push(f.name);
            DraftFace { surface: f.surface, loops: f.loops.iter().map(|l| l.iter().map(step).collect()).collect() }
        });
        let laid = laid.collect();
        (Draft { vertices, arcs: arcs.collect(), faces: laid }, names)
    }

    pub fn start(&self, (e, forward): Use) -> usize {
        self.edges[e].ends[usize::from(!forward)]
    }

    pub fn at(&self, v: usize) -> Point3 {
        self.vertices[v].at
    }

    /// An edge with where it starts and how far it goes.
    pub fn run(&self, e: usize) -> Run {
        if let Some((_, _, Bend::Fitted(f))) = &self.edges[e].curve {
            return Run::Fitted(f.clone());
        }
        self.oval(e).map_or_else(|| Run::Straight(self.edges[e].ends.map(|v| self.at(v))), Run::Oval)
    }

    /// The same of one on a circle or an ellipse.
    pub fn oval(&self, e: usize) -> Option<OvalArc> {
        let Edge { ends, curve } = &self.edges[e];
        let (center, axis, bend) = curve.clone()?;
        let [a, b] = ends.map(|v| self.at(v));
        let (long, short) = match bend {
            Bend::Oval { long, short } => (long, axis.vec().cross(long) * (short / long.length())),
            Bend::Fitted(_) => return None,
            _ => (a - center, axis.vec().cross(a - center)),
        };
        let angle = |p: Point3| {
            let d = p - center;
            atan2(d.dot(short) / short.dot(short), d.dot(long) / long.dot(long))
        };
        let from = angle(a);
        let sweep = if ends[0] == ends[1] { TAU } else { normalize_angle(angle(b) - from) };
        Some(OvalArc { center, long, short, from, sweep })
    }

    /// Points along an edge, its ends among them.
    pub fn along(&self, e: usize) -> Vec<Point3> {
        let run = self.run(e);
        let many = run.pieces(16);
        (0..=many).map(|i| run.at(f64::from(i) / f64::from(many))).collect()
    }

    /// Points along an edge, so near each other that the way round between two of them is told: by the tip of a cone or the pole of
    /// a ball half a turn may take no longer than a hair.
    pub fn along_way(&self, e: usize, way: &Way) -> Vec<Point3> {
        let run = self.run(e);
        if let Run::Straight(ends) = run {
            return ends.into();
        }
        let many = run.pieces(8);
        let share = |i: u32| f64::from(i) / f64::from(many);
        let mut all = vec![run.at(0.0)];
        let mut open: Vec<(f64, f64)> = (0..many).rev().map(|i| (share(i), share(i + 1))).collect();
        while let Some((from, to)) = open.pop() {
            let [p, q] = [from, to].map(|part| run.at(part));
            let by = normalize_angle(way.angle(q) - way.angle(p) + PI) - PI;
            if by.abs() > 0.5 && to - from > 1e-12 {
                let half = 0.5 * (from + to);
                open.extend([(half, to), (from, half)]);
            } else {
                all.push(q);
            }
        }
        all
    }

    /// Parts an edge in two at a point of it; both faces beside it then have the pieces.
    pub fn part(&mut self, e: usize, at: Point3) -> usize {
        let v = self.vertices.len();
        self.vertices.push(Vertex { at, tol: Tol::RESOLUTION });
        let Edge { ends: [a, b], curve } = self.edges[e].clone();
        let next = self.edges.len();
        let [one, two] = match &curve {
            Some((_, _, Bend::Fitted(f))) => {
                let t = f.nearest(at);
                // At an end there is no second part; the check then names the edge.
                [[0.0, t], [t, f.whole()]].map(|part| fitted(f.part(part).unwrap_or_else(|| f.clone())))
            }
            _ => [curve.clone(), curve],
        };
        self.edges.extend([Edge { ends: [a, v], curve: one }, Edge { ends: [v, b], curve: two }]);
        self.parts.insert(e, [next, next + 1]);
        v
    }

    /// A loop with the pieces of every edge that was parted.
    pub fn pieces(&self, ring: &[Use]) -> Vec<Use> {
        let mut open: Vec<Use> = ring.iter().rev().copied().collect();
        let mut all = vec![];
        while let Some((e, forward)) = open.pop() {
            match self.parts.get(&e) {
                None => all.push((e, forward)),
                Some([one, two]) => {
                    open.extend(if forward { [(*two, true), (*one, true)] } else { [(*one, false), (*two, false)] })
                }
            }
        }
        all
    }

    /// The loop that reaches farthest holds the others.
    fn outline_first(&self, face: &mut Whole) {
        let reach = |l: &Vec<Use>| {
            let all: Vec<Point3> = l.iter().flat_map(|u| self.along(u.0)).collect();
            let size = |of: fn(&Point3) -> f64| {
                let ends = |(lo, hi): (f64, f64), p: &Point3| (lo.min(of(p)), hi.max(of(p)));
                let (lo, hi) = all.iter().fold((f64::INFINITY, f64::NEG_INFINITY), ends);
                hi - lo
            };
            size(|p| p.x) + size(|p| p.y) + size(|p| p.z)
        };
        let far: Vec<f64> = face.loops.iter().map(reach).collect();
        if let Some(most) = (0..far.len()).reduce(|a, b| if far[b] > far[a] { b } else { a }) {
            face.loops.swap(0, most);
        }
    }

    /// A face that goes right round in two, or in four where it does both ways.
    fn parted(&mut self, face: Whole) -> Result<Vec<Whole>, Unread> {
        let wanted = |what: &'static str| Unread::Wanted { id: face.id, what };
        let unparted = || wanted("a place where its whole turn can be parted");
        let ways = match face.surface {
            Surface::Plane(_) => return if face.loops.is_empty() { Err(wanted("an outline")) } else { Ok(vec![face]) },
            Surface::Cylinder(c) => vec![Way::Round(c.axis)],
            Surface::Rising(_) => vec![],
            Surface::Turned(t) => match (t.ball(), t.meridian) {
                (Some(_), _) => return self.on_ball(&face, &t),
                (None, Meridian::Line(_)) => vec![Way::Round(t.axis)],
                (None, Meridian::Arc { .. }) if face.loops.is_empty() => return Ok(self.ring(&face, &t)),
                (None, Meridian::Arc { circle, .. }) => {
                    let bar = Frame::new(
                        t.axis.to_world(Point3::new(0.0, 0.0, circle.center.y)),
                        t.axis.z(),
                        Some(t.axis.x()),
                    );
                    vec![Way::Round(t.axis), Way::Bar { axis: bar, wide: circle.center.x }]
                }
            },
        };
        let mut turns = false;
        for way in ways {
            let loops: Vec<Vec<Use>> = face.loops.iter().map(|l| self.pieces(l)).collect();
            let winds: Vec<i32> = loops.iter().map(|l| self.winds(l, &way)).collect();
            if winds.iter().all(|w| *w == 0) {
                continue;
            }
            turns = true;
            if let Some(two) = self.halves(&face.surface, &way, loops, &winds) {
                return Ok(two.map(|loops| Whole { loops, outlined: true, ..face.clone() }).into());
            }
        }
        if turns || face.loops.is_empty() { Err(unparted()) } else { Ok(vec![face]) }
    }

    /// How often a loop goes round. One through a tip does not: it ends there and starts again.
    pub fn winds(&self, ring: &[Use], way: &Way) -> i32 {
        let still = |p: &Point3| way.forward(*p).length() <= self.within;
        if ring.iter().any(|u| self.along_way(u.0, way).iter().any(still)) {
            return 0;
        }
        let turn = |u: &Use| {
            let on: Vec<f64> = self.along_way(u.0, way).into_iter().map(|p| way.angle(p)).collect();
            let sum: f64 = on.windows(2).map(|w| normalize_angle(w[1] - w[0] + PI) - PI).sum();
            if u.1 { sum } else { -sum }
        };
        (ring.iter().map(turn).sum::<f64>() / TAU).round() as i32
    }

    fn belt(&self, surface: &Surface, loops: Vec<Vec<Use>>, winds: &[i32]) -> Option<Belt> {
        let (mut with, mut against, mut holes) = (None, None, vec![]);
        for (l, w) in loops.into_iter().zip(winds) {
            let place = match w {
                0 => {
                    holes.push(l);
                    continue;
                }
                1 => &mut with,
                -1 => &mut against,
                _ => return None,
            };
            if place.replace(l).is_some() {
                return None;
            }
        }
        let tip = || if let Surface::Turned(t) = surface { t.end(with.is_some()).map(Rim::Tip) } else { None };
        let (with, against) = match (&with, &against) {
            (Some(_), Some(_)) => (with.map(Rim::Loop)?, against.map(Rim::Loop)?),
            (Some(_), None) => {
                let tip = tip()?;
                (with.map(Rim::Loop)?, tip)
            }
            _ => (tip()?, against.map(Rim::Loop)?),
        };
        Some(Belt { with, against, holes })
    }

    /// Where a loop passes an angle; `None` when it runs along it.
    fn passes(&self, ring: &[Use], way: &Way, angle: f64) -> Option<Vec<Spot>> {
        let mut spots = vec![];
        for u in ring {
            let v = self.start(*u);
            if self.off(way, self.at(v), angle) <= self.within {
                spots.push(Spot::Vertex(v));
            }
            let ends = self.edges[u.0].ends.map(|v| self.at(v));
            for p in self.crossed(u.0, way, angle)? {
                if ends.iter().all(|e| e.distance(p) > self.within) {
                    spots.push(Spot::On(u.0, p));
                }
            }
        }
        Some(spots)
    }

    /// How far a point lies from the places at an angle, along the way round.
    fn off(&self, way: &Way, p: Point3, angle: f64) -> f64 {
        let by = normalize_angle(way.angle(p) - angle + PI) - PI;
        by.abs() * way.forward(p).length()
    }

    /// The points of an edge at an angle, its ends perhaps among them; `None` when all of it may be there.
    fn crossed(&self, e: usize, way: &Way, angle: f64) -> Option<Vec<Point3>> {
        let (Way::Round(axis) | Way::Bar { axis, .. }) = way;
        let run = self.run(e);
        let along = (0..=4).map(|i| run.at(f64::from(i) / 4.0)).fold(0.0, |most, p| self.off(way, p, angle).max(most));
        if along <= self.within {
            return None;
        }
        // Across the way out at this angle: nought there and opposite.
        let (across, from) = match way {
            Way::Round(_) => (spoke(axis, angle + 0.5 * PI), axis.origin),
            Way::Bar { .. } => {
                let Run::Oval(OvalArc { center, .. }) = run else { return None };
                let at = axis.to_local(center);
                // Only a circle of the bar changes this angle, not one round the axis.
                if at.x.hypot(at.y) <= self.within {
                    return Some(vec![]);
                }
                let out = spoke(axis, atan2(at.y, at.x));
                (axis.z() * cos(angle) - out * sin(angle), center)
            }
        };
        let off = |p: Point3| (p - from).dot(across);
        let points = match run {
            Run::Straight([a, b]) => {
                let (s, t) = (off(a), off(b));
                if (s < 0.0) == (t < 0.0) { vec![] } else { vec![a.lerp(b, s / (s - t))] }
            }
            Run::Fitted(f) => {
                let form = Form { origin: from, squares: vec![], line: across, level: 0.0 };
                f.stops(&form).into_iter().map(|t| f.at(t)).filter(|p| off(*p).abs() <= self.within).collect()
            }
            Run::Oval(arc) => {
                let (c, s, d) = (across.dot(arc.long), across.dot(arc.short), off(arc.center));
                let most = c.hypot(s);
                if d.abs() >= most {
                    vec![]
                } else {
                    let (top, by) = (atan2(s, c), atan2((most * most - d * d).sqrt(), -d));
                    let on = |t: &f64| normalize_angle(t - arc.from) <= arc.sweep;
                    [top - by, top + by].into_iter().filter(on).map(|t| arc.at(t)).collect()
                }
            }
        };
        let here = |p: &Point3| (normalize_angle(way.angle(*p) - angle + PI) - PI).abs() < 0.5 * PI;
        Some(points.into_iter().filter(here).collect())
    }

    /// The one place where a rim passes an angle.
    fn spot(&self, rim: &Rim, way: &Way, angle: f64) -> Option<Option<Spot>> {
        match rim {
            Rim::Tip(_) => Some(None),
            Rim::Loop(l) => match self.passes(l, way, angle)?.as_slice() {
                [one] => Some(Some(*one)),
                _ => None,
            },
        }
    }

    fn free(&self, belt: &Belt, way: &Way, angle: f64) -> bool {
        [&belt.with, &belt.against].iter().all(|r| self.spot(r, way, angle).is_some())
            && belt.holes.iter().all(|h| self.passes(h, way, angle).is_some_and(|p| p.is_empty()))
    }

    /// The outlines and holes of the two halves. `None` when no two places are free.
    pub fn halves(
        &mut self,
        surface: &Surface,
        way: &Way,
        loops: Vec<Vec<Use>>,
        winds: &[i32],
    ) -> Option<[Vec<Vec<Use>>; 2]> {
        let belt = self.belt(surface, loops, winds)?;
        // First where there is a vertex already, as at the seam.
        let corners =
            [&belt.with, &belt.against].into_iter().flat_map(|r| if let Rim::Loop(l) = r { l.as_slice() } else { &[] });
        let corners = corners.map(|u| way.angle(self.at(self.start(*u))));
        let angles: Vec<f64> = corners.chain((0..24).map(|i| (f64::from(i) + 0.37) * TAU / 24.0)).collect();
        let one = angles.iter().copied().find(|a| self.free(&belt, way, *a))?;
        let short = |a: f64| (normalize_angle(a - one) - PI).abs();
        let mut rest: Vec<f64> = std::iter::once(one + PI).chain(angles).collect();
        ludwig_math::sorted::sort_by(&mut rest, |a, b| short(*a).total_cmp(&short(*b)));
        let two = rest.into_iter().take_while(|a| short(*a) < PI - 0.1).find(|a| self.free(&belt, way, *a))?;
        // Each rim's vertex at each of the two angles, and the edges from the one rim to the other.
        let corner = |rough: &mut Rough, rim: &Rim, angle: f64| match (rim, rough.spot(rim, way, angle)??) {
            (_, Spot::Vertex(v)) => Some(v),
            (Rim::Loop(l), Spot::On(e, p)) => {
                debug_assert!(l.iter().any(|u| u.0 == e));
                Some(rough.part(e, p))
            }
            (Rim::Tip(_), Spot::On(..)) => None,
        };
        let rims = |rough: &mut Rough, rim: &Rim| -> Option<([usize; 2], [Vec<Use>; 2])> {
            if let Rim::Tip(p) = rim {
                let v = rough.vertices.len();
                rough.vertices.push(Vertex { at: *p, tol: Tol::RESOLUTION });
                return Some(([v; 2], [vec![], vec![]]));
            }
            let Rim::Loop(l) = rim else { return None };
            let first = corner(rough, rim, one)?;
            // The second place may lie on a piece of the edge that the first has parted.
            let l = rough.pieces(l);
            let second = corner(rough, &Rim::Loop(l.clone()), two)?;
            let l = rough.pieces(&l);
            let turn = |v: usize| l.iter().position(|u| rough.start(*u) == v);
            let (i, j) = (turn(first)?, turn(second)?);
            let part = |from: usize, to: usize| {
                let count = (to + l.len() - from) % l.len();
                l.iter().cycle().skip(from).take(count).copied().collect::<Vec<Use>>()
            };
            Some(([first, second], [part(i, j), part(j, i)]))
        };
        let (a, [ahead, on]) = rims(self, &belt.with)?;
        let (b, [back, home]) = rims(self, &belt.against)?;
        let links = [0, 1].map(|i| self.link(surface, way, [a[i], b[i]], [one, two][i]));
        // Its first piece runs from the one place to the other, so what runs against the angle comes back in its second.
        let outlines = [
            [ahead, vec![(links[1], true)], home, vec![(links[0], false)]].concat(),
            [on, vec![(links[0], true)], back, vec![(links[1], false)]].concat(),
        ];
        let mut halves = outlines.map(|o| vec![o]);
        for hole in belt.holes {
            let at = way.angle(self.at(self.start(*hole.first()?)));
            halves[usize::from(normalize_angle(at - one) > normalize_angle(two - one))].push(hole);
        }
        Some(halves)
    }

    /// The edge on the surface at one angle, from the rim that runs with it to the one that runs against it.
    pub fn link(&mut self, surface: &Surface, way: &Way, ends: [usize; 2], angle: f64) -> usize {
        let [a, b] = ends.map(|v| self.at(v));
        let curve = match (surface, way) {
            (Surface::Turned(t), Way::Round(axis)) => t.round_bar(angle).map(|(center, radius)| {
                let (out, up) = (spoke(axis, angle), axis.z().vec());
                let high = |p: Point3| (p - center).dot(up) / radius;
                let rises = if t.ball().is_some() {
                    high(b) > high(a)
                } else {
                    leaves(t, way, a).dot(up * (a - center).dot(out) - out * (a - center).dot(up)) > 0.0
                };
                (center, square(axis, angle, !rises))
            }),
            (Surface::Turned(t), Way::Bar { axis, .. }) => {
                let center = axis.to_world(Point3::new(0.0, 0.0, axis.to_local(a).z));
                let round = Way::Round(*axis).forward(a);
                Some((center, if leaves(t, way, a).dot(round) > 0.0 { axis.z() } else { -axis.z() }))
            }
            _ => None,
        };
        self.edges.push(Edge { ends, curve: curve.map(|(center, axis)| (center, axis, Bend::Circle)) });
        self.edges.len() - 1
    }

    /// A whole ring in four patches.
    fn ring(&mut self, face: &Whole, t: &Turned) -> Vec<Whole> {
        let Meridian::Arc { circle, .. } = t.meridian else { return vec![] };
        let (u, v) = ([0.0, PI], [0.0, PI]);
        let corner = |u: f64, v: f64| {
            let q = circle.center + ludwig_math::vec::Vec2::new(cos(v), sin(v)) * circle.radius;
            crate::turned::lifted(&t.axis, q, u)
        };
        let first = self.vertices.len();
        let at = |i: usize, j: usize| first + 2 * (i % 2) + j % 2;
        for p in u.iter().flat_map(|u| v.map(|v| corner(*u, v))) {
            self.vertices.push(Vertex { at: p, tol: Tol::RESOLUTION });
        }
        let mut add = |ends: [usize; 2], center: Point3, axis: Dir3| {
            self.edges.push(Edge { ends, curve: Some((center, axis, Bend::Circle)) });
            self.edges.len() - 1
        };
        // Round the axis at one place of the bar, and round the bar at one angle.
        let round = [0, 1].map(|i| {
            [0, 1].map(|j| {
                let high = circle.center.y + sin(v[j]) * circle.radius;
                add([at(i, j), at(i + 1, j)], t.axis.to_world(Point3::new(0.0, 0.0, high)), t.axis.z())
            })
        });
        let bar = [0, 1].map(|i| {
            let center = crate::turned::lifted(&t.axis, circle.center, u[i]);
            [0, 1].map(|j| add([at(i, j), at(i, j + 1)], center, square(&t.axis, u[i], false)))
        });
        let patch = |(i, j): (usize, usize)| {
            let o = 1 - i;
            let p = 1 - j;
            let ring = vec![(round[i][j], true), (bar[o][j], true), (round[i][p], false), (bar[i][j], false)];
            let ring = if t.outward() { ring } else { ring.into_iter().rev().map(|(e, f)| (e, !f)).collect() };
            Whole { loops: vec![ring], outlined: true, ..face.clone() }
        };
        [(0, 0), (0, 1), (1, 0), (1, 1)].map(patch).into()
    }
}

pub(super) fn fitted(f: Fitted) -> Option<Curve> {
    let Turn { center, axis, bend } = Turn::fitted(f);
    Some((center, axis, bend))
}

/// The axis of the circle round a bar at one angle: from the way out to the way up, or the way back.
fn square(axis: &Frame, angle: f64, back: bool) -> Dir3 {
    let way = spoke(axis, angle + 0.5 * PI) * if back { 1.0 } else { -1.0 };
    Dir3::new(way).unwrap_or(axis.z())
}

/// The way into the face from a loop that runs with the angle: to the left of it, seen from outside.
fn leaves(t: &Turned, way: &Way, p: Point3) -> Vec3 {
    t.front(p).cross(way.forward(p))
}

impl Turned {
    /// Whether it looks away from the middle of its bar.
    pub(super) fn outward(&self) -> bool {
        matches!(self.meridian, Meridian::Arc { ccw: true, .. })
    }

    /// The middle of the bar at one angle and its radius; a cone has none.
    fn round_bar(&self, angle: f64) -> Option<(Point3, f64)> {
        let Meridian::Arc { circle, .. } = self.meridian else { return None };
        Some((crate::turned::lifted(&self.axis, circle.center, angle), circle.radius))
    }

    /// The tip that ends the face beyond a loop: a cone's own, or the pole of a ball on the loop's left.
    pub(super) fn end(&self, with: bool) -> Option<Point3> {
        let high = match self.meridian {
            Meridian::Line(l) => {
                if l.dir.x() == 0.0 {
                    return None;
                }
                l.origin.y - l.origin.x * l.dir.y() / l.dir.x()
            }
            Meridian::Arc { circle, ccw } => {
                self.ball()?;
                circle.center.y + if with == ccw { circle.radius } else { -circle.radius }
            }
        };
        Some(self.axis.to_world(Point3::new(0.0, 0.0, high)))
    }
}

/// The loops without the edges that a face has on both its sides. What is left may be two loops, or none.
fn unseamed(loops: &[Vec<Use>]) -> Vec<Vec<Use>> {
    let all: Vec<Use> = loops.iter().flatten().copied().collect();
    let (mut next, mut before) = (vec![0; all.len()], vec![0; all.len()]);
    let mut first = 0;
    for l in loops {
        for i in 0..l.len() {
            let to = first + (i + 1) % l.len();
            next[first + i] = to;
            before[to] = first + i;
        }
        first += l.len();
    }
    let mut seen: BTreeMap<usize, usize> = BTreeMap::new();
    let mut gone = vec![false; all.len()];
    for (i, u) in all.iter().enumerate() {
        let Some(j) = seen.insert(u.0, i).filter(|j| all[*j].1 != u.1) else { continue };
        (gone[i], gone[j]) = (true, true);
        // What came to one side of it goes on from the other.
        for (a, b) in [(before[i], next[j]), (before[j], next[i])] {
            next[a] = b;
            before[b] = a;
        }
    }
    let mut left = vec![];
    for i in 0..all.len() {
        let mut ring = vec![];
        let mut at = i;
        while !gone[at] {
            gone[at] = true;
            ring.push(all[at]);
            at = next[at];
        }
        if !ring.is_empty() {
            left.push(ring);
        }
    }
    left
}
