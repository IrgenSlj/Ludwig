//! The desk: the instruments laid over the sheets, top last, each kind at most once.
//!
//! A press on an instrument's body moves it without turning it (parallel motion); a press on its grip turns it
//! about its pivot, settling on 15° steps within 2° and on level and plumb within 8°; a second finger while one
//! holds it turns and moves it with both. A drag on the size knob of the protractor or the template steps it through
//! its sizes about its pivot, freely with Alt ([`super::size`]). The pressed instrument comes to the top. A stroke
//! that starts on paper within the band of an edge is held to that edge ([`Desk::capture`]); a press inside a body
//! never draws.

use super::edge::{self, Edge, Held};
use super::form::Form;
use super::look::{self, Coat, Look, Posed, Shown};
use super::{Kind, Place, Pose, Scope, size};
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::model::Guide;
use crate::table::Table;
use crate::{Dir2, Point2, Vec2};
use ludwig_math::angle;

/// One instrument on the desk.
#[derive(Clone, Debug)]
struct Laid {
    kind: Kind,
    pose: Pose,
    form: Form,
}

fn mark(parts: Vec<crate::paint::Part>) -> Coat {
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
    /// The grip: turns it about its pivot; `from` the pointer's direction from the pivot at the press, `dir` the
    /// instrument's then.
    Turn { id: u32, kind: Kind, from: Dir2, dir: Dir2 },
    /// Two fingers: `a` and `b` their ids and points, `pose` and `span` (b − a) at the second press, `mid` their
    /// midpoint then in instrument mm.
    Two { a: (u32, Point2), b: (u32, Point2), kind: Kind, pose: Pose, span: Vec2, mid: Point2 },
    /// The size knob: resizes it about its pivot; `from` the pointer's distance from the pivot at the press, `size`
    /// the instrument's then.
    Size { id: u32, kind: Kind, from: f64, size: f64 },
}

/// The part of an instrument a point is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On {
    Body,
    Grip,
    Knob,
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
}

#[derive(Clone, Debug, Default)]
pub struct Desk {
    laid: Vec<Laid>,
    /// Put away: where each lay, and its size.
    shelf: Table<Kind, (Pose, f64)>,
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

    fn find(&self, kind: Kind) -> Option<&Laid> {
        self.laid.iter().find(|l| l.kind == kind)
    }

    /// Moves a laid instrument so its pivot lies on `pivot`.
    fn pin(l: &mut Laid, pivot: Point2, scope: &Scope) {
        let after = Pose { at: Point2::ORIGIN, dir: l.pose.dir }.place(scope.k(l.form.sizing));
        l.pose.at = pivot - after.vector(l.form.pivot.to_vec());
    }

    /// Turns a laid instrument to `dir` about its pivot, which stays where it is.
    fn turn_to(l: &mut Laid, dir: Dir2, scope: &Scope) {
        let pivot = Self::place(l, scope).sheet(l.form.pivot);
        l.pose.dir = dir;
        Self::pin(l, pivot, scope);
    }

    /// Remakes an instrument in a size about its pivot. Returns whether it is out.
    pub fn resize(&mut self, kind: Kind, size: f64, scope: &Scope) -> bool {
        let Some(l) = self.laid.iter_mut().find(|l| l.kind == kind) else { return false };
        let pivot = Self::place(l, scope).sheet(l.form.pivot);
        l.form = Form::sized(kind, size);
        Self::pin(l, pivot, scope);
        true
    }

    /// Turns an instrument back level, its own x along the sheet's, about its pivot. Returns whether it is out.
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
        let (last, size) = self.shelf.get(kind).map_or((None, 1.0), |&(p, s)| (Some(p), s));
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
        self.laid.push(Laid { kind, pose, form });
    }

    /// Takes an instrument off the desk; it keeps its pose for the next time. Returns whether it was out.
    pub fn remove(&mut self, kind: Kind) -> bool {
        let Some(i) = self.laid.iter().position(|l| l.kind == kind) else { return false };
        let l = self.laid.remove(i);
        self.shelf.insert(kind, (l.pose, l.form.size));
        self.grab = None;
        true
    }

    /// The instrument a sheet point is on, top first, and the part.
    pub fn hit(&self, p: Point2, scope: &Scope) -> Option<(Kind, On)> {
        self.laid.iter().rev().find_map(|l| {
            let local = Self::place(l, scope).local(p);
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
        let pivot = Self::place(l, scope).sheet(l.form.pivot);
        self.grab = Some(match on {
            On::Grip => Grab::Turn { id, kind, from: Dir2::new(p - pivot).unwrap_or(l.pose.dir), dir: l.pose.dir },
            On::Knob => Grab::Size { id, kind, from: p.distance(pivot).max(1e-9), size: l.form.size },
            On::Body => Grab::Move { id, kind, last: p, touch },
        });
        true
    }

    /// A held pointer moves, `free` with Alt; returns whether the desk had it.
    pub fn drag(&mut self, id: u32, p: Point2, free: bool, scope: &Scope) -> bool {
        let Some(grab) = self.grab else { return false };
        let k = |kind: Kind, desk: &Desk| desk.find(kind).map(|l| scope.k(l.form.sizing));
        match grab {
            Grab::Move { id: g, kind, last, touch } if g == id => {
                if let Some(l) = self.laid.iter_mut().find(|l| l.kind == kind) {
                    l.pose.at = l.pose.at + (p - last);
                }
                self.grab = Some(Grab::Move { id, kind, last: p, touch });
            }
            Grab::Turn { id: g, kind, from, dir } if g == id => {
                let Some(l) = self.laid.iter_mut().find(|l| l.kind == kind) else { return true };
                let pivot = Self::place(l, scope).sheet(l.form.pivot);
                let Some(now) = Dir2::new(p - pivot) else { return true };
                Self::turn_to(l, angle::detent(angle::turn(dir, angle::turn_between(from, now))), scope);
            }
            Grab::Size { id: g, kind, from, size } if g == id => {
                let Some(l) = self.find(kind) else { return true };
                let pivot = Self::place(l, scope).sheet(l.form.pivot);
                let to = size::snap(kind, size * p.distance(pivot) / from, free);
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
            Some(Grab::Move { id: g, .. } | Grab::Turn { id: g, .. } | Grab::Size { id: g, .. }) if g == id => {
                self.grab = None
            }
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

    /// The edge a stroke starting at `p` is held to: a centre mark first, then (unless `p` is on a body) the
    /// nearest edge within `band_px` screen px.
    pub fn capture(&self, p: Point2, band_px: f64, scope: &Scope) -> Option<Held> {
        let px = |l: &Laid| scope.units_per_px / Self::place(l, scope).k;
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
        if self.hit(p, scope).is_some() {
            return None;
        }
        let mut best: Option<(f64, Held)> = None;
        for l in &self.laid {
            let local = Self::place(l, scope).local(p);
            for (i, e) in l.form.edges.iter().enumerate() {
                if matches!(e, Edge::Rays { .. }) {
                    continue;
                }
                let d = e.distance(local) / px(l);
                if d <= band_px && best.is_none_or(|(b, _)| d < b) {
                    best = Some((d, Held::Edge { kind: l.kind, edge: i }));
                }
            }
        }
        best.map(|(_, h)| h)
    }

    fn edge(&self, held: &Held, scope: &Scope) -> Option<(Edge, Place)> {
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
        let record = |kind, p: &Pose, out, size| DeskRecord { kind, at: p.at, dir: p.dir.vec(), out, size };
        let out = self.laid.iter().map(|l| record(l.kind, &l.pose, true, l.form.size));
        let shelf = self.shelf.iter().filter(|(k, _)| !self.has(*k));
        out.chain(shelf.map(|(kind, (p, s))| record(kind, p, false, *s))).collect()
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
            if r.out {
                desk.laid.push(Laid { kind: r.kind, pose, form: Form::sized(r.kind, size) });
            } else {
                desk.shelf.insert(r.kind, (pose, size));
            }
        }
        desk
    }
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
            .field_if(self.size != 1.0, "size", &self.size);
    }
}

impl FromJson for DeskRecord {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let (kind, at, dir, out) = (f.req("kind")?, f.req("at")?, f.req("dir")?, f.req("out")?);
        Ok(Self { kind, at, dir, out, size: f.or("size", 1.0)? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope() -> Scope {
        Scope { units_per_px: 0.5, px_per_mm: 4.0, real_per_unit: None, paper_per_unit: 1.0, dark: false }
    }

    fn rule_desk() -> Desk {
        let mut d = Desk::default();
        d.lay(Kind::Rule, Point2::new(500.0, 500.0), (Point2::default(), Point2::new(1000.0, 1000.0)), &scope());
        d
    }

    #[test]
    fn a_rule_lays_centred_and_comes_back_where_it_lay() {
        let s = scope();
        let mut d = rule_desk();
        let l = d.find(Kind::Rule).unwrap();
        // 2 sheet units per glass mm: 200 × 32 mm is 400 × 64, centred.
        assert_eq!(l.pose.at, Point2::new(300.0, 468.0));
        assert!(d.remove(Kind::Rule) && !d.remove(Kind::Rule));
        let seen = (Point2::default(), Point2::new(1000.0, 1000.0));
        d.lay(Kind::Rule, Point2::default(), seen, &s);
        assert_eq!(d.find(Kind::Rule).unwrap().pose.at, Point2::new(300.0, 468.0));
        // Laid again while out, it stays where it lies, on top; out of view, it comes back into view.
        d.lay(Kind::Rule, Point2::default(), seen, &s);
        assert_eq!((d.laid.len(), d.find(Kind::Rule).unwrap().pose.at), (1, Point2::new(300.0, 468.0)));
        let far = (Point2::new(5000.0, 5000.0), Point2::new(6000.0, 6000.0));
        d.lay(Kind::Rule, Point2::new(5500.0, 5500.0), far, &s);
        assert!(d.find(Kind::Rule).unwrap().pose.at.x > 4000.0);
    }

    #[test]
    fn the_body_moves_it_and_the_grip_turns_it_onto_detents() {
        let s = scope();
        let mut d = rule_desk();
        assert!(d.press(1, Point2::new(350.0, 500.0), false, &s), "the body");
        assert!(d.drag(1, Point2::new(360.0, 520.0), false, &s));
        assert!(d.release(1));
        assert_eq!(d.find(Kind::Rule).unwrap().pose.at, Point2::new(310.0, 488.0));
        // The grip sits 16 mm from the far end, mid-width; the pivot is the zero.
        let pivot = Point2::new(310.0, 488.0);
        let grip = pivot + Vec2::new(368.0, 32.0);
        assert!(d.press(2, grip, false, &s));
        assert!(matches!(d.grab(), Some(Grab::Turn { .. })));
        // Swing the grip 44°: the rule settles on 45°, its zero where it was.
        let r = (grip - pivot).length();
        let from = Dir2::new(grip - pivot).unwrap();
        let to = angle::turn(from, angle::degree(44));
        d.drag(2, pivot + to * r, false, &s);
        let l = d.find(Kind::Rule).unwrap();
        assert!((l.pose.dir.vec() - angle::degree(45).vec()).length() < 1e-12, "{:?}", l.pose.dir);
        assert!(l.pose.at.distance(pivot) < 1e-9);
        assert!(d.release(2) && d.level(Kind::Rule, &s));
        let l = d.find(Kind::Rule).unwrap();
        assert_eq!(l.pose.dir, Dir2::X, "levelled");
        assert!(l.pose.at.distance(pivot) < 1e-9, "about its pivot");
        assert!(!d.level(Kind::Protractor, &s), "only one that is out");
    }

    #[test]
    fn a_stroke_near_an_edge_is_held_and_one_on_the_body_is_not() {
        let s = scope();
        let d = rule_desk();
        // The drawing edge is y = 468 from x = 300 to 700; 12 px is 6 units.
        assert_eq!(d.capture(Point2::new(400.0, 463.0), 12.0, &s), Some(Held::Edge { kind: Kind::Rule, edge: 0 }));
        assert_eq!(d.capture(Point2::new(400.0, 470.0), 12.0, &s), None, "on the body");
        assert_eq!(d.capture(Point2::new(400.0, 450.0), 12.0, &s), None, "too far");
        let mut h = d.capture(Point2::new(400.0, 463.0), 12.0, &s).unwrap();
        let (_, at) = d.guide_point(&mut h, None, Point2::new(420.0, 459.0), &s);
        assert_eq!(at, Point2::new(420.0, 468.0));
        assert_eq!(d.guide(&h, &s), Guide::Ruler { a: Point2::new(300.0, 468.0), b: Point2::new(700.0, 468.0) });
    }

    #[test]
    fn two_fingers_turn_and_move_it_together() {
        let s = scope();
        let mut d = rule_desk();
        let (a, b) = (Point2::new(350.0, 500.0), Point2::new(550.0, 500.0));
        assert!(d.press(1, a, true, &s));
        assert!(d.press(2, b, true, &s));
        // Both fingers turn a quarter about their midpoint.
        d.drag(2, Point2::new(450.0, 600.0), false, &s);
        d.drag(1, Point2::new(450.0, 400.0), false, &s);
        let l = d.find(Kind::Rule).unwrap();
        assert!((l.pose.dir.vec() - Dir2::Y.vec()).length() < 1e-12);
        let mid = Desk::place(l, &s).local(Point2::new(450.0, 500.0));
        assert!(mid.distance(Point2::new(75.0, 16.0)) < 1e-9, "{mid:?}");
        assert!(d.release(1));
        assert!(matches!(d.grab(), Some(Grab::Move { id: 2, .. })));
    }

    #[test]
    fn records_round_trip_and_drop_bad_poses() {
        let d = rule_desk();
        let mut r = d.records();
        r.push(DeskRecord { kind: Kind::Template, at: Point2::ORIGIN, dir: Vec2::new(2.0, 0.0), out: true, size: 1.0 });
        let back = Desk::from_records(&r);
        assert_eq!(back.kinds().collect::<Vec<_>>(), [Kind::Rule]);
        // A size is kept on the shelf and read back within its range only.
        let (mut d, s) = (rule_desk(), scope());
        d.lay(Kind::Template, Point2::ORIGIN, (Point2::default(), Point2::new(1000.0, 1000.0)), &s);
        assert!(d.resize(Kind::Template, 1.5, &s) && d.remove(Kind::Template));
        let mut r = d.records();
        assert_eq!((r[1].kind, r[1].out, r[1].size), (Kind::Template, false, 1.5));
        r[0].size = 3.0;
        let back = Desk::from_records(&r);
        assert_eq!((back.find(Kind::Rule).unwrap().form.size, back.shelf.get(Kind::Template).unwrap().1), (1.0, 1.5));
    }
}
