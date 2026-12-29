//! A flat region carried along a flat path of lines and arcs: the body, and what each of its faces was made from. The region
//! stands upright on the path and square to it. A line draws it out, an arc turns it, and where two lines meet in a corner
//! both pieces end in the plane that halves it. The path may climb: each upright slice of the region then only moves up, so a
//! line leans what it draws out, and an arc winds it.

use crate::carried::{Ring, Round, Side, Stretch, Way, Whole, area, carried};
use crate::draft::{Bend, Cylinder, Meridian, Rising, Surface, Turned};
use crate::fault::Fault;
use crate::oval::Turn;
use crate::sweep::Sweep;
use ludwig_math::area::{Span, arc_sweep, loop_extent};
use ludwig_math::curve::{Circle2, Line2, Plane};
use ludwig_math::num::{cos, sin};
use ludwig_math::tol::Tol;
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir2, Dir3, Point2, Point3, Vec2};
use std::f64::consts::PI;
use std::fmt;

/// Why a region cannot be carried along a path. A piece is a span of the path and a corner one of its points, in the caller's
/// own numbers.
#[derive(Clone, Debug, PartialEq)]
pub enum Uncarried {
    /// A piece of the path has no length, or there is none.
    Short { piece: usize },
    /// The path has a corner at an arc: the two pieces would meet in no plane.
    Bent { corner: usize },
    /// The path turns back on itself.
    Back { corner: usize },
    /// The region reaches the middle of an arc of the path.
    Wide { piece: usize, radius: f64 },
    /// The region reaches past a line's ends, which its corners cut to nothing.
    Cut { piece: usize },
    /// Not a height for each point of the path, and one for its end when it is open.
    Heights { wants: usize },
    /// The path climbs at a corner, where the two pieces would lie at different heights beside it.
    Climbs { corner: usize },
    /// The region has an arc and the piece is a line that climbs: that makes a cylinder that is not round.
    Oval { piece: usize },
    /// The end of an arc of a way in space is not on its circle.
    Aside { piece: usize },
    /// One turn of a coil meets the next, or comes nearer than what is no distance.
    Crowded { piece: usize },
    /// These two pieces of a way in space meet, or come nearer than what is no distance.
    Crosses { pieces: [usize; 2] },
    /// What it makes is no solid.
    Unsound(Vec<Fault>),
}

impl fmt::Display for Uncarried {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Uncarried::Short { piece } => write!(f, "piece {} of the path has no length", piece + 1),
            Uncarried::Bent { corner } => {
                write!(f, "the path has a corner at an arc, at its point {}: only lines meet in one", corner + 1)
            }
            Uncarried::Back { corner } => write!(f, "the path turns back on itself at its point {}", corner + 1),
            Uncarried::Wide { piece, radius } => {
                let whole = radius.round() as i64;
                write!(f, "the outline reaches the middle of the path's piece {}, an arc of radius {whole}", piece + 1)
            }
            Uncarried::Cut { piece } => {
                write!(f, "piece {} of the path is too short for its corners at this width", piece + 1)
            }
            Uncarried::Heights { wants } => write!(f, "the path wants {wants} heights, one for each of its points"),
            Uncarried::Climbs { corner } => {
                let point = corner + 1;
                write!(
                    f,
                    "the path climbs at its corner, at its point {point}: round it, or let the path lie level there"
                )
            }
            Uncarried::Oval { piece } => {
                write!(
                    f,
                    "the outline has an arc, which cannot go along piece {} of the path, a line that climbs",
                    piece + 1
                )
            }
            Uncarried::Aside { piece } => {
                write!(f, "piece {} of the path is an arc whose ends are not as far from its middle", piece + 1)
            }
            Uncarried::Crowded { piece } => {
                write!(f, "piece {} of the path winds so close that one turn meets the next", piece + 1)
            }
            Uncarried::Crosses { pieces: [a, b] } => {
                let (a, b) = (a + 1, b + 1);
                write!(f, "pieces {a} and {b} of the path meet: it crosses itself, or comes too near")
            }
            Uncarried::Unsound(faults) => {
                let all: Vec<String> = faults.iter().map(ToString::to_string).collect();
                write!(f, "{}", all.join("; "))
            }
        }
    }
}

impl std::error::Error for Uncarried {}

/// Where two pieces of the path join, or where it starts or ends. The region's x goes out along `across`, longer than 1 in a
/// corner, and its y straight up.
#[derive(Clone, Copy)]
struct Joint {
    at: Point2,
    /// How high over the frame's plane.
    up: f64,
    across: Vec2,
    /// The way on, square to the plane the region lies in here.
    on: Dir2,
    /// Whether the path goes on here the way it came.
    smooth: bool,
}

/// A piece of the path from joint `from` to joint `to`, and its number at the caller's.
struct Piece {
    from: usize,
    to: usize,
    span: Span,
    /// Its ways on at both ends.
    ways: [Dir2; 2],
    /// How much it climbs on its way: a line for each mm of its plan, an arc for each radian.
    climb: f64,
    /// The first of the path's spans it is made of.
    number: usize,
    /// What its faces are called by: `number`, but the first of two parts of an arc comes after the last span.
    name: usize,
}

struct Carrying<'a> {
    frame: &'a Frame,
    tol: Tol,
    joints: Vec<Joint>,
    pieces: Vec<Piece>,
    closed: bool,
    /// Whether it lies level all along.
    flat: bool,
    /// Whether a closed path goes round counter-clockwise.
    ccw: bool,
}

fn right(way: Dir2) -> Vec2 {
    -way.perp().vec()
}

/// Which way a span goes on at a point of it.
fn way(span: &Span, [a, b]: [Point2; 2], at: Point2) -> Option<Dir2> {
    match *span {
        Span::Line => Dir2::new(b - a),
        Span::Arc { center, ccw } => Dir2::new(at - center).map(|out| if ccw { out.perp() } else { -out.perp() }),
        Span::Free { .. } => unreachable!("a path has lines and arcs"),
    }
}

/// Carries the region inside `rings` along `path`: its points, each with how it goes on from there, then `end`, or back to the
/// first point where there is none. The path lies in the frame's x and y. Of the rings, the first the outline and the others
/// holes, x is how far to the right of the path as it runs and y how far over its plane. Flat sides that lie level go on
/// round corners and bends as one face; every other side makes one for each piece of the path.
pub fn along(
    rings: &[Vec<(Point2, Span)>],
    path: &[(Point2, Span)],
    end: Option<Point2>,
    frame: &Frame,
    tol: Tol,
) -> Result<Sweep, Uncarried> {
    climb(rings, path, end, &vec![0.0; path.len() + usize::from(end.is_some())], frame, tol)
}

/// Carries the region as [`along()`] does while the path climbs: `heights` says how high over the frame's plane each of its points lies,
/// then its end, and it climbs evenly from one to the next. The region stays upright, so each upright slice of it only moves up. A corner
/// has to lie level, and an arc of the region goes along lines that do. Where any of the path climbs every side makes a face for each piece
/// of it. An arc that climbs past half round is two pieces: the first is numbered after the last of the path, so the others stay as they are.
pub fn climb(
    rings: &[Vec<(Point2, Span)>],
    path: &[(Point2, Span)],
    end: Option<Point2>,
    heights: &[f64],
    frame: &Frame,
    tol: Tol,
) -> Result<Sweep, Uncarried> {
    let wants = path.len() + usize::from(end.is_some());
    if heights.len() != wants {
        return Err(Uncarried::Heights { wants });
    }
    let rings: Vec<Ring> = rings.iter().map(|r| r.iter().copied().unzip()).collect();
    // How far it reaches across the path: square to the way straight down.
    let reach = rings.first().and_then(|(points, spans)| loop_extent(points, spans, -Dir2::Y)).unwrap_or((0.0, 0.0));
    let (joints, pieces) = joints(path, end, heights, reach, tol)?;
    if rings.iter().any(|(_, spans)| spans.iter().any(|s| matches!(s, Span::Arc { .. })))
        && let Some(p) = pieces.iter().find(|p| p.climb != 0.0 && matches!(p.span, Span::Line))
    {
        return Err(Uncarried::Oval { piece: p.number });
    }
    let flat = pieces.iter().all(|p| p.climb == 0.0);
    let (points, spans): Ring = path.iter().copied().unzip();
    let ccw = end.is_none() && area(&points, &spans) > 0.0;
    let way = Carrying { frame, tol, joints, pieces, closed: end.is_none(), flat, ccw };
    carried(&way, &rings, tol).map_err(|why| Uncarried::Unsound(why.faults))
}

/// Directions at the ends and the rise per millimetre of line or radian of arc.
fn travel(piece: usize, span: &Span, ends: [Point2; 2], rise: f64, tol: Tol) -> Result<([Dir2; 2], f64), Uncarried> {
    let long = ends[0].distance(ends[1]) > tol.mm();
    let both = ends.map(|p| way(span, ends, p));
    let [Some(a), Some(b)] = both else { return Err(Uncarried::Short { piece }) };
    if !long {
        return Err(Uncarried::Short { piece });
    }
    let run = match *span {
        Span::Arc { center, ccw } => arc_sweep(ends[0], ends[1], center, ccw).abs(),
        _ => ends[0].distance(ends[1]),
    };
    Ok(([a, b], rise / run))
}

/// Both sides of the region must clear the centre of a bend and the mitres at the ends of a line.
fn fits(
    piece: usize,
    span: Span,
    [a, b]: [Joint; 2],
    start: Dir2,
    (low, high): (f64, f64),
    tol: Tol,
) -> Result<(), Uncarried> {
    for x in [low, high] {
        match span {
            Span::Arc { center, ccw } => {
                let radius = center.distance(a.at);
                if radius + if ccw { x } else { -x } <= tol.mm() {
                    return Err(Uncarried::Wide { piece, radius });
                }
            }
            _ if (b.at + b.across * x - (a.at + a.across * x)).dot(start.vec()) <= tol.mm() => {
                return Err(Uncarried::Cut { piece });
            }
            _ => {}
        }
    }
    Ok(())
}

/// Intermediate joints of a rising arc and the run of the whole piece.
fn stops(span: Span, a: Joint, b: Joint) -> (Vec<Joint>, f64) {
    // What rises goes half round at the most, so that no face meets itself.
    match span {
        Span::Arc { center, ccw } => {
            let sweep = arc_sweep(a.at, b.at, center, ccw);
            let parts = if a.up == b.up { 1.0 } else { (sweep.abs() / PI - 1e-9).ceil().max(1.0) };
            let stop = |k: usize| {
                let share = k as f64 / parts;
                let (out, angle) = (a.at - center, sweep * share);
                let at = center + out * cos(angle) + out.perp() * sin(angle);
                let on = way(&span, [a.at, b.at], at).expect("an arc has a radius");
                Joint { at, up: a.up + (b.up - a.up) * share, across: right(on), on, smooth: true }
            };
            ((1..parts as usize).map(stop).collect(), sweep.abs())
        }
        _ => (vec![], a.at.distance(b.at)),
    }
}

/// The path's joints and pieces for a region that reaches from `low` to `high` across it. Lines that go on straight are one piece.
fn joints(
    path: &[(Point2, Span)],
    end: Option<Point2>,
    heights: &[f64],
    (low, high): (f64, f64),
    tol: Tol,
) -> Result<(Vec<Joint>, Vec<Piece>), Uncarried> {
    let n = path.len();
    let point = |i: usize| if i == n { end.unwrap_or(path[0].0) } else { path[i].0 };
    if n == 0 {
        return Err(Uncarried::Short { piece: 0 });
    }
    // A closed path ends as high as it starts.
    let height = |i: usize| if i == n && end.is_none() { heights[0] } else { heights[i] };
    let (mut ways, mut climbs) = (vec![], vec![]);
    for (piece, (from, span)) in path.iter().enumerate() {
        let ends = [*from, point(piece + 1)];
        let rise = height(piece + 1) - height(piece);
        let (both, climb) = travel(piece, span, ends, rise, tol)?;
        ways.push(both);
        climbs.push(climb);
    }
    let far = low.abs().max(high.abs()).max(1.0);
    // The joint at the path's point `i`, between the pieces before and after it.
    let joint = |i: usize| -> Result<Joint, Uncarried> {
        let (before, after) = match end {
            Some(_) if i == 0 => (0, 0),
            Some(_) if i == n => (n - 1, n - 1),
            _ => ((i + n - 1) % n, i),
        };
        let (from, to) = if before == after && end.is_some() {
            let way = ways[before][usize::from(i > 0)];
            (way, way)
        } else {
            (ways[before][1], ways[after][0])
        };
        let on = Dir2::new(from.vec() + to.vec()).filter(|_| from.dot(to) > -1.0 + 1e-9);
        let on = on.ok_or(Uncarried::Back { corner: i })?;
        // Half the turn moves the region's farthest point off the plane square to the path by this much.
        let half = from.vec().cross(on.vec()).abs();
        let smooth = half * far <= tol.mm();
        let lines = [before, after].iter().all(|k| matches!(path[*k].1, Span::Line));
        if !smooth && !lines {
            return Err(Uncarried::Bent { corner: i });
        }
        // So far beside the corner the two pieces go on past it, or end before it, each at its own slope.
        let past = far * half / from.dot(on);
        if !smooth && past * climbs[before].abs().max(climbs[after].abs()) > tol.mm() {
            return Err(Uncarried::Climbs { corner: i });
        }
        let across = if smooth { right(on) } else { right(on) * (1.0 / from.dot(on)) };
        Ok(Joint { at: point(i), up: height(i), across, on, smooth })
    };
    let all: Vec<Joint> = (0..if end.is_some() { n + 1 } else { n }).map(joint).collect::<Result<_, _>>()?;
    let line = |i: usize| matches!(path[i % n].1, Span::Line);
    let dropped = |i: usize| {
        let inner = end.is_none() || i > 0 && i < n;
        let before = (i + n - 1) % n;
        // Two slopes are one when neither line leaves the other's by more than what is no distance.
        let long = point(before).distance(point(before + 1)).max(point(i % n).distance(point(i % n + 1)));
        let even = || (climbs[before] - climbs[i % n]).abs() * long <= tol.mm();
        inner && all[i % all.len()].smooth && line(before) && line(i) && even()
    };
    let kept: Vec<usize> = (0..all.len()).filter(|i| !dropped(*i)).collect();
    let (mut joints, mut pieces): (Vec<Joint>, Vec<Piece>) = (vec![], vec![]);
    // The next name for a part of an arc: its last part keeps the arc's own.
    let mut more = n;
    for (from, i) in kept.iter().copied().enumerate() {
        if end.is_some() && from + 1 == kept.len() {
            joints.push(all[i]);
            break;
        }
        let to = (from + 1) % kept.len();
        // The last of the path's spans that this piece is made of.
        let last = (kept[to] + n - 1) % n;
        let [a, b] = [i, kept[to]].map(|k| all[k]);
        let span = path[i].1;
        fits(i, span, [a, b], ways[i][0], (low, high), tol)?;
        let (stops, run) = stops(span, a, b);
        let climb = (b.up - a.up) / run;
        let mut on = ways[i][0];
        joints.push(a);
        for stop in stops {
            let (from, ways) = (joints.len() - 1, [on, stop.on]);
            pieces.push(Piece { from, to: from + 1, span, ways, climb, number: i, name: more });
            (on, more) = (stop.on, more + 1);
            joints.push(stop);
        }
        let from = joints.len() - 1;
        pieces.push(Piece { from, to: from + 1, span, ways: [on, ways[last][1]], climb, number: i, name: i });
    }
    if end.is_none() {
        pieces.last_mut().expect("a path has pieces").to = 0;
    }
    Ok((joints, pieces))
}

impl Carrying<'_> {
    fn space(&self, d: Dir2) -> Dir3 {
        Dir3::new(self.frame.x() * d.x() + self.frame.y() * d.y()).expect("a way in a plane")
    }

    /// The cylinder a round span makes along a line of the path.
    fn cylinder(&self, piece: &Piece, center: Point2, radius: f64, hollow: bool) -> Cylinder {
        let way = self.space(piece.ways[0]);
        let foot = self.joints[piece.from].at + right(piece.ways[0]) * center.x;
        let axis = Frame::new(
            self.frame.at_uv(foot) + self.frame.z() * (center.y + self.joints[piece.from].up),
            way,
            Some(self.frame.z()),
        );
        Cylinder { axis, radius, hollow }
    }

    /// Whether a side lies level across the path.
    fn level(&self, side: Side) -> bool {
        matches!(side.span, Span::Line) && (side.a.y - side.b.y).abs() <= self.tol.mm()
    }

    /// The surface a side makes along an arc that climbs, by the one it makes along the arc without: what stands upright stays a
    /// cylinder, and any other has its middle where the piece has.
    fn wound(&self, still: Surface, p: &Piece) -> Surface {
        let (Surface::Turned(mut of), Span::Arc { center, ccw }) = (still, p.span) else { return still };
        if p.climb == 0.0 {
            return still;
        }
        let [a, b] = [p.from, p.to].map(|j| self.joints[j]);
        let foot = self.frame.at_uv(center) + self.frame.z() * (0.5 * (a.up + b.up));
        let half = 0.5 * arc_sweep(a.at, b.at, center, ccw);
        let out = a.at - center;
        let middle = Dir2::new(out * cos(half) + out.perp() * sin(half)).map(|d| self.space(d));
        of.axis = Frame::new(foot, self.frame.z(), middle);
        Surface::Rising(Rising { of, climb: if ccw { p.climb } else { -p.climb }, tilt: Dir2::X })
    }

    /// The surface a side makes round the middle of an arc of the path.
    fn turned(&self, side: Side, (center, ccw, from): (Point2, bool, usize)) -> Surface {
        let radius = center.distance(self.joints[from].at);
        let half = |p: Point2| Point2::new(radius + if ccw { p.x } else { -p.x }, p.y);
        let out = Dir2::new(self.joints[from].at - center).map(|d| self.space(d));
        let axis = Frame::new(self.frame.at_uv(center) + self.frame.z() * self.joints[from].up, self.frame.z(), out);
        // Inside out the region is its own mirror image, and goes round it the other way.
        let [a, b] = if ccw { [side.a, side.b] } else { [side.b, side.a] }.map(half);
        match side.span {
            Span::Arc { center, ccw: round } => {
                let circle = Circle2 { center: half(center), radius: center.distance(side.first()) };
                Surface::Turned(Turned { axis, meridian: Meridian::Arc { circle, ccw: round == side.forward } })
            }
            _ if (b.x - a.x).abs() <= self.tol.mm() => {
                Surface::Cylinder(Cylinder { axis, radius: a.x, hollow: b.y < a.y })
            }
            _ => {
                let line = Line2::through(a, b).unwrap_or(Line2 { origin: a, dir: Dir2::Y });
                Surface::Turned(Turned { axis, meridian: Meridian::Line(line) })
            }
        }
    }
}

impl Way for Carrying<'_> {
    fn joints(&self) -> usize {
        self.joints.len()
    }

    fn stretches(&self) -> Vec<Stretch> {
        self.pieces.iter().map(|p| Stretch { from: p.from, to: p.to, name: p.name }).collect()
    }

    fn closed(&self) -> bool {
        self.closed
    }

    fn at(&self, joint: usize, p: Point2) -> Point3 {
        let j = self.joints[joint];
        self.frame.at_uv(j.at + j.across * p.x) + self.frame.z() * (p.y + j.up)
    }

    /// A part of its circle, or in a corner of an ellipse.
    fn bow(&self, joint: usize, center: Point2, ccw: bool, radius: f64) -> Round {
        let j = self.joints[joint];
        // Seen from behind the region's x goes to the right.
        let way = self.space(j.on);
        let axis = if ccw { -way } else { way };
        let round = Round { center: self.at(joint, center), axis, bend: Bend::Circle };
        if j.smooth {
            return round;
        }
        let piece = self.pieces.iter().find(|p| p.from == joint).expect("a corner lies between two pieces");
        let made = self.cylinder(piece, center, radius, false);
        let cut = Turn::cut(&made, &Plane::new(self.frame.at_uv(j.at), axis));
        cut.map_or(round, |t| Round { center: t.center, axis: t.axis, bend: t.bend })
    }

    /// Round the middle of an arc.
    fn bend(&self, stretch: usize, point: Point2) -> Option<Round> {
        let p = &self.pieces[stretch];
        let Span::Arc { center, ccw } = p.span else { return None };
        let up = self.frame.z();
        let center = self.frame.at_uv(center) + up * (point.y + self.joints[p.from].up);
        // Seen against its axis it always goes round to the left, so to the right it goes down that axis.
        let (axis, climb) = if ccw { (up, p.climb) } else { (-up, -p.climb) };
        let bend = if climb == 0.0 { Bend::Circle } else { Bend::Helix { climb } };
        Some(Round { center, axis, bend })
    }

    fn surface(&self, stretch: usize, side: Side) -> Surface {
        let p = &self.pieces[stretch];
        // Level across and along it is flat, round an arc too.
        let flat = p.climb == 0.0 && self.level(side);
        match (p.span, side.span) {
            (Span::Arc { center, ccw }, _) if !flat => self.wound(self.turned(side, (center, ccw, p.from)), p),
            (_, Span::Arc { center, ccw }) => {
                let radius = center.distance(side.first());
                Surface::Cylinder(self.cylinder(p, center, radius, ccw != side.forward))
            }
            _ => {
                let up = side.b - side.a;
                let along = self.space(p.ways[0]).vec() + self.frame.z() * p.climb;
                let rise = self.frame.z() * up.y + self.space(p.ways[0].perp()) * -up.x;
                // A span of no length has no side; any plane serves until the checks name its two vertices.
                let normal = Dir3::new(along.cross(rise)).unwrap_or(self.frame.z());
                Surface::Plane(Plane::new(self.at(p.from, side.a), normal))
            }
        }
    }

    /// A side that lies level goes on round corners and bends.
    fn whole(&self, side: Side) -> Option<Whole> {
        let up = side.b.x < side.a.x;
        let normal = if up { self.frame.z() } else { -self.frame.z() };
        let plane = Plane::new(self.frame.origin + self.frame.z() * side.a.y, normal);
        // The outline is the one that goes round counter-clockwise, seen from outside.
        (self.flat && self.level(side)).then_some(Whole { plane, onward: self.ccw == up })
    }

    fn cap(&self, joint: usize) -> Plane {
        let j = self.joints[joint];
        Plane::new(self.frame.at_uv(j.at), self.space(j.on))
    }
}
