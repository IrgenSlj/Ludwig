//! One end of solids pulled out or in: what lies beyond their middle goes, what runs through it gets longer or shorter. A hole
//! and another solid that shapes one go whole or stay, so they keep their size, unless one runs out at the end that goes.

use super::change::{Change, Going, Planned, Which, changed, going, inside, lines, picks, placed};
use super::places::{Axes, framed, seen_from};
use super::sized::{Figure, straight};
use super::{Carry, Fault, Taken, carry_on, free, places, whole};
use crate::extrude;
use crate::refs::TOL;
use crate::sizes::{By, Flat, Pulled};
use crate::transform::Operation;
use ludwig_book::edit::Edit;
use ludwig_book::extent;
use ludwig_book::frame::Frame;
use ludwig_book::loft::{Loft, Top};
use ludwig_book::model::{ItemId, Part};
use ludwig_book::outline;
use ludwig_book::part::{Definition, Half, How, axis};
use ludwig_book::pipe::Leg;
use ludwig_book::places::{PartPlace, PlaceId, Pose};
use ludwig_math::angle;
use ludwig_math::area::polygon_area;
use ludwig_math::curve::Line2;
use ludwig_plane::hit::{Hit, hits, line_hits};
use ludwig_plane::nest::{self, Outline};
use ludwig_plane::path::Path;
use ludwig_plane::place::Motion;
use ludwig_sketchbook::tool::{Cx, Edge};
use ludwig_sketchbook::{Dir2, Point2, Point3, Vec2, Vec3};

/// How far off a direction another may be that is the same, by its sine.
const LEVEL: f64 = 1e-10;

const NOTHING: &str = "that changes nothing";
const SKEW: &str = "it stands at an angle to that: pull it along its figure or square to it";
const ROUND: &str = "it is turned about an axis: it gets longer along that axis alone";
const ROOFED: &str = "its height follows from its slopes: change those";
const SWEPT: &str = "it runs along a path: pull it along its figure";
const COILED: &str = "it winds round an axis: scale it, or change its turns";
const CORNERS: &str = "no corner of it lies at that end: scale it";
const WHOLE: &str = "no corner of it lies at the other end: scale it, or move it";
const FOLDED: &str = "its outline would fold over, or run into a hole";
const SPLIT: &str = "a line splits it at that end: move that line";
const THROUGH: &str = "it would be pulled through its other end";
const SIDES: &str = "its places lie on both sides of the middle: pick one of them";

/// A pull in the model: what lies beyond a plane goes.
#[derive(Clone, Copy)]
pub(super) struct Pull {
    /// Towards the end that goes, 1 mm long.
    way: Vec3,
    /// How far that way the plane is from the zero of the model, and how far the solids reach.
    from: f64,
    end: f64,
    by: Vec3,
}

/// How a solid lies to a pull.
#[derive(Clone, Copy, PartialEq)]
enum Lies {
    Before,
    Through,
    Beyond,
}

impl Pull {
    /// From one place to another by the figure in hand, each so high over it. It goes along the figure or square to it, whichever
    /// is more; and it is the end that goes on whose side of the middle it starts, or the one ahead of it.
    fn of(cx: &Cx, taken: &[Taken], figure: &Frame, [from, to]: [Point3; 2]) -> Result<Self, Fault> {
        let Frame::Plane { u, v, .. } = *figure else { return Err(Fault::Outside) };
        let (up, by) = (u.cross(v), to - from);
        let high = up * by.dot(up);
        let by = if high.length() > (by - high).length() { high } else { by - high };
        if by.length() <= TOL.mm() {
            return Err(Fault::Figure(NOTHING));
        }
        let ahead = by * (1.0 / by.length());
        let mut reach = [f64::INFINITY, f64::NEG_INFINITY];
        for &(part, only) in taken {
            for place in places((part, only)) {
                let [low, high] = spans(cx, part, place.pose, ahead).ok_or(Fault::Outside)?;
                reach = [reach[0].min(low), reach[1].max(high)];
            }
        }
        let middle = f64::midpoint(reach[0], reach[1]);
        if (from - Point3::ORIGIN).dot(ahead) < middle - TOL.mm() {
            return Ok(Self { way: -ahead, from: -middle, end: -reach[0], by });
        }
        Ok(Self { way: ahead, from: middle, end: reach[1], by })
    }

    /// The pull that lies to `now` as this one lies to `was`.
    pub fn carried(&self, was: Pose, now: Pose) -> Option<Self> {
        let ((from, a, b, c), (to, x, y, z)) = (was.axes()?, now.axes()?);
        let turn = |w: Vec3| x * w.dot(a) + y * w.dot(b) + z * w.dot(c);
        let way = turn(self.way);
        let on = (to - Point3::ORIGIN).dot(way) - (from - Point3::ORIGIN).dot(self.way);
        Some(Self { way, from: self.from + on, end: self.end + on, by: turn(self.by) })
    }

    /// Whether both take everything to the same places.
    pub fn is(&self, other: &Self) -> bool {
        self.as_much(other) && (self.from - other.from).abs() <= TOL.mm()
    }

    /// Whether both pull as far, the same way.
    fn as_much(&self, other: &Self) -> bool {
        (self.way - other.way).length() <= LEVEL && (self.by - other.by).length() <= LEVEL * self.by.length()
    }

    /// The same as a solid at this place sees it.
    fn seen(&self, at: Pose) -> Option<Self> {
        let (origin, x, y, z) = at.axes()?;
        let own = |w: Vec3| Vec3::new(w.dot(x), w.dot(y), w.dot(z));
        let on = (origin - Point3::ORIGIN).dot(self.way);
        Some(Self { way: own(self.way), from: self.from - on, end: self.end - on, by: own(self.by) })
    }

    fn lies(&self, [low, high]: [f64; 2]) -> Lies {
        match () {
            () if low >= self.from - TOL.mm() => Lies::Beyond,
            () if high <= self.from + TOL.mm() => Lies::Before,
            () => Lies::Through,
        }
    }

    /// The same of what shapes a solid, which goes whole or stays unless it runs out at the end.
    fn lies_in(&self, [low, high]: [f64; 2]) -> Lies {
        match self.lies([low, high]) {
            Lies::Through if high < self.end - TOL.mm() => {
                if f64::midpoint(low, high) > self.from {
                    Lies::Beyond
                } else {
                    Lies::Before
                }
            }
            lies => lies,
        }
    }

    fn takes(&self, p: Point3) -> bool {
        (p - Point3::ORIGIN).dot(self.way) > self.from + TOL.mm()
    }

    /// Along the figure of a solid that sees it so; `None` where it goes square to that.
    fn flat(&self) -> Option<Pulled> {
        let (way, by) = (Vec2::new(self.way.x, self.way.y), Vec2::new(self.by.x, self.by.y));
        (self.way.z.abs() <= LEVEL).then_some(Pulled { way, from: self.from, by })
    }
}

/// The corners of a path, or the middle of a whole circle, which goes with that.
fn corners(path: &Path) -> Vec<Point2> {
    match path.circle() {
        Some(circle) => vec![circle.center()],
        None => std::iter::once(path.start()).chain(path.spans().map(|s| s.to())).collect(),
    }
}

/// Where a line cuts an outline, and the way of that line.
type Cut = (Point2, Vec2);

/// Where the lines that split an outline cut it.
fn cuts(figure: &Figure, def: &Definition) -> Option<Vec<Cut>> {
    let path = figure.path(&def.outline)?;
    let by = |half: &Half| {
        let [a, b] = axis(&figure.item(&half.line)?, 0)?;
        Some((Line2::through(a, b)?, if half.left { 1.0 } else { -1.0 }))
    };
    let halves: Vec<(Line2, f64)> = def.halves.iter().map(by).collect::<Option<_>>()?;
    let stays = |p: &Point2| halves.iter().all(|(line, side)| line.signed_distance(*p) * side >= -TOL.mm());
    let met = |(line, _): &(Line2, f64)| {
        let hits = path.curves().iter().flat_map(|c| line_hits(line, c, TOL));
        hits.map(|h| (line.at(h.t1()), line.dir.vec())).collect::<Vec<_>>()
    };
    Some(halves.iter().flat_map(met).filter(|(p, _)| stays(p)).collect())
}

/// From where to where a solid at this place reaches a way through the model. Where its lines alone don't tell, it is no less
/// than that.
fn spans(cx: &Cx, part: &Part, at: Pose, way: Vec3) -> Option<[f64; 2]> {
    if let Some(exact) = extent::along(cx.book, part, at, way) {
        return Some(exact);
    }
    let (def, (origin, x, y, z)) = (&part.def, at.axes()?);
    let figure = Figure { sheet: cx.book.sheet(&def.of)?, laid: None };
    let (flat, up) = (Vec2::new(way.dot(x), way.dot(y)), way.dot(z));
    let (outline, far) = (figure.path(&def.outline)?, |path: &Path| extent::wide(path, flat));
    let thick = |[low, high]: [f64; 2], by: f64| [low + by.min(0.0), high + by.max(0.0)];
    let [low, high] = match &def.how {
        How::Loft(loft) => {
            let ([low, high], rise) = (far(&outline), loft.height * up);
            let [top, over] = match &loft.top {
                Top::Path { path, .. } => far(&figure.path(path)?),
                Top::Point(p) => [p.to_vec().dot(flat); 2],
                Top::Lean(by) => {
                    let lean = angle::direction(*by)?;
                    // Outwards it gets wider.
                    let out = (loft.height * lean.y() / lean.x()).min(0.0).abs() * flat.length();
                    [low - out, high + out]
                }
            };
            [low.min(top + rise), high.max(over + rise)]
        }
        How::Along(along) => {
            let path = figure.path(&along.path)?;
            let ([left, right], [foot, top]) =
                (extent::wide(&outline, along.up.perp()), extent::wide(&outline, along.up));
            // Its region stands square to the path: beside a straight one as far as it is wide, beside any other at most so far.
            let beside = straight(&path).map_or(1.0, |to| flat.cross(to).abs());
            let out = ((right - left) / 2.0 + along.at.x.abs()) * beside;
            let [low, high] = thick(thick(far(&path), along.climb * up), (top - foot) * up);
            [low - along.at.y * up - out, high - along.at.y * up + out]
        }
        How::Turn(turn) => {
            let [a, b] = axis(figure.sheet.item(&turn.about.item)?, turn.about.span)?;
            let along = Dir2::new(b - a)?.vec();
            let on = |way: Vec2, n: f64| n - a.to_vec().dot(way);
            let out = extent::wide(&outline, along.perp()).map(|n| on(along.perp(), n).abs());
            let ends = thick(extent::wide(&outline, along).map(|n| on(along, n)), turn.rise);
            // As far as the way goes along the axis, and as far as it goes square to that.
            let (as_far, square) = (flat.dot(along), Vec2::new(flat.cross(along), up).length());
            let [low, high] = ends.map(|n| a.to_vec().dot(flat) + n * as_far);
            [low.min(high) - out[0].max(out[1]) * square, low.max(high) + out[0].max(out[1]) * square]
        }
        How::Depth(_) | How::Pipe(_) | How::Roof(_) => return None,
    };
    let on = (origin - Point3::ORIGIN).dot(way);
    Some([on + low, on + high]).filter(|all| all.iter().all(|n| n.is_finite()))
}

/// What goes of the solids that are picked, each by its places.
struct Parted<'a> {
    pull: Pull,
    /// Those that go whole.
    whole: Vec<Taken<'a>>,
    /// Those that get longer or shorter.
    through: Vec<Taken<'a>>,
}

fn parted<'a>(cx: &Cx<'a>, taken: &[Taken<'a>], ends: [Point3; 2]) -> Result<Parted<'a>, Fault> {
    let (_, figure) = extrude::figure(cx).map_err(Fault::Figure)?;
    let pull = Pull::of(cx, taken, &figure, ends)?;
    let mut all = Parted { pull, whole: Vec::new(), through: Vec::new() };
    for &(part, only) in taken {
        let lies = |place: &PartPlace| Some((place.id, pull.lies(spans(cx, part, place.pose, pull.way)?)));
        let lies: Vec<(PlaceId, Lies)> = places((part, only)).filter_map(lies).collect();
        let some = |of: Lies| lies.iter().filter(move |(_, l)| *l == of);
        let through = some(Lies::Through).count();
        if through > 0 && through < lies.len() {
            return Err(Fault::Of(part.def.name.clone(), SIDES));
        }
        if through > 0 {
            all.through.push((part, only));
        } else if some(Lies::Beyond).count() == part.def.places.len() {
            all.whole.push((part, None));
        } else {
            all.whole.extend(some(Lies::Beyond).map(|(id, _)| (part, Some(*id))));
        }
    }
    let twice = |(part, _): &&Taken| all.through.iter().any(|(p, _)| p.meta.id == part.meta.id);
    if let Some((part, _)) = all.whole.iter().find(twice) {
        return Err(Fault::Of(part.def.name.clone(), SIDES));
    }
    Ok(all)
}

/// The edits that pull one end of the solids from a place in the model to another.
pub(crate) fn pulled(cx: &mut Cx, taken: &[Taken], ends: [Point3; 2], how: Which) -> Result<Vec<Edit>, Fault> {
    let Parted { pull, whole: gone, through } = parted(cx, taken, ends)?;
    let said = cx.notes.len();
    let mut edits = Vec::new();
    if !gone.is_empty() {
        edits.extend(shifted(cx, &gone, pull.by)?);
    }
    if !through.is_empty() {
        let mut all = going(cx, &through, Change::Pull(pull), how)?;
        edits.extend(tools(cx, &mut all)?);
        let made = changed(cx, &all)?;
        cx.notes.truncate(said);
        made.told(cx, &through, how, "stretches");
        edits.extend(made.edits);
    }
    if !gone.is_empty() && !through.is_empty() {
        cx.notes.push(format!("moves {}", super::told(&gone)));
    }
    Ok(edits)
}

/// The solids moved by so much.
fn shifted(cx: &mut Cx, all: &[Taken], by: Vec3) -> Result<Vec<Edit>, Fault> {
    // Any plane that it goes along will do.
    let u = by * (1.0 / by.length());
    let (x, z) = (Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0));
    let side = u.cross(if u.z.abs() < 0.9 { z } else { x });
    let figure = Frame::Plane { origin: Point3::ORIGIN, u, v: side * (1.0 / side.length()) };
    let step = Carry { motion: Motion::moved(Vec2::new(by.length(), 0.0)), rise: 0.0 };
    carry_on(cx, all, &[step], Operation::Move, false, figure)
}

/// Of what the solids are made with, takes out those that keep their shape, and gives the edits that move some of these.
fn tools(cx: &mut Cx, all: &mut Vec<Going>) -> Result<Vec<Edit>, Fault> {
    let linked = |g: &&Going| g.which == Which::Linked;
    let among: Vec<&Part> = all.iter().filter(linked).map(|g| g.part).collect();
    let mut stay = Vec::new();
    let mut moved: Vec<(&Part, Vec3)> = Vec::new();
    for of in all.iter().filter(linked).filter(|g| !g.root) {
        let Change::Pull(pull) = of.change else { continue };
        let at = of.first().ok_or(Fault::Outside)?;
        match pull.lies_in(spans(cx, of.part, at, pull.way).ok_or(Fault::Outside)?) {
            Lies::Through => free(cx, &[of.part], &among)?,
            Lies::Before => stay.push(of.part),
            Lies::Beyond => {
                free(cx, &[of.part], &among)?;
                moved.push((of.part, pull.by));
            }
        }
    }
    let mut edits = Vec::new();
    for (part, by) in &moved {
        // What shapes a solid that goes itself goes with that one.
        let with = |other: &&(&Part, Vec3)| other.0.meta.id != part.meta.id;
        let inner = |other: &(&Part, Vec3)| whole(cx, &[other.0]).iter().any(|p| p.meta.id == part.meta.id);
        if !moved.iter().filter(with).any(inner) {
            edits.extend(shifted(cx, &[(*part, None)], *by)?);
        }
    }
    all.retain(|g| stay.iter().chain(moved.iter().map(|(p, _)| p)).all(|p| p.meta.id != g.part.meta.id));
    Ok(edits)
}

/// How a solid is made when it has been pulled.
pub(super) fn planned(cx: &Cx, of: &Going, pull: &Pull) -> Result<Planned, Fault> {
    let at = of.first().ok_or(Fault::Outside)?;
    let lies = pull.lies_in(spans(cx, of.part, at, pull.way).ok_or(Fault::Outside)?);
    if !of.root && lies != Lies::Through {
        let step = if lies == Lies::Beyond { pull.by } else { Vec3::ZERO };
        let (mut def, keeps) = (of.def.clone(), |line: &ItemId| (line.clone(), None));
        def.places = of.def.places.mapped(|p| moved(p.pose, step)).ok_or(Fault::Outside)?;
        let lines = of.def.drawn().map(keeps).collect();
        return Ok(Planned { def, even: true, about: Point2::ORIGIN, lines });
    }
    let (figure, was) = placed(cx, of, of.which != Which::Linked)?;
    let mut picked = was.places.iter().filter(|p| of.is_picked(p)).map(|p| pull.seen(p.pose));
    let seen = picked.next().flatten().ok_or(Fault::Outside)?;
    if !picked.all(|other| other.is_some_and(|o| o.as_much(&seen))) {
        return Err(of.refused(SKEW));
    }
    let mut def = was.clone();
    let made = seen.made(&figure, &mut def).map_err(|why| of.refused(why))?;
    let lift = |p: &PartPlace| moved(p.pose, p.pose.axes()?.3 * made.lift);
    def.places = was.places.mapped(lift).filter(|all| all.iter().all(inside)).ok_or(Fault::Outside)?;
    let still = By::from(Motion::moved(Vec2::ZERO));
    let by = |line: &ItemId| made.lines.iter().find(|(l, _)| l == line).map_or(still, |(_, by)| *by);
    let lines = lines(cx, of, &figure, &was, by)?;
    let same = |(line, to): &(ItemId, Option<_>)| to.is_none() || made.rests(&figure, line);
    if def == was && lines.iter().all(same) {
        return Err(of.refused(CORNERS));
    }
    let now = |line: &ItemId| match lines.iter().find(|(l, _)| l == line) {
        Some((_, Some((_, to)))) => extrude::laid(to),
        _ => figure.path(line),
    };
    if !sound(&figure, &was, now) {
        return Err(of.refused(FOLDED));
    }
    Ok(Planned { def, even: true, about: Point2::ORIGIN, lines })
}

/// Whether the lines of a solid still make one: none turned over or across itself, and its holes apart in it.
fn sound(figure: &Figure, def: &Definition, now: impl Fn(&ItemId) -> Option<Path>) -> bool {
    let turns = |path: &Path| polygon_area(&outline::points(path));
    let closed = |line: &ItemId| {
        let (was, now) = (figure.path(line)?, now(line)?);
        Some(now).filter(|now| turns(&was) * turns(now) > 0.0 && !crosses(now))
    };
    let Some(around) = closed(&def.outline).and_then(|p| Outline::of(p.curves(), TOL)) else { return false };
    let holes: Vec<Path> = def.paths().filter(|l| **l != def.outline).filter_map(&now).collect();
    let inside = |hole: &Path| {
        Outline::of(hole.curves(), TOL).is_some_and(|o| o.lies(&around, TOL) == nest::Lies::In { touching: false })
    };
    let apart = |(i, a): (usize, &Path)| {
        let of = |p: &Path| Outline::of(p.curves(), TOL);
        holes[..i].iter().all(|b| {
            let (Some(one), Some(two)) = (of(a), of(b)) else { return false };
            one.lies(&two, TOL) == nest::Lies::Out && two.lies(&one, TOL) == nest::Lies::Out && !meet(a, b)
        })
    };
    let other = match &def.how {
        How::Along(along) => now(&along.path).is_some_and(|path| !crosses(&path)),
        How::Loft(Loft { top: Top::Path { path, .. }, .. }) => closed(path).is_some(),
        _ => true,
    };
    other && holes.iter().all(inside) && holes.iter().enumerate().all(apart)
}

/// Whether a path meets itself but where one of its curves goes on from another.
fn crosses(path: &Path) -> bool {
    let (all, last) = (path.curves(), path.curves().len() - 1);
    let pair = |i: usize, j: usize| {
        let next = j == i + 1 || (path.closed() && (i, j) == (0, last));
        hits(&all[i], &all[j], TOL).iter().any(|h| !next || matches!(h, Hit::Overlap { .. }))
    };
    (0..all.len()).any(|i| (i + 1..all.len()).any(|j| pair(i, j)))
}

fn meet(a: &Path, b: &Path) -> bool {
    a.curves().iter().any(|c| b.curves().iter().any(|d| !hits(c, d, TOL).is_empty()))
}

/// A place so far on in the model.
fn moved(at: Pose, by: Vec3) -> Option<Pose> {
    let Frame::Plane { origin, u, v } = at.frame else { return None };
    Some(Pose { frame: Frame::Plane { origin: origin + by, u, v }, ..at })
}

/// What a pull makes of a solid.
#[derive(Default)]
struct Made {
    /// The lines that go or get longer.
    lines: Vec<(ItemId, By)>,
    /// How far its places go square to their figure.
    lift: f64,
}

impl Made {
    /// Whether no corner of the line went.
    fn rests(&self, figure: &Figure, line: &ItemId) -> bool {
        let by = self.lines.iter().find(|(l, _)| l == line).map(|(_, by)| by);
        let goes = |by: &By| figure.path(line).is_none_or(|path| by.path(&path, TOL).is_ok_and(|to| to == path));
        by.is_none_or(goes)
    }
}

impl Pull {
    fn made(&self, figure: &Figure, def: &mut Definition) -> Result<Made, &'static str> {
        let mut made = Made::default();
        if let How::Pipe(pipe) = &mut def.how {
            let goes = |p: Point3| if self.takes(p) { p + self.by } else { p };
            pipe.from = goes(pipe.from);
            for leg in &mut pipe.legs {
                let Leg::To(p) = leg else { return Err(COILED) };
                *p = goes(*p);
            }
            return Ok(made);
        }
        let Some(flat) = self.flat() else {
            if Vec2::new(self.way.x, self.way.y).length() > LEVEL {
                return Err(SKEW);
            }
            let high = match &mut def.how {
                How::Depth(depth) => depth,
                How::Loft(loft) => &mut loft.height,
                How::Turn(_) => return Err(ROUND),
                How::Roof(_) => return Err(ROOFED),
                How::Along(_) | How::Pipe(_) => return Err(SWEPT),
            };
            let was = *high;
            if (was > 0.0) == (self.way.z > 0.0) {
                *high += self.by.z;
            } else {
                *high -= self.by.z;
                made.lift = self.by.z;
            }
            let sound = high.abs() > TOL.mm() && (*high > 0.0) == (was > 0.0);
            return if sound { Ok(made) } else { Err(THROUGH) };
        };
        if !def.halves.is_empty() {
            // Along its line a cut goes on by itself.
            let goes = |(p, way): &(Point2, Vec2)| flat.takes(*p) && flat.by.cross(*way).abs() > TOL.mm();
            let cuts = cuts(figure, def).filter(|_| matches!(def.how, How::Depth(_)));
            if cuts.is_none_or(|cuts| cuts.iter().any(goes)) {
                return Err(SPLIT);
            }
        }
        // A hole goes whole or stays.
        let mut region = vec![(def.outline.clone(), By::from(flat))];
        for hole in def.paths().filter(|l| **l != def.outline) {
            let Some(path) = figure.path(hole) else { continue };
            let [low, high] = extent::wide(&path, flat.way);
            if f64::midpoint(low, high) > self.from {
                region.push((hole.clone(), By::from(Motion::moved(flat.by))));
            }
        }
        // What is pulled has a corner that stays, or it would go whole.
        let mut ends: Vec<Point2> = Vec::new();
        match &mut def.how {
            How::Turn(turn) if turn.rise != 0.0 => return Err(COILED),
            How::Turn(turn) => {
                let ends = figure.item(&turn.about.item).and_then(|i| axis(&i, turn.about.span));
                let way = ends.and_then(|[a, b]| Dir2::new(b - a)).ok_or(ROUND)?.vec();
                if way.cross(flat.way).abs() > LEVEL {
                    return Err(ROUND);
                }
            }
            How::Along(along) => region = vec![(along.path.clone(), By::from(flat))],
            How::Loft(loft) => match &mut loft.top {
                Top::Path { path, .. } => region.push((path.clone(), By::from(flat))),
                Top::Point(p) => {
                    ends.push(*p);
                    *p = flat.point(*p);
                }
                Top::Lean(_) => {}
            },
            How::Depth(_) | How::Pipe(_) | How::Roof(_) => {}
        }
        for path in
            region.iter().filter(|(_, by)| matches!(by.flat, Flat::Pull(_))).filter_map(|(line, _)| figure.path(line))
        {
            // Where an oval starts is no corner of it.
            if path.ellipse().is_some() {
                return Err(CORNERS);
            }
            ends.extend(corners(&path));
        }
        if ends.iter().all(|p| flat.takes(*p)) {
            return Err(WHOLE);
        }
        made.lines = region;
        Ok(made)
    }
}

/// The edges of the solids as they are then, for who pulls them by hand; or why they can't be.
pub(crate) fn edges(cx: &Cx, taken: &[Taken], ends: [Point3; 2], how: Which) -> Result<Vec<Edge>, Fault> {
    let Parted { pull, whole: gone, through } = parted(cx, taken, ends)?;
    let mut all = Vec::new();
    for &(part, only) in &gone {
        let axes = |at: &PartPlace| moved(at.pose, pull.by)?.axes();
        all.extend(seen_from(cx, part, places((part, only)), axes));
    }
    for of in going(cx, &through, Change::Pull(pull), how)? {
        if !of.root {
            continue;
        }
        let plan = planned(cx, &of, &pull)?;
        let picked = picks(taken, of.part);
        let goes = |at: &&PartPlace| of.which == Which::Linked || picked.is_empty() || picked.contains(&at.id);
        let shown = || {
            let sheet = cx.book.sheet(&plan.def.of)?;
            let line = |id: &ItemId| {
                let now = plan.lines.iter().find(|(l, _)| l == id).and_then(|(_, to)| Some(&to.as_ref()?.1));
                extrude::laid(now.or_else(|| sheet.item(id))?)
            };
            let outline = line(&plan.def.outline)?;
            let mut edges = Vec::new();
            for place in plan.def.places.iter().filter(goes) {
                let axes = place.pose.axes()?;
                edges.extend(framed(&outline, &plan.def.how, axes));
                edges.extend(way(&plan.def.how, line, axes)?);
            }
            Some(edges)
        };
        all.extend(shown().unwrap_or_default());
    }
    Ok(all)
}

/// The way a solid runs, where its place has these axes; none for one that runs along none.
fn way(how: &How, line: impl Fn(&ItemId) -> Option<Path>, (origin, u, v, z): Axes) -> Option<Vec<Edge>> {
    let at = |p: Point3| origin + u * p.x + v * p.y + z * p.z;
    let points: Vec<Point3> = match how {
        How::Along(along) => {
            outline::points(&line(&along.path)?).into_iter().map(|p| at(Point3::new(p.x, p.y, 0.0))).collect()
        }
        How::Pipe(pipe) => {
            let corner = |leg: &Leg| if let Leg::To(p) = leg { Some(at(*p)) } else { None };
            std::iter::once(at(pipe.from)).chain(pipe.legs.iter().filter_map(corner)).collect()
        }
        _ => Vec::new(),
    };
    Some(points.windows(2).map(|w| [w[0], w[1]]).collect())
}
