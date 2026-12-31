//! The desk: the instruments laid over the sheets, top last, each kind at most once.
//!
//! A press anywhere on an instrument's body moves it without turning it (parallel motion); there is no move key. A
//! press on its grip's ring turns it about its centre mark, as finely as the hand goes, but for a light catch at level and
//! plumb, or with Shift by steps of 15°; a second finger while one holds it turns, moves and sizes it with both. A drag on its size knob sizes
//! it about the centre mark, through its steps with Alt ([`super::size`]). An instrument whose mm are of glass begins
//! at nine tenths of the view, until the person gives it a size of their own (D20). The mark starts on the
//! instrument's pivot and drags anywhere, on or off it; a double tap puts it back. The pressed instrument comes to
//! the top. A stroke that starts on paper within the band of an edge is held to that edge ([`Desk::capture`]); a
//! press inside a body never draws.

use super::edge::{self, Edge, Held};
use super::form::{Form, Sizing};
use super::handles;
use super::look::{self, Coat, Look, Posed, Shown};
use super::{Kind, Place, Pose, Scope, size};
use crate::gesture::Mods;
use crate::table::Table;
use crate::{Dir2, Point2, Vec2};
use ludwig_book::json::{Error, Fields, FromJson, Out, ToJson, Value};
use ludwig_book::model::Guide;
use ludwig_math::angle;
use ludwig_math::tol::RESOLUTION;

/// The share of the view an instrument begins at, along the side it fills first.
const FILL: f64 = 0.9;

/// How near level or plumb, px, a hand that turns an instrument catches it: so little that it can be laid on a line of a perspective
/// that is all but level (V297). It was 8°, wherever the hand was.
const CATCH_PX: f64 = 3.0;

/// A step holds the nearest direction. Free rotation catches only an axis within a few pixels.
fn settled(dir: Dir2, step: Option<u32>, reach: f64) -> Dir2 {
    if let Some(step) = step {
        let n = (angle::degrees(dir.vec()) / f64::from(step)).round() as i32;
        return angle::degree(n * step as i32);
    }
    let near = angle::nearest_15(dir);
    let axis = near.x() == 0.0 || near.y() == 0.0;
    if axis && dir.vec().cross(near.vec()).abs() * reach <= CATCH_PX { near } else { dir }
}

/// One instrument on the desk, or put away as it lay.
#[derive(Clone, Debug)]
struct Laid {
    kind: Kind,
    pose: Pose,
    form: Form,
    /// The centre mark in instrument mm, where the person put it; on the form's pivot until then.
    centre: Option<Point2>,
    /// Its size is one the person chose: laid out again it keeps it, and does not fit the view.
    own: bool,
}

impl Laid {
    fn new(kind: Kind, pose: Pose, size: f64, centre: Option<Point2>, own: bool) -> Laid {
        Laid { kind, pose, form: Form::sized(kind, size), centre, own }
    }

    /// Makes it in another size, its centre mark at the same place on it.
    fn remake(&mut self, size: f64) {
        let form = Form::sized(self.kind, size);
        self.centre = self.centre.map(|c| form.at_share(self.form.share(c)));
        self.form = form;
    }

    /// Makes it the largest that covers no more than nine tenths of the `room` either way, as it is turned. What it
    /// covers grows with its size and a fixed part beside (a rule's width), so the share is taken again until it holds.
    fn fit(&mut self, room: Vec2, scope: &Scope) {
        let place = self.pose.place(scope.k(self.form.sizing));
        let mut size = 1.0;
        for _ in 0..24 {
            let Box2(lo, hi) = extent(&Form::sized(self.kind, size), &place);
            size = (size * FILL * (room.x / (hi.x - lo.x)).min(room.y / (hi.y - lo.y))).clamp(0.1, 10.0);
        }
        self.remake(size::snap(self.kind, size, true));
    }
}

fn mark(parts: Vec<ludwig_book::paint::Part>) -> Coat {
    Coat { look: Look::Mark, parts }
}

/// A box on the sheet, low and high corners.
#[derive(Clone, Copy, Debug)]
struct Box2(Point2, Point2);

impl Box2 {
    /// The least move that brings the box whole into `seen`; along a side longer than the view, none.
    fn shift_into(&self, seen: &Box2) -> Vec2 {
        let along = |lo: f64, hi: f64, from: f64, to: f64| {
            if hi - lo > to - from { 0.0 } else { (from - lo).max(0.0) + (to - hi).min(0.0) }
        };
        Vec2::new(along(self.0.x, self.1.x, seen.0.x, seen.1.x), along(self.0.y, self.1.y, seen.0.y, seen.1.y))
    }
}

/// The box an instrument covers on the sheet.
fn extent(form: &Form, place: &Place) -> Box2 {
    let (lo, hi) = form.bounds();
    let c = [lo, Point2::new(hi.x, lo.y), hi, Point2::new(lo.x, hi.y)].map(|p| place.sheet(p));
    let min = c.iter().fold(c[0], |a, p| Point2::new(a.x.min(p.x), a.y.min(p.y)));
    let max = c.iter().fold(c[0], |a, p| Point2::new(a.x.max(p.x), a.y.max(p.y)));
    Box2(min, max)
}

/// What a press holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grab {
    /// The body: moves it, `last` the pointer's last sheet point.
    Move { id: u32, kind: Kind, last: Point2, touch: bool },
    /// The grip: turns it about its centre mark; `from` the pointer's direction from the mark at the press, `dir`
    /// the instrument's then.
    Turn { id: u32, kind: Kind, from: Dir2, dir: Dir2 },
    /// Two fingers: `a` and `b` their ids and points; the instrument's direction, `size` and their `span` (b − a) at
    /// the second press, and their midpoint then, `mid`, as a share of the instrument ([`Form::share`]).
    Two { a: (u32, Point2), b: (u32, Point2), kind: Kind, dir: Dir2, size: f64, span: Vec2, mid: Vec2 },
    /// The size knob: resizes it about its centre mark; `from` the pointer's distance from the mark at the press,
    /// `size` the instrument's then.
    Size { id: u32, kind: Kind, from: f64, size: f64 },
    /// The centre mark: drags it alone, `delta` from the pointer to the mark at the press.
    Centre { id: u32, kind: Kind, delta: Vec2 },
}

/// The part of an instrument a point is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On {
    Body,
    Grip,
    Knob,
    Centre,
}

/// An instrument as a preference keeps it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeskRecord {
    pub kind: Kind,
    pub at: Point2,
    /// The instrument's axis as stored; a pose reads it back ([`Pose::read`]).
    pub dir: Vec2,
    /// On the desk, else on the shelf (put away where it lay).
    pub out: bool,
    /// Its size ([`super::size`]), kept only when not 1 or the person's own.
    pub size: f64,
    /// The person chose the size; else it fits the view it is laid out in.
    pub own: bool,
    /// The centre mark in instrument mm, when the person moved it.
    pub centre: Option<Point2>,
}

#[derive(Clone, Debug, Default)]
pub struct Desk {
    laid: Vec<Laid>,
    /// Put away, each as it lay.
    shelf: Table<Kind, Laid>,
    grab: Option<Grab>,
}

impl Desk {
    pub fn is_empty(&self) -> bool {
        self.laid.is_empty()
    }

    /// The kinds on the desk, bottom to top.
    pub fn kinds(&self) -> impl Iterator<Item = Kind> + '_ {
        self.laid.iter().map(|l| l.kind)
    }

    pub fn has(&self, kind: Kind) -> bool {
        self.laid.iter().any(|l| l.kind == kind)
    }

    pub fn grab(&self) -> Option<Grab> {
        self.grab
    }

    /// Puts an instrument's centre mark back on its pivot. Returns whether it is out.
    pub fn recentre(&mut self, kind: Kind) -> bool {
        let Some(l) = self.laid.iter_mut().find(|l| l.kind == kind) else { return false };
        l.centre = None;
        true
    }

    fn find(&self, kind: Kind) -> Option<&Laid> {
        self.laid.iter().find(|l| l.kind == kind)
    }

    /// Where a laid instrument turns and sizes about, in its mm: the centre mark.
    fn centre(l: &Laid) -> Point2 {
        l.centre.unwrap_or(l.form.pivot)
    }

    /// Moves a laid instrument so its centre mark lies on the sheet point `at`.
    fn pin(l: &mut Laid, at: Point2, scope: &Scope) {
        let after = Pose { at: Point2::ORIGIN, dir: l.pose.dir }.place(scope.k(l.form.sizing));
        l.pose.at = at - after.vector(Self::centre(l).to_vec());
    }

    /// Turns a laid instrument to `dir` about its centre mark, which stays where it is.
    fn turn_to(l: &mut Laid, dir: Dir2, scope: &Scope) {
        let at = Self::place(l, scope).sheet(Self::centre(l));
        l.pose.dir = dir;
        Self::pin(l, at, scope);
    }

    /// Remakes an instrument in a size about its centre mark, which stays where it is on the sheet and, scaled with
    /// the size, on the instrument. Returns whether it is out.
    pub fn resize(&mut self, kind: Kind, size: f64, scope: &Scope) -> bool {
        let Some(size) = size::read(kind, size) else { return false };
        let Some(l) = self.laid.iter_mut().find(|l| l.kind == kind) else { return false };
        let at = Self::place(l, scope).sheet(Self::centre(l));
        l.remake(size);
        l.own = true;
        Self::pin(l, at, scope);
        true
    }

    /// Forgets the size a person gave an instrument: laid out next, it fits the view.
    pub fn unsize(&mut self, kind: Kind) {
        if let Some(l) = self.laid.iter_mut().find(|l| l.kind == kind) {
            l.own = false;
        }
    }

    /// Turns an instrument back level, its own x along the sheet's, about its centre mark. Returns whether it is out.
    pub fn level(&mut self, kind: Kind, scope: &Scope) -> bool {
        let Some(l) = self.laid.iter_mut().find(|l| l.kind == kind) else { return false };
        Self::turn_to(l, Dir2::X, scope);
        true
    }

    fn place(l: &Laid, scope: &Scope) -> Place {
        l.pose.place(scope.k(l.form.sizing))
    }

    /// Lays an instrument out on top; one already out comes to the top. Unless the person sized it, it fits `seen`
    /// (the sheet's visible rectangle, low and high corners). It lies where it lay when that is in `seen` and its size
    /// is as it was, else at its last angle with its body centred on `centre`; either way it is moved as little as
    /// brings it whole into view.
    pub fn lay(&mut self, kind: Kind, centre: Point2, seen: (Point2, Point2), scope: &Scope) {
        self.remove(kind);
        let last = self.shelf.take(kind);
        let inside = |p: Point2| p.x >= seen.0.x && p.x <= seen.1.x && p.y >= seen.0.y && p.y <= seen.1.y;
        let mut there = last.as_ref().is_some_and(|l| inside(l.pose.at));
        let mut l = last.unwrap_or_else(|| Laid::new(kind, Pose { at: centre, dir: Dir2::X }, 1.0, None, false));
        if !l.own && l.form.sizing == Sizing::Glass {
            let was = l.form.size;
            l.fit(seen.1 - seen.0, scope);
            there &= l.form.size == was;
        }
        if !there {
            l.pose.at = Point2::ORIGIN;
            let (lo, hi) = l.form.bounds();
            l.pose.at = centre - Self::place(&l, scope).sheet(lo.lerp(hi, 0.5)).to_vec();
        }
        l.pose.at = l.pose.at + extent(&l.form, &Self::place(&l, scope)).shift_into(&Box2(seen.0, seen.1));
        self.laid.push(l);
    }

    /// Whether an instrument is out and some of it in `seen`.
    pub fn in_view(&self, kind: Kind, seen: (Point2, Point2), scope: &Scope) -> bool {
        self.find(kind).is_some_and(|l| {
            let Box2(lo, hi) = extent(&l.form, &Self::place(l, scope));
            lo.x < seen.1.x && hi.x > seen.0.x && lo.y < seen.1.y && hi.y > seen.0.y
        })
    }

    /// Takes an instrument off the desk; it keeps its pose for the next time. Returns whether it was out.
    pub fn remove(&mut self, kind: Kind) -> bool {
        let Some(i) = self.laid.iter().position(|l| l.kind == kind) else { return false };
        let l = self.laid.remove(i);
        self.shelf.insert(kind, l);
        self.grab = None;
        true
    }

    /// The instrument a sheet point is on, top first, and the part.
    pub fn hit(&self, p: Point2, scope: &Scope) -> Option<(Kind, On)> {
        self.laid.iter().rev().find_map(|l| {
            let local = Self::place(l, scope).local(p);
            if local.distance(Self::centre(l)) <= handles::CENTRE_MM {
                return Some((l.kind, On::Centre));
            }
            let (g, r) = l.form.grip;
            if local.distance(g) <= r {
                return Some((l.kind, On::Grip));
            }
            if let Some((c, h)) = l.form.knob
                && (local.x - c.x).abs().max((local.y - c.y).abs()) <= h
            {
                return Some((l.kind, On::Knob));
            }
            let on_piece = l.form.pieces.iter().any(|rings| inside(rings, local));
            let on_metal = l.form.metal.iter().any(|m| inside(&m.rings, local));
            let on_lens = l.form.lenses.iter().any(|g| local.distance(g.c) <= g.r);
            (on_piece || on_metal || on_lens).then_some((l.kind, On::Body))
        })
    }

    /// A press at a sheet point: takes it if it is on an instrument (or is a second finger on a held one).
    pub fn press(&mut self, id: u32, p: Point2, touch: bool, scope: &Scope) -> bool {
        if let Some(Grab::Move { id: a, kind, last, touch: true }) = self.grab
            && touch
            && id != a
        {
            let Some(l) = self.find(kind) else { return false };
            let mid = l.form.share(Self::place(l, scope).local(last.lerp(p, 0.5)));
            let (dir, size) = (l.pose.dir, l.form.size);
            self.grab = Some(Grab::Two { a: (a, last), b: (id, p), kind, dir, size, span: p - last, mid });
            return true;
        }
        if self.grab.is_some() {
            return false;
        }
        let Some((kind, on)) = self.hit(p, scope) else { return false };
        let i = self.laid.iter().position(|l| l.kind == kind).expect("a hit is laid");
        let l = self.laid.remove(i);
        self.laid.push(l); // to the top
        let l = self.laid.last().expect("just pushed");
        let at = Self::place(l, scope).sheet(Self::centre(l));
        self.grab = Some(match on {
            On::Grip => Grab::Turn { id, kind, from: Dir2::new(p - at).unwrap_or(l.pose.dir), dir: l.pose.dir },
            On::Knob => Grab::Size { id, kind, from: p.distance(at).max(1e-9), size: l.form.size },
            On::Body => Grab::Move { id, kind, last: p, touch },
            On::Centre => Grab::Centre { id, kind, delta: at - p },
        });
        true
    }

    /// The pointer `id`, at a sheet point, takes the centre mark of the top instrument, however far from it.
    pub fn press_centre(&mut self, id: u32, p: Point2, scope: &Scope) -> bool {
        let Some(l) = self.laid.last().filter(|_| self.grab.is_none()) else { return false };
        let kind = l.kind;
        let delta = Self::place(l, scope).sheet(Self::centre(l)) - p;
        self.grab = Some(Grab::Centre { id, kind, delta });
        true
    }

    /// A held pointer moves; returns whether the desk had it. Alt sizes past the standard sizes, Shift turns by steps of 15°.
    pub fn drag(&mut self, id: u32, p: Point2, mods: Mods, scope: &Scope) -> bool {
        self.drag_by(id, p, mods, scope, mods.shift.then_some(15))
    }

    /// The pad supplies the angle step for both the grip and a two-finger turn.
    pub(crate) fn drag_by(&mut self, id: u32, p: Point2, mods: Mods, scope: &Scope, step: Option<u32>) -> bool {
        let Some(grab) = self.grab else { return false };
        match grab {
            Grab::Centre { id: g, kind, delta } if g == id => {
                let Some(l) = self.laid.iter_mut().find(|l| l.kind == kind) else { return true };
                l.centre = Some(Self::place(l, scope).local(p + delta));
            }
            Grab::Move { id: g, kind, last, touch } if g == id => {
                if let Some(l) = self.laid.iter_mut().find(|l| l.kind == kind) {
                    l.pose.at = l.pose.at + (p - last);
                }
                self.grab = Some(Grab::Move { id, kind, last: p, touch });
            }
            Grab::Turn { id: g, kind, from, dir } if g == id => {
                let Some(l) = self.laid.iter_mut().find(|l| l.kind == kind) else { return true };
                let at = Self::place(l, scope).sheet(Self::centre(l));
                let Some(now) = Dir2::new(p - at) else { return true };
                let to = angle::turn(dir, angle::turn_between(from, now));
                Self::turn_to(l, settled(to, step, p.distance(at) / scope.units_per_px), scope);
            }
            Grab::Size { id: g, kind, from, size } if g == id => {
                let Some(l) = self.find(kind) else { return true };
                let at = Self::place(l, scope).sheet(Self::centre(l));
                let to = size::snap(kind, size * p.distance(at) / from, !mods.alt);
                if to != l.form.size {
                    self.resize(kind, to, scope);
                }
            }
            Grab::Two { a, b, kind, dir, size, span, mid } if a.0 == id || b.0 == id => {
                let (a, b) = if a.0 == id { ((id, p), b) } else { (a, (id, p)) };
                self.grab = Some(Grab::Two { a, b, kind, dir, size, span, mid });
                let (Some(u0), Some(u1)) = (Dir2::new(span), Dir2::new(b.1 - a.1)) else { return true };
                let by = size::spread(b.1.distance(a.1) / span.length());
                let to = if by == 1.0 { size } else { size::snap(kind, size * by, true) };
                if self.find(kind).is_some_and(|l| l.form.size != to) {
                    self.resize(kind, to, scope);
                }
                let Some(l) = self.laid.iter_mut().find(|l| l.kind == kind) else { return true };
                let to = angle::turn(dir, angle::turn_between(u0, u1));
                let reach = b.1.distance(a.1) / scope.units_per_px / 2.0;
                l.pose = Pose { at: Point2::ORIGIN, dir: settled(to, step, reach) };
                l.pose.at = a.1.lerp(b.1, 0.5) - Self::place(l, scope).sheet(l.form.at_share(mid)).to_vec();
            }
            _ => return false,
        }
        true
    }

    /// A held pointer lifts; returns whether the desk had it. One finger of two keeps moving it.
    pub fn release(&mut self, id: u32) -> bool {
        match self.grab {
            Some(
                Grab::Move { id: g, .. }
                | Grab::Turn { id: g, .. }
                | Grab::Size { id: g, .. }
                | Grab::Centre { id: g, .. },
            ) if g == id => self.grab = None,
            Some(Grab::Two { a, b, kind, .. }) if a.0 == id || b.0 == id => {
                let (keep, at) = if a.0 == id { b } else { a };
                self.grab = Some(Grab::Move { id: keep, kind, last: at, touch: true });
            }
            _ => return false,
        }
        true
    }

    /// Lets go of whatever is held.
    pub fn drop_grab(&mut self) {
        self.grab = None;
    }

    /// The edge a stroke starting at `p` is held to: the protractor's ray centre first, then the nearest edge within
    /// the band. The band continues halfway into the top instrument body so a finger can find an edge from either
    /// side. The centre mark gives way to both: a drawing tool draws there, and Select drags the mark.
    pub fn capture(&self, p: Point2, band_px: f64, scope: &Scope) -> Option<Held> {
        let px = |l: &Laid| scope.units_per_px / Self::place(l, scope).k;
        let hit = self.hit(p, scope).map(|(k, on)| (k, if on == On::Centre { On::Body } else { on }));
        if hit.is_some_and(|(_, on)| on != On::Body) {
            return None;
        }
        for l in self.laid.iter().rev() {
            let place = Self::place(l, scope);
            for e in &l.form.edges {
                if let Edge::Rays { c } = *e
                    && place.local(p).distance(c) <= band_px * px(l)
                {
                    return Some(Held::Ray { from: place.sheet(c), frame: place.dir, fine: true, dir: None });
                }
            }
        }
        let mut best: Option<(f64, Held)> = None;
        for l in &self.laid {
            let local = Self::place(l, scope).local(p);
            for (i, e) in l.form.edges.iter().enumerate() {
                if matches!(e, Edge::Rays { .. }) {
                    continue;
                }
                let d = e.distance(local) / px(l);
                // A lens remains draggable in its middle. The clear side of its inset rim draws.
                let open = hit.is_none()
                    || hit == Some((l.kind, On::Body))
                        && (d <= band_px * 0.5
                            || matches!(*e, Edge::Arc { c, r, inset: true, .. } if local.distance(c) <= r));
                if open && d <= band_px && best.is_none_or(|(b, _)| d <= b) {
                    best = Some((d, Held::Edge { kind: l.kind, edge: i }));
                }
            }
        }
        best.map(|(_, h)| h)
    }

    /// Where a stroke from `a` to `b` first meets a lens, as its share of the way (0 when `a` is on one), the lenses
    /// of `own`, the instrument the stroke is held to, left out. A lens stops the pen: drawn through, the pen would
    /// land where the sheet is, not where the lens shows it (D10).
    pub fn lens_cut(&self, a: Point2, b: Point2, own: Option<Kind>, scope: &Scope) -> Option<f64> {
        let mut first: Option<f64> = None;
        for l in self.laid.iter().filter(|l| Some(l.kind) != own) {
            let place = Self::place(l, scope);
            let (a, b) = (place.local(a), place.local(b));
            for t in l.form.lenses.iter().filter_map(|g| meets(a, b, g.c, g.r)) {
                first = Some(first.map_or(t, |f| f.min(t)));
            }
        }
        first
    }

    pub(crate) fn edge(&self, held: &Held, scope: &Scope) -> Option<(Edge, Place)> {
        let Held::Edge { kind, edge } = *held else { return None };
        let l = self.find(kind)?;
        Some((*l.form.edges.get(edge)?, Self::place(l, scope)))
    }

    /// The edge a held stroke goes on along, with the corner in the instrument's mm: the pen, last held at `last`, is
    /// `far_px` along it from the corner and nearer to it than to its own `edge`. The corner must be as near as that
    /// to where the pen was held, so no tremor at a sharp tip jumps across.
    pub(crate) fn turn(
        &self,
        held: &Held,
        (edge, place): &(Edge, Place),
        [last, p]: [Point2; 2],
        far_px: f64,
        scope: &Scope,
    ) -> Option<(Held, Edge, Point2)> {
        let Held::Edge { kind, .. } = *held else { return None };
        let far = far_px * scope.units_per_px / place.k;
        let (last, p) = (place.local(last), place.local(p));
        let foot = edge.project(p);
        let mut best: Option<(f64, (Held, Edge, Point2))> = None;
        for corner in edge.ends()? {
            if foot.distance(corner).min(last.distance(corner)) > far {
                continue;
            }
            for (i, e) in self.find(kind)?.form.edges.iter().enumerate() {
                let meets = e.ends().is_some_and(|ends| ends.iter().any(|q| q.distance(corner) < RESOLUTION));
                let (at, d) = (e.project(p), e.distance(p));
                let nearer = d < best.map_or(p.distance(foot), |(b, _)| b);
                if meets && e != edge && e.inset() == edge.inset() && nearer && at.distance(corner) >= far {
                    best = Some((d, (Held::Edge { kind, edge: i }, *e, corner)));
                }
            }
        }
        best.map(|(_, next)| next)
    }

    /// Where a held pen point goes, with the points to put before it on a round edge (from the previous one).
    pub fn guide_point(
        &self,
        held: &mut Held,
        prev: Option<Point2>,
        p: Point2,
        scope: &Scope,
    ) -> (Vec<Point2>, Point2) {
        if let Held::Ray { .. } = held {
            return (Vec::new(), held.ray(p, scope.units_per_px));
        }
        let Some((e, place)) = self.edge(held, scope) else { return (Vec::new(), p) };
        let at = place.sheet(e.project(place.local(p)));
        let before = prev.map(|a| edge::fill(&e, &place, a, at)).unwrap_or_default();
        (before, at)
    }

    /// What a stroke held this way records.
    pub fn guide(&self, held: &Held, scope: &Scope) -> Guide {
        match held {
            Held::Ray { .. } => held.ray_guide().unwrap_or(Guide::Hand),
            Held::Edge { .. } => self.edge(held, scope).map_or(Guide::Hand, |(e, place)| e.guide(&place)),
        }
    }

    /// The instruments as the painter places them, bottom to top.
    pub fn posed(&self, scope: &Scope) -> Vec<Posed> {
        let posed = |l: &Laid| {
            let place = Self::place(l, scope);
            Posed { code: l.kind.code(), at: place.at, axis: place.dir, k: place.k }
        };
        self.laid.iter().map(posed).collect()
    }

    /// The forms on the desk, bottom to top.
    pub fn forms(&self) -> impl Iterator<Item = &Form> + '_ {
        self.laid.iter().map(|l| &l.form)
    }

    /// What is pointed out over the desk: the held or hovered edge, and the angle of an instrument being turned or
    /// the size of one being resized.
    pub fn marks(&self, scope: &Scope, held: Option<&Held>) -> Vec<Shown> {
        let mut out = Vec::new();
        for l in &self.laid {
            let (place, px) = (Self::place(l, scope), scope.units_per_px);
            let mut parts =
                vec![handles::ring(l.form.grip.0, &place, px), handles::centre(Self::centre(l), &place, px)];
            if let Some((c, h)) = l.form.knob {
                parts.push(handles::size(c, h, &place, px));
            }
            out.push(Shown { code: l.kind.code(), at: l.pose.at, coats: vec![mark(parts)] });
        }
        if let (Some((e, place)), Some(Held::Edge { kind, .. })) = (held.and_then(|h| self.edge(h, scope)), held) {
            let parts = vec![look::held(&e, &place, scope.units_per_px)];
            out.push(Shown { code: kind.code(), at: place.at, coats: vec![mark(parts)] });
        }
        if let Some(Grab::Turn { kind, .. } | Grab::Two { kind, .. }) = self.grab
            && let Some(l) = self.find(kind)
        {
            let place = Self::place(l, scope);
            let parts = look::chip(place.sheet(l.form.grip.0), &look::degrees(l.pose.dir), scope.units_per_px);
            out.push(Shown { code: kind.code(), at: place.at, coats: vec![mark(parts)] });
        }
        if let Some(Grab::Size { kind, .. } | Grab::Two { kind, .. }) = self.grab
            && let Some(l) = self.find(kind)
            && let Some((c, _)) = l.form.knob
        {
            let place = Self::place(l, scope);
            let parts = look::chip(place.sheet(c), &size::text(kind, l.form.size), scope.units_per_px);
            out.push(Shown { code: kind.code(), at: place.at, coats: vec![mark(parts)] });
        }
        out
    }

    /// The desk and shelf as preferences keep them, desk bottom to top first.
    pub fn records(&self) -> Vec<DeskRecord> {
        let record = |l: &Laid, out| {
            let (at, dir, size) = (l.pose.at, l.pose.dir.vec(), l.form.size);
            DeskRecord { kind: l.kind, at, dir, out, size, own: l.own, centre: l.centre }
        };
        let shelf = self.shelf.iter().map(|(_, l)| record(l, false));
        self.laid.iter().map(|l| record(l, true)).chain(shelf).collect()
    }

    /// A desk from preferences; records that are not valid are left out.
    pub fn from_records(records: &[DeskRecord]) -> Desk {
        let mut desk = Desk::default();
        for r in records {
            let Some(pose) = Pose::read(r.at, r.dir) else { continue };
            if desk.has(r.kind) || desk.shelf.contains(r.kind) {
                continue;
            }
            let size = size::read(r.kind, r.size).unwrap_or(1.0);
            let l = Laid::new(r.kind, pose, size, r.centre.filter(|c| c.is_finite()), r.own);
            if r.out {
                desk.laid.push(l);
            } else {
                desk.shelf.insert(r.kind, l);
            }
        }
        desk
    }
}

/// The share of the way from `a` to `b` where it first enters the open disc of radius `r` about `c`: 0 when `a` is
/// inside, none when it only grazes the circle or leaves it. The nearer root is taken in the form that does not
/// cancel, so a point just outside the circle keeps its digits.
fn meets(a: Point2, b: Point2, c: Point2, r: f64) -> Option<f64> {
    let (d, f) = (b - a, a - c);
    let k = f.dot(f) - r * r;
    if k < 0.0 {
        return Some(0.0);
    }
    let (dd, fd) = (d.dot(d), f.dot(d));
    let disc = fd * fd - dd * k;
    if fd >= 0.0 || disc <= 0.0 {
        return None;
    }
    let t = k / (disc.sqrt() - fd);
    (t <= 1.0).then_some(t)
}

/// Whether a point is inside rings filled even-odd.
fn inside(rings: &[Vec<Point2>], p: Point2) -> bool {
    ludwig_math::area::even_odd(rings.iter().map(Vec::as_slice), p)
}

impl ToJson for DeskRecord {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("kind", &self.kind)
            .field("at", &self.at)
            .field("dir", &self.dir)
            .field("out", &self.out)
            .field_if(self.own || self.size != 1.0, "size", &self.size)
            .field_if(!self.own && self.size != 1.0, "fit", &true)
            .field_if(self.centre.is_some(), "centre", &self.centre);
    }
}

impl FromJson for DeskRecord {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let (kind, at, dir, out) = (f.req("kind")?, f.req("at")?, f.req("dir")?, f.req("out")?);
        // A record from before sizes fitted the view has a size only where the person chose one.
        let size: Option<f64> = f.opt("size")?;
        let own = size.is_some() && !f.or("fit", false)?;
        Ok(Self { kind, at, dir, out, size: size.unwrap_or(1.0), own, centre: f.opt("centre")? })
    }
}

#[cfg(test)]
mod tests;
