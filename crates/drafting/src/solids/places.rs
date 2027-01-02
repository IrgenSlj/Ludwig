//! Where solids stand: the place picked of one that stands in several, its outline as the figure in hand sees it, and a place
//! carried by a motion in that figure's plane.

use crate::combine::live;
use crate::extrude;
use crate::refs::TOL;
use crate::sizes::{By, Carry, Flat, Up};
use crate::transform::carry_by;
use ludwig_book::edit::Edit;
use ludwig_book::extent;
use ludwig_book::frame::{Frame, tidy, whole};
use ludwig_book::json::Fields;
use ludwig_book::model::{ItemId, Part, PartId, Sheet};
use ludwig_book::outline;
use ludwig_book::part::{Definition, How};
use ludwig_book::places::{PartPlace, PlaceId, Pose};
use ludwig_book::section;
use ludwig_math::tol::RESOLUTION;
use ludwig_plane::path::Path;
use ludwig_plane::place::Motion;
use ludwig_sketchbook::tool::{Cx, Edge};
use ludwig_sketchbook::{Point2, Point3, Vec2, Vec3};

/// A solid that a command takes, at one of its places or, without one, at all of them.
pub(crate) type Taken<'a> = (&'a Part, Option<PlaceId>);

/// The place picked, where the solid stands in others too.
pub(crate) fn one_of(part: &Part, place: Option<PlaceId>) -> Option<PlaceId> {
    place.filter(|id| part.def.places.len() > 1 && part.def.places.find(*id).is_some())
}

/// The `place` that a call names of the one solid it names.
pub(crate) fn placed(f: &Fields, parts: &[&Part]) -> Result<Option<PlaceId>, String> {
    let Some(place) = f.opt("place").map_err(|e| e.to_string())? else { return Ok(None) };
    Ok(one_of(of_one(parts, &[place])?, Some(place)))
}

/// The same where `"places"` may name several: that solid and its places, each once.
pub(crate) fn all_placed<'a>(f: &Fields, parts: &[&'a Part]) -> Result<Option<(&'a Part, Vec<PlaceId>)>, String> {
    let (one, several) = (f.opt::<PlaceId>("place"), f.opt::<Vec<PlaceId>>("places"));
    let given = match (one.map_err(|e| e.to_string())?, several.map_err(|e| e.to_string())?) {
        (None, None) => return Ok(None),
        (Some(one), None) => vec![one],
        (None, Some(all)) => all,
        (Some(_), Some(_)) => return Err("`place` is one and `places` are several: give one of them".into()),
    };
    let mut places = Vec::new();
    for place in given {
        if !places.contains(&place) {
            places.push(place);
        }
    }
    Ok(Some((of_one(parts, &places)?, places)))
}

/// The one solid that has all these places.
fn of_one<'a>(parts: &[&'a Part], places: &[PlaceId]) -> Result<&'a Part, String> {
    let [part] = parts else { return Err("`place` is of one solid: name that one alone".into()) };
    match places.iter().find(|place| part.def.places.find(**place).is_none()) {
        Some(none) => Err(no_place(part, *none)),
        None => Ok(part),
    }
}

pub(crate) fn no_place(part: &Part, place: PlaceId) -> String {
    let all: Vec<String> = part.def.places.iter().map(|p| p.id.0.to_string()).collect();
    format!("{} has no place {}; its places: {}", part.def.name, place.0, all.join(", "))
}

/// The places that are taken.
pub(crate) fn places<'a>((part, only): Taken<'a>) -> impl Iterator<Item = &'a PartPlace> {
    part.def.places.iter().filter(move |p| only.is_none_or(|id| id == p.id))
}

/// The outlines of a solid where it stands, as they are seen on the figure in hand: of those places that lie level with it.
pub(crate) fn outlines(cx: &Cx, (part, only): Taken) -> Vec<Path> {
    let seen = || {
        let (_, figure) = extrude::figure(cx).ok()?;
        let path = extrude::closed(cx.book.sheet(&part.def.of)?.item(&part.def.outline)?)?;
        let show = |p: &PartPlace| {
            let by = level(&p.pose.frame, &figure)?;
            if p.pose.mirrored {
                let over = Motion::mirrored(Point2::ORIGIN, Point2::new(0.0, 1.0), TOL).ok()?;
                by.path(&over.path(&path, TOL).ok()?, TOL).ok()
            } else {
                by.path(&path, TOL).ok()
            }
        };
        Some(places((part, only)).filter_map(show).collect())
    };
    seen().unwrap_or_default()
}

/// The motion in `figure`'s plane that lays what is drawn on it where `at` has it; `None` where the two are not level.
pub(crate) fn level(at: &Frame, figure: &Frame) -> Option<Motion> {
    let (Frame::Plane { origin, u, v }, Frame::Plane { origin: zero, u: x, v: y }) = (*at, *figure) else {
        return None;
    };
    if u.cross(v).dot(x.cross(y)) < 1.0 - LEVEL {
        return None;
    }
    let by = origin - zero;
    Motion::similar(u.dot(x), u.dot(y), Vec2::new(by.dot(x), by.dot(y))).ok()
}

/// How far from 1 the cosine between two planes may be that are level with one another.
const LEVEL: f64 = 1e-12;

/// How far a line may lean out of the plane of its drawing and still lie on it, by the sine.
const LEANS: f64 = 1e-10;

/// `at` carried by a motion in `figure`'s plane, as high over that plane as it was.
fn carried(at: &Frame, figure: &Frame, by: &Motion) -> Option<Frame> {
    let (Frame::Plane { origin, u, v }, Frame::Plane { origin: zero, u: x, v: y }) = (*at, *figure) else {
        return None;
    };
    let (a, b, to) = by.as_similar()?;
    let step = x * to.x + y * to.y;
    if (a, b) == (1.0, 0.0) {
        return Some(Frame::Plane { origin: origin + step, u, v });
    }
    let turned = |w: Vec3| {
        let (c, s) = (w.dot(x), w.dot(y));
        w + x * (a * c - b * s - c) + y * (b * c + a * s - s)
    };
    Some(Frame::Plane { origin: zero + turned(origin - zero) + step, u: turned(u), v: turned(v) })
}

impl Carry {
    pub(crate) fn pose(&self, at: Pose, figure: &Frame) -> Option<Pose> {
        if !self.motion.mirrors() {
            return Some(Pose { frame: self.of(&at.frame, figure)?, ..at });
        }
        let Frame::Plane { origin, u, v } = *figure else { return None };
        let direction = |w: Vec2| u * w.x + v * w.y;
        let step = direction(self.motion.point(Point2::ORIGIN) - Point2::ORIGIN);
        let frame = Frame::Plane {
            origin: origin + step + u.cross(v) * self.rise,
            u: -direction(self.motion.vector(Vec2::new(1.0, 0.0))),
            v: direction(self.motion.vector(Vec2::new(0.0, 1.0))),
        };
        at.carried(Pose::from(figure), Pose { frame, mirrored: true })
    }

    /// What the same is for the lines of another drawing, whose heights count from `zero`. `None` where it takes them out of their
    /// plane.
    pub(crate) fn on(&self, zero: &Frame, figure: &Frame) -> Option<By> {
        let (from, x, y, z) = Pose::from(zero).axes()?;
        let (to, u, v, up) = Pose::from(figure).axes()?;
        let (motion, size, was) = (&self.motion, self.motion.scale(), from - to);
        let flat = |w: Vec2| u * w.x + v * w.y;
        let seen = |w: Vec3| Vec2::new(w.dot(x), w.dot(y));
        if let Some((a, b, step)) = motion.as_similar()
            && (a, b) == (1.0, 0.0)
        {
            let step = flat(step) + up * self.rise;
            return Some(Self { motion: Motion::moved(seen(step)), rise: step.dot(z) }.into());
        }
        if (x, y) == (u, v) && (was.dot(u), was.dot(v)) == (0.0, 0.0) {
            // Over or under the drawing in hand: what stands above a line stays above it, to the bit.
            let by = self.rise + was.dot(up) * (size - 1.0);
            return Some(By { flat: Flat::Motion(*motion), up: Up { stays: 0.0, times: size, by } });
        }
        self.lays(zero, figure)?.on(zero)
    }

    /// Where it takes the plane that the heights of a drawing count from.
    pub(crate) fn lays(&self, zero: &Frame, figure: &Frame) -> Option<Laid> {
        let (from, x, y, z) = Pose::from(zero).axes()?;
        let (to, u, v, up) = Pose::from(figure).axes()?;
        let (motion, size, was) = (&self.motion, self.motion.scale(), from - to);
        let flat = |w: Vec2| u * w.x + v * w.y;
        let way = |w: Vec3| flat(motion.vector(Vec2::new(w.dot(u), w.dot(v)))) + up * (w.dot(up) * size);
        let goes = motion.point(Point2::new(was.dot(u), was.dot(v))) - Point2::ORIGIN;
        let step = flat(goes) + up * (was.dot(up) * size + self.rise) - was;
        Some(Laid { from, step, size, ways: [x, y, z].map(way) })
    }

    pub(crate) fn of(&self, at: &Frame, figure: &Frame) -> Option<Frame> {
        let (Frame::Plane { origin, u, v }, Frame::Plane { u: x, v: y, .. }) =
            (carried(at, figure, &self.motion)?, *figure)
        else {
            return None;
        };
        Some(Frame::Plane { origin: origin + x.cross(y) * self.rise, u, v })
    }
}

/// A plane of a drawing that was carried: where its zero was and how far that went, how many times its size things are, and what a step of
/// 1 mm along x, along y and off it has become.
#[derive(Clone, Copy)]
pub(crate) struct Laid {
    from: Point3,
    step: Vec3,
    size: f64,
    ways: [Vec3; 3],
}

impl Laid {
    /// The same for what is drawn on it, seen on a drawing whose heights count from `zero`; `None` where the two lean.
    pub(crate) fn on(&self, zero: &Frame) -> Option<By> {
        let (from, x, y, z) = Pose::from(zero).axes()?;
        let (step, seen) = (self.step + (self.from - from), |w: Vec3| Vec2::new(w.dot(x), w.dot(y)));
        let [across, along, off] = [seen(self.ways[0]), seen(self.ways[1]), seen(self.ways[2])];
        if off.length() > LEANS * self.size {
            return None;
        }
        let turned = if across.cross(along) > 0.0 { Motion::similar } else { Motion::flipped };
        let times = self.size.copysign(self.ways[2].dot(z));
        let flat = Flat::Motion(turned(across.x, across.y, seen(step)).ok()?);
        Some(By { flat, up: Up { stays: 0.0, times, by: step.dot(z) } })
    }

    /// Without the dust of a turn, so that what comes to lie on a drawing lies there to the bit.
    pub(crate) fn tidied(self) -> Self {
        let each = |w: Vec3, clean: fn(f64) -> f64| Vec3::new(clean(w.x), clean(w.y), clean(w.z));
        Self { step: each(self.step, tidy), ways: self.ways.map(|way| each(way, whole)), ..self }
    }

    /// Where a place of the drawing that lies so high over its zero is now.
    pub(crate) fn at(&self, p: Point2, high: f64) -> Point3 {
        let [x, y, off] = self.ways;
        self.from + self.step + x * p.x + y * p.y + off * high
    }

    /// The plane so high over its zero, which can be seen from behind.
    pub(crate) fn plane(&self, high: f64) -> Frame {
        Frame::Plane { origin: self.at(Point2::ORIGIN, high), u: self.ways[0], v: self.ways[1] }
    }

    /// The way off it.
    pub(crate) fn off(&self) -> Vec3 {
        self.ways[2]
    }

    /// Turned about a straight line of it, one long, until it is seen from `eye`; `None` where the line leans to that.
    pub(crate) fn about(&self, at: Point3, line: Vec3, eye: Vec3) -> Option<Self> {
        if line.dot(eye).abs() > LEANS {
            return None;
        }
        let off = self.ways[2] * self.size.recip();
        let (side, to) = (line.cross(off), line.cross(eye));
        let turned = |w: Vec3| line * w.dot(line) + eye * w.dot(off) + to * w.dot(side);
        let step = at + turned(self.from + self.step - at) - self.from;
        Some(Self { step, ways: self.ways.map(turned), ..*self }.tidied())
    }
}

/// The edges of a solid in the model, where it stands or, with `by`, where that takes it: its outline at both ends, and up from
/// each corner of it. One that is turned about an axis shows its outline.
pub(crate) fn edges(cx: &Cx, (part, only): Taken, by: Option<&Carry>) -> Vec<Edge> {
    let Ok((_, figure)) = extrude::figure(cx) else { return Vec::new() };
    seen_from(cx, part, places((part, only)), |at| by.map_or(Some(at.pose), |by| by.pose(at.pose, &figure))?.axes())
}

/// Where a place has the axes of a solid: its zero, and what a step of 1 mm along each is.
pub(super) type Axes = (Point3, Vec3, Vec3, Vec3);

/// The same edges at these places, with the axes that `axes` gives each.
pub(super) fn seen_from<'a>(
    cx: &Cx,
    part: &Part,
    places: impl Iterator<Item = &'a PartPlace>,
    axes: impl Fn(&PartPlace) -> Option<Axes>,
) -> Vec<Edge> {
    let shown = || {
        let path = extrude::closed(cx.book.sheet(&part.def.of)?.item(&part.def.outline)?)?;
        let mut all = Vec::new();
        for place in places {
            all.extend(framed(&path, &part.def.how, axes(place)?));
        }
        Some(all)
    };
    shown().unwrap_or_default()
}

/// The edges of a solid of this outline where its place has these axes: of one that has a depth the outline at both ends.
pub(crate) fn framed(path: &Path, how: &How, (origin, u, v, z): Axes) -> Vec<Edge> {
    let ring = outline::points(path);
    let at = |p: Point2, high: f64| origin + u * p.x + v * p.y + z * high;
    let far = if let How::Depth(depth) = how { Some(*depth) } else { None };
    let mut all: Vec<Edge> = Vec::new();
    for end in std::iter::once(0.0).chain(far) {
        all.extend(ring.windows(2).map(|side| [at(side[0], end), at(side[1], end)]));
    }
    if let Some(far) = far {
        all.extend(path.spans().map(|side| [at(side.to(), 0.0), at(side.to(), far)]));
    }
    all
}

/// Places of the figure in hand in the model, each so high over it.
pub(crate) fn line<const N: usize>(cx: &Cx, places: [(Point2, f64); N]) -> Option<[Point3; N]> {
    let (_, Frame::Plane { origin, u, v }) = extrude::figure(cx).ok()? else { return None };
    Some(places.map(|(p, high)| origin + u * p.x + v * p.y + u.cross(v) * high))
}

/// How far a motion that turns nothing takes what stands in the model, from the figure in hand.
pub(crate) fn gone(cx: &Cx, by: &Carry) -> Option<Vec3> {
    let (_, Frame::Plane { u, v, .. }) = extrude::figure(cx).ok()? else { return None };
    let step = by.motion.point(Point2::ORIGIN) - Point2::ORIGIN;
    Some(u * step.x + v * step.y + u.cross(v) * by.rise)
}

/// The edits that give solids these definitions. Where one then stands no more where it is drawn, its lines go along and up to the
/// first of its places that is level with them, for the drawing and 3D show one solid (V224). Solids made from the same lines are
/// settled as one: while any of them stands where they are drawn, the lines stay, as they do when one of them is locked.
pub(super) fn settled(cx: &Cx, mut defs: Vec<(PartId, Definition)>) -> Vec<Edit> {
    let given = defs.len();
    let mut at = 0;
    while at < defs.len() {
        for part in live(cx) {
            if shares(&part.def, &defs[at].1) && defs.iter().all(|(id, _)| id.0 != part.meta.id) {
                defs.push((part.id(), part.def.clone()));
            }
        }
        at += 1;
    }
    let mut edits = Vec::new();
    let mut set: Vec<usize> = (0..given).collect();
    let mut seen = Vec::new();
    for first in 0..given {
        if seen.contains(&first) {
            continue;
        }
        let from = seen.len();
        seen.push(first);
        let mut at = from;
        while at < seen.len() {
            for other in 0..defs.len() {
                if !seen.contains(&other) && shares(&defs[other].1, &defs[seen[at]].1) {
                    seen.push(other);
                }
            }
            at += 1;
        }
        if let Some(lines) = drawn_along(cx, &mut defs, &seen[from..]) {
            edits.extend(lines);
            set.extend(seen[from..].iter().filter(|i| **i >= given));
        }
    }
    edits.extend(set.into_iter().map(|i| Edit::SetPart { id: defs[i].0.clone(), def: defs[i].1.clone() }));
    edits
}

/// Whether two solids are made from a line that is one.
fn shares(a: &Definition, b: &Definition) -> bool {
    a.of == b.of && a.drawn().any(|line| b.drawn().any(|other| other == line))
}

/// The edits that move the lines of `these`, whose places then lie to them as they lay to the old ones: no solid moves by it. A line goes
/// up by as much as its solid does, for a wall may begin lower than it is drawn (2.50).
fn drawn_along(cx: &Cx, defs: &mut [(PartId, Definition)], these: &[usize]) -> Option<Vec<Edit>> {
    let sheet = cx.book.sheet(&defs[*these.first()?].1.of)?;
    let zero = section::zero(sheet)?;
    let (mut to, mut lines) = (None, Vec::<ItemId>::new());
    for &i in these {
        let (id, def) = &defs[i];
        // Its way is in no drawing, so it would stay behind.
        if matches!(def.how, How::Pipe(_)) {
            return None;
        }
        let stood = cx.book.part(id).and_then(|was| drawn_for(sheet, &zero, &was.def));
        for (by, high, at) in level_with(def, &zero) {
            let rise = tidy(high - stood.unwrap_or(high));
            if rests(&by) && rise.abs() <= RESOLUTION {
                return None;
            }
            to = to.or(Some((at, by, rise)));
        }
        for line in def.drawn() {
            if cx.book.layer_of(sheet.item(line)?).is_some_and(|l| l.def.locked) {
                return None;
            }
            lines.push(line.clone());
        }
    }
    let (at, motion, rise) = to?;
    let by = By { flat: Flat::Motion(motion), up: Up { stays: 0.0, times: 1.0, by: rise } };
    let edits = carry_by(cx.book, sheet, &lines, by, false, || ItemId(String::new()), TOL).ok()?;
    let now = these.iter().map(|&i| relaid(&defs[i].1, &zero, &at, &motion)).collect::<Option<Vec<_>>>()?;
    for (&i, def) in these.iter().zip(now) {
        defs[i].1 = def;
    }
    Some(edits)
}

/// The places of a solid that are level with its drawing: the motion that lays its lines there, how high over the zero, and its plane.
fn level_with<'a>(def: &'a Definition, zero: &'a Frame) -> impl Iterator<Item = (Motion, f64, Frame)> + 'a {
    def.places.iter().filter(|place| !place.pose.mirrored).filter_map(move |place| {
        let at @ Frame::Plane { origin, .. } = place.pose.frame else { return None };
        Some((level(&at, zero)?, zero.over(origin)?, at))
    })
}

/// How high the place stands that a solid's outline is drawn for: of those right over it or under it the nearest, else of all.
fn drawn_for(sheet: &Sheet, zero: &Frame, was: &Definition) -> Option<f64> {
    let lies = section::height(sheet, sheet.item(&was.outline)?)?;
    let far = |(by, high, _): &(Motion, f64, Frame)| (!rests(by), (high - lies).abs());
    let nearest = level_with(was, zero).min_by(|a, b| {
        let (a, b) = (far(a), far(b));
        a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
    });
    nearest.map(|(_, high, _)| high)
}

/// Whether a motion of [`level`] leaves everything where it is drawn.
pub(super) fn rests(by: &Motion) -> bool {
    by.as_similar().is_some_and(|(a, _, step)| a >= 1.0 - LEVEL && step.length() <= RESOLUTION)
}

/// How a solid is made from its lines once `by` lays them on their figure where `at` has them: it stays where it stands.
pub(super) fn relaid(was: &Definition, figure: &Frame, at: &Frame, by: &Motion) -> Option<Definition> {
    let (Frame::Plane { origin, u, v }, Frame::Plane { origin: at, u: right, v: up }) = (*figure, *at) else {
        return None;
    };
    let rise = u.cross(v) * (at - origin).dot(u.cross(v));
    let from = Frame::Plane { origin: at - rise, u: right, v: up };
    let mut def = was.clone();
    def.places = def.places.mapped(|p| Pose::from(figure).carried(Pose::from(&from), p.pose))?;
    match &mut def.how {
        How::Along(along) => along.carried(by),
        How::Loft(loft) => loft.carried(|p| by.point(p)),
        How::Ground(ground) => ground.carried(|p| by.point(p)),
        How::Depth(_) | How::Turn(_) | How::Pipe(_) | How::Roof(_) => {}
    }
    Some(def)
}

/// The middle of the solids as they are seen on the figure in hand; `None` where the drawing does not give it.
pub(crate) fn middle(cx: &Cx, taken: &[Taken], figure: &Frame) -> Option<Point2> {
    let Frame::Plane { origin, u, v } = *figure else { return None };
    let mid = |way: Vec3| {
        let [mut low, mut high] = [f64::INFINITY, f64::NEG_INFINITY];
        for (part, place) in taken.iter().flat_map(|of| places(*of).map(move |at| (of.0, at))) {
            let [least, most] = extent::along(cx.book, part, place.pose, way)?;
            [low, high] = [low.min(least), high.max(most)];
        }
        let mid = (low + high) / 2.0 - origin.to_vec().dot(way);
        mid.is_finite().then_some(mid)
    };
    Some(Point2::new(mid(u)?, mid(v)?))
}
