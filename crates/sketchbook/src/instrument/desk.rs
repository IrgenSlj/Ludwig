//! The desk: the instruments laid over the sheets, top last, each kind at most once.
//!
//! A press anywhere on an instrument's body moves it without turning it (parallel motion); there is no move key. A
//! press on its grip's ring turns it about its centre mark, settling on 15° steps within 2° and on level and plumb
//! within 8°; a second finger while one holds it turns and moves it with both. A drag on the size knob of the
//! protractor or the template steps it through its sizes about the centre mark, freely with Alt ([`super::size`]).
//! The mark starts on the instrument's pivot and drags anywhere, on or off it; a double tap puts it back. The pressed
//! instrument comes to the top. A stroke that starts on paper within the band of an edge is held to that edge
//! ([`Desk::capture`]); a press inside a body never draws.

use super::edge::{self, Edge, Held};
use super::form::Form;
use super::handles;
use super::look::{self, Coat, Look, Posed, Shown};
use super::{Kind, Place, Pose, Scope, size};
use crate::table::Table;
use crate::{Dir2, Point2, Vec2};
use ludwig_book::json::{Error, Fields, FromJson, Out, ToJson, Value};
use ludwig_book::model::Guide;
use ludwig_math::angle;

/// One instrument on the desk.
#[derive(Clone, Debug)]
struct Laid {
    kind: Kind,
    pose: Pose,
    form: Form,
    /// The centre mark in instrument mm, where the person put it; on the form's pivot until then.
    centre: Option<Point2>,
}

fn mark(parts: Vec<ludwig_book::paint::Part>) -> Coat {
    Coat { look: Look::Mark, parts }
}

/// A box on the sheet, low and high corners.
#[derive(Clone, Copy, Debug)]
struct Box2(Point2, Point2);

impl Box2 {
    fn area(&self) -> f64 {
        (self.1.x - self.0.x).max(0.0) * (self.1.y - self.0.y).max(0.0)
    }

    fn overlap(&self, o: &Box2) -> f64 {
        Box2(
            Point2::new(self.0.x.max(o.0.x), self.0.y.max(o.0.y)),
            Point2::new(self.1.x.min(o.1.x), self.1.y.min(o.1.y)),
        )
        .area()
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

/// Where a fresh instrument may be laid: `centre`, then the eight points a quarter of the view from it, nearest
/// first (sides before corners).
fn spots(centre: Point2, seen: (Point2, Point2)) -> impl Iterator<Item = Point2> {
    let q = (seen.1 - seen.0) * 0.25;
    const STEPS: [(f64, f64); 9] = [
        (0.0, 0.0),
        (0.0, -1.0),
        (-1.0, 0.0),
        (1.0, 0.0),
        (0.0, 1.0),
        (-1.0, -1.0),
        (1.0, -1.0),
        (-1.0, 1.0),
        (1.0, 1.0),
    ];
    STEPS.into_iter().map(move |(x, y)| centre + Vec2::new(q.x * x, q.y * y))
}

/// What a press holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grab {
    /// The body: moves it, `last` the pointer's last sheet point.
    Move { id: u32, kind: Kind, last: Point2, touch: bool },
    /// The grip: turns it about its centre mark; `from` the pointer's direction from the mark at the press, `dir`
    /// the instrument's then.
    Turn { id: u32, kind: Kind, from: Dir2, dir: Dir2 },
    /// Two fingers: `a` and `b` their ids and points, `pose` and `span` (b − a) at the second press, `mid` their
    /// midpoint then in instrument mm.
    Two { a: (u32, Point2), b: (u32, Point2), kind: Kind, pose: Pose, span: Vec2, mid: Point2 },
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
    /// Its size ([`super::size`]), kept only when not 1.
    pub size: f64,
    /// The centre mark in instrument mm, when the person moved it.
    pub centre: Option<Point2>,
}

#[derive(Clone, Debug, Default)]
pub struct Desk {
    laid: Vec<Laid>,
    /// Put away: where each lay, and its size.
    shelf: Table<Kind, (Pose, f64, Option<Point2>)>,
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
        let ratio = size / l.form.size;
        l.form = Form::sized(kind, size);
        l.centre = l.centre.map(|c| Point2::ORIGIN + c.to_vec() * ratio);
        Self::pin(l, at, scope);
        true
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

    /// Lays an instrument out on top; one already out comes to the top. It lies where it lay when that is in `seen`
    /// (the sheet's visible rectangle, low and high corners); else it is laid at its last angle with its body
    /// centred on the spot in the middle of the view ([`spots`]) where it covers least of the instruments out and
    /// of the view's edge: `centre` first.
    pub fn lay(&mut self, kind: Kind, centre: Point2, seen: (Point2, Point2), scope: &Scope) {
        self.remove(kind);
        let (last, size, mark) = self.shelf.get(kind).map_or((None, 1.0, None), |&(p, s, c)| (Some(p), s, c));
        let form = Form::sized(kind, size);
        let inside = |p: Point2| p.x >= seen.0.x && p.x <= seen.1.x && p.y >= seen.0.y && p.y <= seen.1.y;
        let pose = match last {
            Some(p) if inside(p.at) => p,
            _ => {
                let dir = last.map_or(Dir2::X, |p| p.dir);
                let (lo, hi) = form.bounds();
                let place = Pose { at: Point2::ORIGIN, dir }.place(scope.k(form.sizing));
                let mid = place.vector(lo.lerp(hi, 0.5).to_vec());
                let out: Vec<Box2> = self.laid.iter().map(|l| extent(&l.form, &Self::place(l, scope))).collect();
                let cost = |at: Point2| {
                    let b = extent(&form, &Pose { at: at - mid, dir }.place(scope.k(form.sizing)));
                    let covered: f64 = out.iter().map(|o| b.overlap(o)).sum();
                    covered + (b.area() - b.overlap(&Box2(seen.0, seen.1)))
                };
                let best = spots(centre, seen).fold((centre, f64::MAX), |(at, c), s| {
                    let k = cost(s);
                    if k < c - 1e-9 { (s, k) } else { (at, c) }
                });
                Pose { at: best.0 - mid, dir }
            }
        };
        self.laid.push(Laid { kind, pose, form, centre: mark });
    }

    /// Takes an instrument off the desk; it keeps its pose for the next time. Returns whether it was out.
    pub fn remove(&mut self, kind: Kind) -> bool {
        let Some(i) = self.laid.iter().position(|l| l.kind == kind) else { return false };
        let l = self.laid.remove(i);
        self.shelf.insert(kind, (l.pose, l.form.size, l.centre));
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
            let mid = Self::place(l, scope).local(last.lerp(p, 0.5));
            self.grab = Some(Grab::Two { a: (a, last), b: (id, p), kind, pose: l.pose, span: p - last, mid });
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

    /// A held pointer moves, `free` with Alt; returns whether the desk had it.
    pub fn drag(&mut self, id: u32, p: Point2, free: bool, scope: &Scope) -> bool {
        let Some(grab) = self.grab else { return false };
        let k = |kind: Kind, desk: &Desk| desk.find(kind).map(|l| scope.k(l.form.sizing));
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
                Self::turn_to(l, angle::detent(angle::turn(dir, angle::turn_between(from, now))), scope);
            }
            Grab::Size { id: g, kind, from, size } if g == id => {
                let Some(l) = self.find(kind) else { return true };
                let at = Self::place(l, scope).sheet(Self::centre(l));
                let to = size::snap(kind, size * p.distance(at) / from, !free);
                if to != l.form.size {
                    self.resize(kind, to, scope);
                }
            }
            Grab::Two { a, b, kind, pose, span, mid } if a.0 == id || b.0 == id => {
                let (a, b) = if a.0 == id { ((id, p), b) } else { (a, (id, p)) };
                self.grab = Some(Grab::Two { a, b, kind, pose, span, mid });
                let Some(k) = k(kind, self) else { return true };
                let (Some(u0), Some(u1)) = (Dir2::new(span), Dir2::new(b.1 - a.1)) else { return true };
                let dir = angle::detent(angle::turn(pose.dir, angle::turn_between(u0, u1)));
                let after = Pose { at: Point2::ORIGIN, dir }.place(k);
                let l = self.laid.iter_mut().find(|l| l.kind == kind).expect("found above");
                l.pose = Pose { at: a.1.lerp(b.1, 0.5) - after.vector(mid.to_vec()), dir };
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
                parts.push(look::knob(c, h, &place, scope));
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
        if let Some(Grab::Size { kind, .. }) = self.grab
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
        let record =
            |kind, p: &Pose, out, size, centre| DeskRecord { kind, at: p.at, dir: p.dir.vec(), out, size, centre };
        let out = self.laid.iter().map(|l| record(l.kind, &l.pose, true, l.form.size, l.centre));
        let shelf = self.shelf.iter().filter(|(k, _)| !self.has(*k));
        out.chain(shelf.map(|(kind, (p, s, h))| record(kind, p, false, *s, *h))).collect()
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
            let centre = r.centre.filter(|c| c.is_finite());
            if r.out {
                desk.laid.push(Laid { kind: r.kind, pose, form: Form::sized(r.kind, size), centre });
            } else {
                desk.shelf.insert(r.kind, (pose, size, centre));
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
            .field_if(self.size != 1.0, "size", &self.size)
            .field_if(self.centre.is_some(), "centre", &self.centre);
    }
}

impl FromJson for DeskRecord {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let (kind, at, dir, out) = (f.req("kind")?, f.req("at")?, f.req("dir")?, f.req("out")?);
        Ok(Self { kind, at, dir, out, size: f.or("size", 1.0)?, centre: f.opt("centre")? })
    }
}

#[cfg(test)]
mod tests;
