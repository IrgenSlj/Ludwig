//! A place taken in a 3D view (OC18b). The 3D module knows the solids and the view, and sends the line of sight under the
//! pointer with the corner or edge near it; here it meets the figure in hand and goes to the tool as a place of the drawing, with
//! how high over the figure it is. So a tool has one way to take a place, wherever it is pointed at.

use super::Pad;
use super::lined::Seen;
use super::lock::Axis;
use crate::taps::Pointer;
use crate::tool::{Aim, Event, InSpace, Seeks, steady};
use crate::{Point2, Vec3};
use ludwig_book::Point3;
use ludwig_book::figures::{self, Eye, Met};
use ludwig_book::frame::Frame;
use ludwig_book::json::{Error, Fields, FromJson, Value};
use ludwig_book::model::Anchor;
use ludwig_book::section;
use ludwig_math::tol::{Tol, in_plane};
use ludwig_ops::REST;

const EDGE_ON: &str = "The figure is seen from its edge here: look from higher up, or pick a corner of a solid.";
const AT_YOU: &str = "The line it is held to points at you here: turn the view, or type how far.";
const BEHIND: &str = "A solid hides the lines there: point at one that shows.";
const NO_PLAN: &str = "Open a plan first: a line of the grid is moved on one.";
const NO_FIGURE: &str = "Open a figure of the building first: what is picked in 3D lies on it.";

/// Below this the figure is seen too much from its edge for a place on it to be meant: the sine of three degrees.
const FLAT: f64 = 0.05;

/// Ortho holds nothing to a way nearer the eye than this: the sine of ten degrees.
const END_ON: f64 = 0.17;

/// Two ways nearer each other than this as they are seen show as one: the sine of three degrees.
const ONE: f64 = 0.05;

/// What lies under the pointer in a 3D view, as `solid_sight` of the 3D module writes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Sighted {
    /// A point of the line of sight, and the way from there to the eye, one long.
    through: Point3,
    eye: Vec3,
    /// How far from `through` the eye stands; in a parallel view it is nowhere.
    away: Option<f64>,
    /// How much of the model a px shows at `through`.
    mm_per_px: f64,
    /// The corner or edge of a solid near it.
    at: Option<Point3>,
    /// It is a place on an edge that runs from here to there, and no point of its own.
    edge: Vec<Point3>,
    /// A tap, and not the pointer alone.
    take: bool,
    touch: bool,
    /// It is on a line of the grid, or its name, which the tool was told ([`crate::tool::Act::Name`]).
    grid: Option<Press>,
    reference: Option<Value>,
    /// The face that is met there, for a step that looks for a line ([`Seen`]).
    face: Option<(Point3, Vec3)>,
    /// The view shows all that is drawn.
    all: bool,
}

/// What a hand does to a line of the grid in a 3D view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    /// Chooses it alone.
    Tap,
    /// Adds it to the lines that are chosen, or takes it away.
    More,
    /// Takes hold of it, to drag it.
    Hold,
    Drag,
    Drop,
    /// Lets it go where it was.
    Leave,
}

impl FromJson for Press {
    fn read(v: &Value) -> Result<Self, Error> {
        Ok(match v.as_str() {
            Some("tap") => Self::Tap,
            Some("more") => Self::More,
            Some("hold") => Self::Hold,
            Some("drag") => Self::Drag,
            Some("drop") => Self::Drop,
            Some("leave") => Self::Leave,
            _ => return Err(Error::new("a press on the grid is a tap, more, hold, drag, drop or leave")),
        })
    }
}

impl FromJson for Sighted {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let eye: Point3 = f.req("eye")?;
        let face: Option<Value> = f.opt("face")?;
        let face = face.map(|v| {
            let f = Fields::of(&v)?;
            let out: Point3 = f.req("out")?;
            Ok::<_, Error>((f.req("at")?, out.to_vec()))
        });
        let on_edge = f.opt::<String>("caught")?.is_some_and(|what| what == "edge");
        Ok(Self {
            through: f.req("through")?,
            eye: eye.to_vec(),
            away: f.opt("away")?,
            mm_per_px: f.req("mm_per_px")?,
            at: f.opt("at")?,
            edge: if on_edge { f.or("edge", Vec::new())? } else { Vec::new() },
            take: f.or("take", false)?,
            touch: f.or("touch", false)?,
            grid: f.opt("grid")?,
            reference: f.opt("reference")?,
            face: face.transpose()?,
            all: f.or("all", false)?,
        })
    }
}

/// A place of the drawing as it is seen in 3D.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Deep {
    pub(super) at: Point2,
    /// How high over the figure.
    pub(super) high: f64,
    /// Sheet units to a px there.
    pub(super) scale: f64,
    /// The way ortho held it to.
    pub(super) square: Option<Axis>,
}

/// What a place is asked for with.
struct Asked<'a> {
    frame: &'a Frame,
    /// How high over the figure a place in the free lies.
    high: f64,
    /// The place before it, in the figure.
    before: Option<Point2>,
    /// The line it is held to: the place before it, and its way.
    held: Option<(Point2, Axis)>,
    /// Whether the tool takes places that are not in the figure.
    rises: bool,
}

impl Sighted {
    /// A click there of a tool that picks solids, where none lies.
    pub(super) fn of(seen: &Seen, hand: Pointer) -> Self {
        let Seen { eye, face, all, .. } = *seen;
        Self {
            through: eye.through,
            eye: eye.way,
            away: eye.away,
            mm_per_px: eye.mm_per_px,
            at: None,
            edge: Vec::new(),
            take: true,
            touch: hand == Pointer::Touch,
            grid: None,
            reference: None,
            face,
            all,
        }
    }

    pub(super) fn hand(&self) -> Pointer {
        if self.touch { Pointer::Touch } else { Pointer::Mouse }
    }

    pub(super) fn seen(&self) -> Seen {
        let eye = Eye { through: self.through, way: self.eye, away: self.away, mm_per_px: self.mm_per_px };
        Seen { eye, face: self.face, all: self.all, behind: Vec::new(), hidden: Vec::new() }
    }

    /// A corner of a solid is the place itself.
    fn aim(&self) -> Aim {
        if self.at.is_some() { Aim::exact() } else { Aim::default() }
    }

    /// The place of the line through `from` along `way`, one long, that is beside the corner it is near, or nearest to the line of
    /// sight; none where the eye looks along it.
    fn along(&self, from: Point3, way: Vec3) -> Option<Point3> {
        if let Some(at) = self.at {
            return Some(from + way * (at - from).dot(way));
        }
        let (off, slant) = (from - self.through, way.dot(self.eye));
        let square = 1.0 - slant * slant;
        (square >= FLAT * FLAT).then(|| from + way * ((slant * off.dot(self.eye) - off.dot(way)) / square))
    }

    /// How high it is on the upright through the place `from`, which begins `level` over the figure: as high as the corner or the
    /// level edge it is near, else to a step the hand can hold still on. None where the eye looks along the upright.
    fn risen(&self, frame: &Frame, (from, level): (Point2, f64)) -> Option<Deep> {
        let Frame::Plane { u, v, .. } = *frame else { return None };
        let up = u.cross(v);
        let slopes = self.edge.windows(2).any(|ends| (ends[1] - ends[0]).dot(up).abs() > Tol::RESOLUTION.mm());
        let by = Self { at: self.at.filter(|_| !slopes), ..self.clone() };
        let held = Some((from, Axis::Up));
        let deep = by.on(&Asked { frame, high: level, before: Some(from), held, rises: true })?;
        let step = || level + steady(deep.high - level, deep.scale / up.cross(self.eye).length());
        Some(Deep { high: if by.at.is_some() { deep.high } else { step() }, ..deep })
    }

    /// Whether what goes up from the figure is seen to.
    fn sees_up(&self, frame: &Frame) -> bool {
        matches!(*frame, Frame::Plane { u, v, .. } if u.cross(v).cross(self.eye).length() >= END_ON)
    }

    /// The way under ortho from the place `before`, so `high` over the figure: of its x and y, and up where the tool rises, the one
    /// whose line shows nearest to the place. Of two that show as one it is the way to the corner it is near, or the longer one.
    fn square(&self, frame: &Frame, before: Point2, high: f64, rises: bool) -> Option<Axis> {
        let Frame::Plane { origin, u, v } = *frame else { return None };
        let up = u.cross(v);
        let from = origin + u * before.x + v * before.y + up * high;
        let off = self.through - from;
        let seen = (off - self.eye * off.dot(self.eye)).length();
        let up = rises.then_some((Axis::Up, up));
        // How far its line shows from the place, how much of it shows, and how far the corner is from it.
        let ways = [Some((Axis::X, u)), Some((Axis::Y, v)), up].into_iter().flatten().filter_map(|(axis, way)| {
            let aside = way.cross(self.eye);
            let shows = aside.length();
            let past = self.at.map_or(0.0, |at| (at - from).cross(way).length());
            (shows >= END_ON).then(|| (axis, off.dot(aside).abs() / shows, shows, past))
        });
        let ways: Vec<_> = ways.collect();
        let nearest = ways.iter().map(|w| w.1).min_by(f64::total_cmp)?;
        let one = ways.into_iter().filter(|w| w.1 <= nearest + seen * ONE);
        one.min_by(|a, b| a.3.total_cmp(&b.3).then(b.2.total_cmp(&a.2))).map(|w| w.0)
    }

    /// Where it is on the figure in this plane: the corner it is near, or where the line of sight comes through the plane `high`
    /// over the figure's own. From the front or the side, where that plane is a line, it is as deep as the place before.
    fn on(&self, &Asked { frame, high, before, held, rises }: &Asked) -> Option<Deep> {
        let Frame::Plane { origin, u, v } = *frame else { return None };
        let up = u.cross(v);
        let mut flat = false;
        let level = rises && self.away.is_none() && self.eye.dot(up).abs() < FLAT;
        let place = if let Some((base, axis)) = held {
            let way = axis.line();
            self.along(origin + u * base.x + v * base.y + up * high, u * way[0] + v * way[1] + up * way[2])
        } else if level && (before.is_some() || self.at.is_none()) {
            let from = before.map_or(origin, |b| origin + u * b.x + v * b.y);
            let seen = self.at.unwrap_or(self.through);
            Some(seen + self.eye * (from - seen).dot(self.eye))
        } else {
            self.at
        }
        .or_else(|| {
            if held.is_some() {
                return None;
            }
            let slant = self.eye.dot(up);
            let along = (origin + up * high - self.through).dot(up) / slant;
            // What is behind the eye is not seen.
            let there = (slant.abs() >= FLAT && self.away.is_none_or(|away| along < away))
                .then(|| self.through + self.eye * along);
            flat = there.is_some();
            there
        })?;
        let (at, over) = (place - origin, (place - self.through).dot(self.eye));
        let nearer = self.away.map_or(1.0, |away| (away - over) / away);
        let deep = Deep {
            at: Point2::new(at.dot(u), at.dot(v)),
            // On the plane it is as high as that, without a rounding.
            high: if flat { high } else { at.dot(up) },
            scale: self.mm_per_px * nearer,
            square: None,
        };
        // The sum of three ways may miss the place before by a rounding.
        let deep = held.filter(|(_, axis)| *axis == Axis::Up).map_or(deep, |(base, _)| Deep { at: base, ..deep });
        (in_plane(deep.at) && deep.high.is_finite() && deep.scale.is_finite() && deep.scale > 0.0).then_some(deep)
    }
}

/// What the place is held to, as the page names it: the line through it.
fn rail(frame: &Frame, deep: &Deep, axis: Axis) -> Option<(&'static str, Point3, Vec3)> {
    let Frame::Plane { origin, u, v } = *frame else { return None };
    let up = u.cross(v);
    let [x, y, z] = axis.line();
    let name = match axis {
        Axis::X => "X",
        Axis::Y => "Y",
        Axis::Up if frame.is_plan() => "Vertical",
        Axis::Up => "Out",
    };
    Some((name, origin + u * deep.at.x + v * deep.at.y + up * deep.high, u * x + v * y + up * z))
}

impl Pad {
    /// Whether a click in a 3D view is a place for the command in hand; else it picks a solid.
    pub(super) fn aims(&self) -> bool {
        !self.gathering && self.life.current() != REST && self.tool.aims()
    }

    /// The pointer is over a 3D view, or taps there: the tool in hand sees it as a place of the figure.
    pub(super) fn sighted(&mut self, by: &Sighted) {
        if let Some(press) = by.grid {
            return self.on_line(by, press);
        }
        if !self.aims() {
            return;
        }
        if let Some(pick) = self.tool.plane_pick() {
            if by.take {
                self.plane_reference(by, pick);
            }
            return;
        }
        self.points_at(by);
    }

    /// The step of the tool in hand looks for what it takes there: a line that shows, or else a place of the figure.
    pub(super) fn points_at(&mut self, by: &Sighted) {
        if !self.status.grid_lines.is_empty() {
            return self.slides(by);
        }
        let frame = self.figure();
        // How high something goes: up from where it stands, to a corner or an edge near the pointer.
        if let Some((frame, upright)) = frame.zip(self.tool.upright()).filter(|(frame, _)| by.sees_up(frame)) {
            return match by.risen(&frame, upright) {
                Some(deep) => self.there(by, deep, Aim::exact),
                None if by.take => self.refuse(AT_YOU.into()),
                None => {}
            };
        }
        let line = self.seeks == Seeks::Line;
        if line && self.on_a_line(by) {
            return;
        }
        if (line || self.seeks == Seeks::Area)
            && let Some(deep) = frame.and_then(|frame| self.enclosed(by, &frame))
        {
            return self.there(by, deep, Aim::default);
        }
        // What is drawn to nothing is not drawn to a corner of a solid either.
        let by = &if self.seeks == Seeks::Place { by.clone() } else { Sighted { at: None, ..by.clone() } };
        let Some(frame) = frame else {
            if by.take {
                self.refuse(NO_FIGURE.into());
            }
            return;
        };
        // What is dragged or drawn on goes on at the height of the place before.
        let high = if self.tool.busy() && !line { self.places.level() } else { 0.0 };
        let before = self.base().filter(|_| self.tool.busy());
        let rises = self.tool.locks();
        let lock = self.places.axis.filter(|_| rises);
        let square = before.filter(|_| lock.is_none() && self.assist.now.ortho);
        let square = square.and_then(|before| by.square(&frame, before, high, rises));
        let held = self.base().zip(lock.or(square));
        // A line that lies at another height draws the place to it, there where it shows.
        if by.at.is_none()
            && held.is_none()
            && let Some(lies) = self.lies_there(by).filter(|lies| *lies != high)
            && let Some(deep) = by.on(&Asked { frame: &frame, high: lies, before, held, rises })
            && self.draws_to(by, deep)
        {
            return self.there(by, deep, Aim::default);
        }
        let Some(deep) = by.on(&Asked { frame: &frame, high, before, held, rises }) else {
            if by.take {
                self.refuse(if held.is_some() { AT_YOU } else { EDGE_ON }.into());
            }
            return;
        };
        if line && !frame.to_world(deep.at).is_some_and(|at| by.seen().shows(at)) {
            // The lines there lie behind the solid.
            if by.take {
                self.refuse(BEHIND.into());
            }
            return;
        }
        let near = by.at.is_none() && held.is_none();
        self.there(by, Deep { square, ..deep }, if near { Aim::default } else { Aim::exact });
        if let Some(space) = self.space.as_mut().filter(|_| !by.take) {
            space.held = held.and_then(|(_, axis)| rail(&frame, &deep, axis));
        }
    }

    /// The place under the pointer on the height nearest to the eye where lines go all round it, and no solid hides it.
    fn enclosed(&mut self, by: &Sighted, frame: &Frame) -> Option<Deep> {
        let Frame::Plane { u, v, .. } = *frame else { return None };
        let up = u.cross(v);
        let mut heights = section::heights(&self.book, self.book.sheet(&self.sheet)?);
        if by.eye.dot(up) > 0.0 {
            heights.reverse();
        }
        heights.into_iter().find_map(|high| {
            let asked = Asked { frame, high, before: None, held: None, rises: false };
            let deep = Sighted { at: None, ..by.clone() }.on(&asked)?;
            let shows = frame.to_world(deep.at).is_some_and(|at| by.seen().shows(at + up * high));
            self.points(by, deep);
            (shows && self.tool.encloses(deep.at, &cx!(self, self.entry))).then_some(deep)
        })
    }

    /// Whether something near draws the tool's place aside there.
    fn draws_to(&mut self, by: &Sighted, deep: Deep) -> bool {
        self.points(by, deep);
        let p = self.typed_point(deep.at);
        self.places.drawn = false;
        let out = self.run(Some(&Event::Hover { p }), Aim::default());
        self.apply(out);
        self.places.drawn
    }

    /// The tool in hand sees the pointer at this place, or takes it.
    fn there(&mut self, by: &Sighted, deep: Deep, aim: fn() -> Aim) {
        self.points(by, deep);
        let p = self.typed_point(deep.at);
        if !by.take {
            let out = self.run(Some(&Event::Hover { p }), aim());
            return self.apply(out);
        }
        self.taps(deep.at, aim);
    }

    /// A tap on the drawing at this place, which was found in 3D.
    fn taps(&mut self, at: Point2, aim: impl Fn() -> Aim) {
        if let Some(why) = self.barred_at(at) {
            return self.refuse(why);
        }
        let p = self.typed_point(at);
        let begin = Event::Begin { p, count: 1, latched: false };
        for ev in [begin, Event::End { p, tap: Some(1) }, Event::Settled { count: 1, at }] {
            let out = self.run(Some(&ev), aim());
            self.apply(out);
        }
    }

    /// The step asks for a line: the one that shows there, before the solids behind it. One on another drawing brings that in hand,
    /// but where the tool holds something of this one. Whether there was a line.
    fn on_a_line(&mut self, by: &Sighted) -> bool {
        let seen = by.seen();
        let met = self.lines_at(&seen, by.hand());
        let Some(first) = met.first() else { return false };
        // Of lines that show in one place it is the one of the drawing in hand.
        let own = met.iter().find(|m| m.sheet == self.sheet && (self.tool.busy() || m.px <= first.px + 0.5));
        let Met { sheet, item, on, over, .. } = own.unwrap_or(first).clone();
        if sheet != self.sheet {
            if !by.take {
                let on = self.book.sheet(&sheet);
                let item = on.and_then(|s| Some((s, s.item(&item)?)));
                let edges = item.map(|(sheet, item)| figures::edges(&self.book, sheet, item)).unwrap_or_default();
                self.space = Some(Box::new(InSpace { edges, ..InSpace::default() }));
                return true;
            }
            if self.tool.busy() {
                let name = self.book.sheet(&self.sheet).map(|s| s.head.name.clone()).unwrap_or_default();
                self.refuse(format!("That line lies on another drawing: what is picked is on {name}"));
                return true;
            }
            self.turn_to(sheet);
        }
        let scale = by.mm_per_px * seen.eye.nearer(over);
        let high = self.book.sheet(&self.sheet).and_then(|s| section::height(s, s.item(&item)?)).unwrap_or_default();
        self.points(by, Deep { at: on, high, scale, square: None });
        if by.take {
            self.taps(on, Aim::exact);
        } else {
            let p = self.typed_point(on);
            let out = self.run(Some(&Event::Hover { p }), Aim::exact());
            self.apply(out);
        }
        true
    }

    /// What was picked in the view goes to the active tool as its reference.
    fn plane_reference(&mut self, by: &Sighted, pick: crate::tool::PlanePick) {
        use crate::tool::{Act, PlanePick};
        if let Some(why) = by.reference.as_ref().and_then(Value::as_str) {
            return self.refuse(why.into());
        }
        let act = match pick {
            PlanePick::Face | PlanePick::FaceWithGuide => {
                by.reference.as_ref().and_then(|v| Frame::read(v.get("frame").unwrap_or(v)).ok()).map(Act::Plane)
            }
            PlanePick::Edge => by.reference.as_ref().and_then(|v| FromJson::read(v).ok()).map(Act::Edge),
            PlanePick::Point => by
                .at
                .or_else(|| {
                    let ground = Frame::plan(Point3::ORIGIN);
                    let deep = by.on(&Asked { frame: &ground, high: 0.0, before: None, held: None, rises: false })?;
                    ground.to_world(deep.at)
                })
                .map(Act::Position),
        };
        let Some(act) = act else { return self.refuse("Pick a reference in the current view".into()) };
        let guide = by.reference.as_ref().filter(|_| pick == PlanePick::FaceWithGuide).and_then(|v| v.get("guide"));
        self.refers_to(&act, guide.and_then(|g| Vec::read(g).ok()));
    }

    /// The active tool takes this reference. A figure it makes opens, with these lines of its face as a guide.
    pub(super) fn refers_to(&mut self, act: &crate::tool::Act, guide: Option<Vec<[Point2; 2]>>) {
        use ludwig_book::edit::Edit;
        let out = self.tell(act);
        let made = match &out.edits[..] {
            [Edit::AddSheet { id, .. }] => Some(id.clone()),
            _ => None,
        };
        let revision = self.revision;
        self.apply(out);
        if let Some(id) = made.filter(|_| self.revision != revision) {
            self.turn_to(id);
            self.in_space = false;
            if let Some(lines) = guide
                && let Some(bounds) = ludwig_book::hit::Bounds::of(lines.iter().flatten().copied())
            {
                self.fit(bounds);
                self.scene.face_guide(&self.sheet, lines, 1.0 / self.view.px_per_unit);
                self.scene.sync(&self.book, &self.sheet, &mut self.cache);
            }
            if let Err(why) = self.set_mode(ludwig_ops::modes::Mode::Design.id()) {
                self.refuse(why.to_string());
            }
        }
    }

    /// The place under the pointer on the ground, where the grid lies, as a point of the plan in hand; none where no plan is.
    fn ground(&self, by: &Sighted) -> Option<(Deep, Point2)> {
        let Some(Anchor::View { frame, .. }) = self.book.sheet(&self.sheet).map(|s| &s.head.anchor) else {
            return None;
        };
        let ground = Frame::plan(Point3::default());
        let deep = by.on(&Asked { frame: &ground, high: 0.0, before: None, held: None, rises: false })?;
        let at = frame.from_world(ground.to_world(deep.at)?).filter(|_| frame.is_plan())?;
        Some((deep, at))
    }

    /// Lines of the grid are in hand: they go to the pointer, or are left there.
    fn slides(&mut self, by: &Sighted) {
        let Some((deep, at)) = self.ground(by) else {
            if by.take {
                self.refuse(NO_PLAN.into());
            }
            return;
        };
        self.points(by, Deep { at, high: 0.0, ..deep });
        let (p, aim) = (self.typed_point(at), || by.aim());
        if by.take {
            self.feed(Event::Begin { p, count: 1, latched: false }, aim());
            self.feed(Event::End { p, tap: Some(1) }, aim());
        } else {
            self.feed(Event::Hover { p }, aim());
        }
    }

    /// A press on a line of the grid or on its name, or a drag that began there.
    fn on_line(&mut self, by: &Sighted, press: Press) {
        // To choose a line its name is enough.
        let named = matches!(press, Press::Tap | Press::More).then(|| {
            let at = Point2::default();
            (Deep { at, high: 0.0, scale: by.mm_per_px, square: None }, at)
        });
        let Some((deep, at)) = self.ground(by).or(named) else {
            // Beyond the horizon a drag waits where it was.
            return match press {
                Press::Drop | Press::Leave => self.feed(Event::Cancel, Aim::default()),
                Press::Hold if !self.on_plan() => self.refuse(NO_PLAN.into()),
                _ => {}
            };
        };
        self.points(by, Deep { at, high: 0.0, ..deep });
        let mut p = self.typed_point(at);
        p.mods.shift = press == Press::More;
        let begin = Event::Begin { p, count: 1, latched: false };
        match press {
            Press::Tap | Press::More => {
                self.feed(begin, Aim::default());
                self.feed(Event::End { p, tap: Some(1) }, Aim::default());
            }
            Press::Hold => self.feed(begin, Aim::default()),
            Press::Drag => self.feed(Event::Move { p }, by.aim()),
            Press::Drop => self.feed(Event::End { p, tap: None }, by.aim()),
            Press::Leave => self.feed(Event::Cancel, Aim::default()),
        }
    }

    fn on_plan(&self) -> bool {
        let anchor = self.book.sheet(&self.sheet).map(|s| &s.head.anchor);
        matches!(anchor, Some(Anchor::View { frame, .. }) if frame.is_plan())
    }

    fn points(&mut self, by: &Sighted, deep: Deep) {
        self.release();
        self.places.see(deep, by.hand());
    }
}
