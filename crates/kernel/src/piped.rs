//! A flat region carried along a way in space, square to it all along: a handrail, a pipe, the bar of a gate, a spring. A line draws
//! it out, an arc turns it about its own axis, a helix lifts it besides, and where two lines meet in a corner both pieces end in the
//! plane that halves it. From each piece to the next the region turns no more than the way does, so it never winds about the way.

use crate::along::Uncarried;
use crate::carried::{Faulty, Ring, Round, Side, Stretch, Way, carried};
use crate::draft::{Bend, Cylinder, Rising, Surface, Turned};
use crate::oval::Turn;
use crate::sweep::Sweep;
use crate::turn::{meridian, surface};
use crate::turned::spoke;
use ludwig_math::area::{Span, loop_extent};
use ludwig_math::curve::{Arc3, Plane};
use ludwig_math::num::{cos, sin};
use ludwig_math::tol::Tol;
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir2, Dir3, Point2, Point3, Vec2, Vec3};
use std::f64::consts::{PI, TAU};

/// How a way in space goes on from where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Run {
    /// Straight to a point.
    Line(Point3),
    /// Round a centre to a point, counter-clockwise seen against `axis`.
    Arc { center: Point3, axis: Dir3, to: Point3 },
    /// Round the axis through `center` by `angle` in radians, counter-clockwise seen against it, and `climb` along it for each. It may go
    /// round many times.
    Helix { center: Point3, axis: Dir3, angle: f64, climb: f64 },
}

/// What a piece goes round. The frame's x points to where it starts, and `tilt` says how it climbs: so much round, so much up.
#[derive(Clone, Copy)]
struct Turning {
    axis: Frame,
    radius: f64,
    angle: f64,
    climb: f64,
    tilt: Dir2,
}

impl Turning {
    fn at(&self, angle: f64) -> Point3 {
        self.axis.origin + spoke(&self.axis, angle) * self.radius + self.axis.z() * (self.climb * angle)
    }

    fn way(&self, angle: f64) -> Option<Dir3> {
        let round = self.axis.z().vec().cross(spoke(&self.axis, angle));
        Dir3::new(round * self.tilt.x() + self.axis.z() * self.tilt.y())
    }

    /// The part of it from one angle on.
    fn part(&self, from: f64, angle: f64) -> Turning {
        let foot = self.axis.origin + self.axis.z() * (self.climb * from);
        Turning { axis: Frame::new(foot, self.axis.z(), Dir3::new(spoke(&self.axis, from))), angle, ..*self }
    }
}

/// A run: where it ends, its ways on at both ends, and what it goes round, if it is no line.
struct Course {
    to: Point3,
    ways: [Dir3; 2],
    round: Option<Turning>,
}

/// How the region lies: where its x and its y go.
#[derive(Clone, Copy)]
struct Laid {
    x: Vec3,
    y: Vec3,
}

impl Laid {
    /// Both, moved in the same way.
    fn each(self, by: impl Fn(Vec3) -> Vec3) -> Laid {
        Laid { x: by(self.x), y: by(self.y) }
    }

    /// Where so much of the region's plane goes.
    fn at(self, d: Vec2) -> Vec3 {
        self.x * d.x + self.y * d.y
    }

    /// How a direction in space looks to the region.
    fn seen(self, d: Vec3) -> Vec2 {
        Vec2::new(self.x.dot(d), self.y.dot(d))
    }
}

struct Joint {
    at: Point3,
    /// In a corner longer than 1, where the region lies in the plane that halves it.
    laid: Laid,
    on: Dir3,
    /// Whether the way goes on here as it came.
    smooth: bool,
}

struct Piece {
    round: Option<Turning>,
    /// Its ways on at both ends, and how the region lies square to the first.
    ways: [Dir3; 2],
    laid: Laid,
    /// The first of the caller's runs it is made of.
    number: usize,
}

struct Piped {
    joints: Vec<Joint>,
    pieces: Vec<Piece>,
    tol: Tol,
}

/// A direction turned about an axis.
fn turned(v: Vec3, axis: Dir3, angle: f64) -> Vec3 {
    let up = axis.vec() * v.dot(axis.vec());
    up + (v - up) * cos(angle) + axis.vec().cross(v) * sin(angle)
}

/// What lay square to the way `a`, once that has turned to `b` on the shortest way round.
fn brought(v: Vec3, [a, b]: [Dir3; 2]) -> Vec3 {
    v - (a.vec() + b.vec()) * (v.dot(b.vec()) / (1.0 + a.dot(b)))
}

/// How far the region reaches along a direction of its own plane, against it and with it, times that direction's length.
fn reach((points, spans): &Ring, d: Vec2) -> (f64, f64) {
    // Asked square to a direction that lies a quarter turn before it.
    let extent = Dir2::new(d).and_then(|way| loop_extent(points, spans, -way.perp()));
    let (low, high) = extent.unwrap_or((0.0, 0.0));
    (low * d.length(), high * d.length())
}

/// Carries the region inside `rings` along a way that starts at `from` and goes on by `runs`. Of the rings the first is the outline and
/// the others are holes. Seen along the way the region's x goes to the right and its y up, `up` as near as lies square to where it
/// starts. A corner between two lines is sharp; an arc or a helix has to go on from what is before it as that came. Each side makes a face
/// for each piece, [`Source::Along`](crate::Source::Along), by the number of the run: a helix has one for every third of a turn or part of one, and so has an arc of more than half a turn.
pub fn piped(
    rings: &[Vec<(Point2, Span)>],
    from: Point3,
    runs: &[Run],
    up: Dir3,
    tol: Tol,
) -> Result<Sweep, Uncarried> {
    let rings: Vec<Ring> = rings.iter().map(|r| r.iter().copied().unzip()).collect();
    let none = (vec![], vec![]);
    let way = Piped::new(from, runs, up, rings.first().unwrap_or(&none), tol)?;
    carried(&way, &rings, tol).map_err(|why| way.told(why))
}

/// Each run as it goes on from the one before.
fn courses(from: Point3, runs: &[Run], tol: Tol) -> Result<Vec<Course>, Uncarried> {
    if runs.is_empty() {
        return Err(Uncarried::Short { piece: 0 });
    }
    let mut at = from;
    let course = |(piece, run): (usize, &Run)| {
        let made = Course::new(at, run, piece, tol)?;
        at = made.to;
        Ok(made)
    };
    runs.iter().enumerate().map(course).collect()
}

impl Course {
    fn new(from: Point3, run: &Run, piece: usize, tol: Tol) -> Result<Course, Uncarried> {
        let short = Uncarried::Short { piece };
        // About the middle of the circle itself, wherever on its axis the centre was given.
        let level = |center: Point3, axis: Dir3| center + axis * (from - center).dot(axis.vec());
        let round = match *run {
            Run::Line(to) | Run::Arc { to, .. } if from.distance(to) <= tol.mm() => return Err(short),
            Run::Line(to) => {
                let way = Dir3::new(to - from).ok_or(short)?;
                return Ok(Course { to, ways: [way, way], round: None });
            }
            Run::Arc { center, axis, to } => {
                let arc = Arc3::between(level(center, axis), axis, from, to).ok_or(short.clone())?;
                if arc.ends()[1].distance(to) > tol.mm() {
                    return Err(Uncarried::Aside { piece });
                }
                let (axis, radius) = (arc.circle.frame, arc.circle.radius);
                Turning { axis, radius, angle: arc.sweep, climb: 0.0, tilt: Dir2::X }
            }
            Run::Helix { center, axis, angle, climb } => {
                let foot = level(center, axis);
                let out = from - foot;
                let tilt = Dir2::new(Vec2::new(out.length(), climb)).filter(|_| out.length() > tol.mm());
                let tilt =
                    tilt.filter(|_| angle.is_finite() && angle * out.length() > tol.mm()).ok_or(short.clone())?;
                Turning { axis: Frame::new(foot, axis, Dir3::new(out)), radius: out.length(), angle, climb, tilt }
            }
        };
        let to = if let Run::Arc { to, .. } = *run { to } else { round.at(round.angle) };
        let [a, b] = [0.0, round.angle].map(|angle| round.way(angle));
        Ok(Course { to, ways: [a.ok_or(short.clone())?, b.ok_or(short)?], round: Some(round) })
    }
}

impl Piped {
    fn new(from: Point3, runs: &[Run], up: Dir3, outline: &Ring, tol: Tol) -> Result<Piped, Uncarried> {
        let courses = courses(from, runs, tol)?;
        let sides = [Dir2::X, Dir2::Y].map(|d| reach(outline, d.vec()));
        let far = sides.iter().map(|(low, high)| low.abs().max(high.abs())).fold(1.0, f64::max);
        let first = courses[0].ways[0];
        let frame = Frame::new(from, first, Some(up));
        // Right of the way, seen along it, is what its right-handed frame has for y.
        let mut laid = Laid { x: frame.y().vec(), y: frame.x().vec() };
        let (mut joints, mut pieces) = (vec![Joint { at: from, laid, on: first, smooth: true }], Vec::<Piece>::new());
        for (number, Course { to, ways, round }) in courses.iter().enumerate() {
            if let Some(last) = pieces.last_mut() {
                let (came, corner) = (last.ways[1], number);
                let on = Dir3::new(came.vec() + ways[0].vec()).filter(|_| came.dot(ways[0]) > -1.0 + 1e-9);
                let on = on.ok_or(Uncarried::Back { corner })?;
                // Half the turn moves the region's farthest point off the plane square to the way by this much.
                let smooth = came.vec().cross(on.vec()).length() * far <= tol.mm();
                if !smooth && (round.is_some() || last.round.is_some()) {
                    return Err(Uncarried::Bent { corner });
                }
                let joint = joints.last_mut().expect("a piece has its joints");
                if smooth && round.is_none() && last.round.is_none() {
                    // Lines that go on straight are one.
                    joint.at = *to;
                    continue;
                }
                let halved = laid.each(|v| v - came.vec() * (v.dot(on.vec()) / came.dot(on)));
                (joint.on, joint.smooth, joint.laid) = (on, smooth, if smooth { laid } else { halved });
                laid = laid.each(|v| brought(v, [came, ways[0]]));
            }
            let Some(round) = round else {
                pieces.push(Piece { round: None, ways: *ways, laid, number });
                joints.push(Joint { at: *to, laid, on: ways[1], smooth: true });
                continue;
            };
            // A third of a turn at the most where it climbs or goes more than half round: so far each piece keeps to its own side of the
            // plane it starts in.
            let whole = round.climb == 0.0 && round.angle <= PI + 1e-9;
            let parts = if whole { 1.0 } else { (round.angle / (TAU / 3.0) - 1e-9).ceil().max(1.0) };
            let (start, part) = (laid, round.angle / parts);
            for k in 0..parts as usize {
                let ends = [k as f64 * part, (k + 1) as f64 * part];
                let own = ends.map(|angle| round.way(angle).unwrap_or(ways[1]));
                pieces.push(Piece { round: Some(round.part(ends[0], part)), ways: own, laid, number });
                laid = start.each(|v| turned(v, round.axis.z(), ends[1]));
                let (at, on) = if k + 1 == parts as usize { (*to, ways[1]) } else { (round.at(ends[1]), own[1]) };
                joints.push(Joint { at, laid, on, smooth: true });
            }
        }
        let way = Piped { joints, pieces, tol };
        way.fits(outline)?;
        Ok(way)
    }

    /// The region must clear the middle of each arc, and each line be longer than its corners take from it.
    fn fits(&self, outline: &Ring) -> Result<(), Uncarried> {
        for (k, p) in self.pieces.iter().enumerate() {
            let [a, b] = [&self.joints[k], &self.joints[k + 1]];
            let piece = p.number;
            if let Some(Turning { axis, radius, .. }) = p.round {
                if radius + reach(outline, p.laid.seen(axis.x().vec())).0 <= self.tol.mm() {
                    return Err(Uncarried::Wide { piece, radius });
                }
                continue;
            }
            let way = p.ways[0].vec();
            let grows = b.laid.seen(way) - a.laid.seen(way);
            if (b.at - a.at).dot(way) + reach(outline, grows).0 <= self.tol.mm() {
                return Err(Uncarried::Cut { piece });
            }
        }
        Ok(())
    }

    /// Two pieces that meet elsewhere than where they join are named, and a coil that meets itself.
    fn told(&self, why: Faulty) -> Uncarried {
        let piece = |[from, _]: [usize; 2]| from.min(self.pieces.len() - 1);
        let crossed = why.spots.iter().flatten().find_map(|&[a, b]| {
            let apart = a[1] < b[0] || b[1] < a[0];
            let [one, two] = [piece(a.min(b)), piece(a.max(b))].map(|k| self.pieces[k].number);
            // Within one piece it is the outline itself that is unsound.
            (apart && piece(a) != piece(b)).then_some(if one == two {
                Uncarried::Crowded { piece: one }
            } else {
                Uncarried::Crosses { pieces: [one, two] }
            })
        });
        crossed.unwrap_or(Uncarried::Unsound(why.faults))
    }

    /// A point of the region in the half plane out of the axis a piece goes round, which leans as the piece climbs.
    fn half(p: &Piece, round: &Turning, q: Point2) -> Point2 {
        let (axis, tilt, out) = (&round.axis, round.tilt, p.laid.at(q.to_vec()));
        let up = axis.z() * tilt.x() - axis.y() * tilt.y();
        Point2::new(round.radius + out.dot(axis.x().vec()), out.dot(up))
    }

    /// The cylinder a round span makes along a line.
    fn cylinder(&self, piece: usize, center: Point2, radius: f64, hollow: bool) -> Cylinder {
        let p = &self.pieces[piece];
        let axis = Frame::new(self.joints[piece].at + p.laid.at(center.to_vec()), p.ways[0], Dir3::new(p.laid.y));
        Cylinder { axis, radius, hollow }
    }
}

impl Way for Piped {
    fn joints(&self) -> usize {
        self.joints.len()
    }

    fn stretches(&self) -> Vec<Stretch> {
        self.pieces.iter().enumerate().map(|(k, p)| Stretch { from: k, to: k + 1, name: p.number }).collect()
    }

    fn closed(&self) -> bool {
        false
    }

    fn at(&self, joint: usize, p: Point2) -> Point3 {
        let j = &self.joints[joint];
        j.at + j.laid.at(p.to_vec())
    }

    fn bow(&self, joint: usize, center: Point2, ccw: bool, radius: f64) -> Round {
        let j = &self.joints[joint];
        // Seen along the way the region's x goes to the right.
        let axis = if ccw { -j.on } else { j.on };
        let round = Round { center: self.at(joint, center), axis, bend: Bend::Circle };
        if j.smooth {
            return round;
        }
        let made = self.cylinder(joint, center, radius, false);
        let cut = Turn::cut(&made, &Plane::new(j.at, axis));
        cut.map_or(round, |t| Round { center: t.center, axis: t.axis, bend: t.bend })
    }

    fn bend(&self, stretch: usize, q: Point2) -> Option<Round> {
        let p = &self.pieces[stretch];
        let Turning { axis, climb, tilt, .. } = p.round?;
        let center = axis.origin + axis.z() * (Self::half(p, &p.round?, q).y * tilt.x());
        let bend = if climb == 0.0 { Bend::Circle } else { Bend::Helix { climb } };
        Some(Round { center, axis: axis.z(), bend })
    }

    fn surface(&self, stretch: usize, side: Side) -> Surface {
        let p = &self.pieces[stretch];
        if let Some(round) = &p.round {
            let Turning { axis, angle, climb, tilt, .. } = *round;
            let ends = [side.a, side.b].map(|q| Self::half(p, round, q));
            let span = match side.span {
                Span::Arc { center, ccw } => Span::Arc { center: Self::half(p, round, center), ccw },
                other => other,
            };
            if climb != 0.0 {
                // The meridian stands where the middle of the piece is.
                let of =
                    Turned { axis: round.part(0.5 * angle, 0.0).axis, meridian: meridian(ends, (span, side.forward)) };
                return Surface::Rising(Rising { of, climb, tilt });
            }
            let [a, b] = ends;
            if matches!(span, Span::Line) && (b.y - a.y).abs() <= self.tol.mm() {
                let normal = if b.x < a.x { axis.z() } else { -axis.z() };
                return Surface::Plane(Plane::new(axis.origin + axis.z() * a.y, normal));
            }
            return surface(axis, ends, (span, side.forward), self.tol);
        }
        match side.span {
            Span::Arc { center, ccw } => {
                Surface::Cylinder(self.cylinder(stretch, center, center.distance(side.first()), ccw != side.forward))
            }
            _ => {
                let rise = p.laid.at(side.b - side.a);
                // A span of no length has no side; any plane serves until the checks name its two vertices.
                let normal = Dir3::new(p.ways[0].vec().cross(rise)).unwrap_or(Dir3::Z);
                Surface::Plane(Plane::new(self.at(stretch, side.a), normal))
            }
        }
    }

    fn cap(&self, joint: usize) -> Plane {
        let j = &self.joints[joint];
        Plane::new(j.at, j.on)
    }
}
