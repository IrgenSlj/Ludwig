//! The drafting desk in the session. Instruments lie over the sheets: a press on one moves it (on its grip, turns
//! it; a second finger turns it with the first; on its size knob, resizes it), before the recognizer sees the
//! press. A double tap on the grip turns it back level; on the knob, back to its standard size; on the body, it
//! takes it away. A pen or mouse still draws while a finger holds an
//! instrument. A stroke of a guided tool that starts within reach of an edge is held to that edge to its end; one
//! started with Shift is held to the quick rule. Points between two events on a round edge are filled in, so an
//! arc never cuts a corner. A stroke stops where it meets a lens, unless it is held to the lens's own instrument;
//! one begun on a lens is void (D10). The desk goes to the painter as bodies, poses and what is pointed out over them
//! ([`Pad::sync_desk`]).

use super::Pad;
use super::ask::Asking;
use crate::gesture::{Button, Phase, Point, PointerInput};
use crate::instrument::{self, BAND_PX, Desk, Edge, Held, On, Place, Reading, Scope, look};
use crate::taps::{Pointer, Taps};
use crate::tool::Event;
use crate::{Dir2, Point2, Vec2};
use ludwig_book::ground;
use ludwig_book::model::{EdgeAlignment, EdgeInk, Guide};

/// The desk and what the current contact has to do with it.
#[derive(Clone, Debug, Default)]
pub(super) struct Instruments {
    pub desk: Desk,
    pub alignment: EdgeAlignment,
    /// What the stroke under way is held to, and its last point in sheet units.
    held: Option<Held>,
    boundary: Option<(Edge, Place)>,
    last: Option<Point>,
    /// The edge a hovering pointer is within reach of.
    hover: Option<Held>,
    /// Pointers the desk has: one moving or turning an instrument, or a finger ignored while one is held.
    pub(super) taken: Vec<u32>,
    /// Presses on instruments, counted into taps, and the instrument and part the series is on.
    pub(super) taps: Taps,
    pub(super) tapped: Option<(instrument::Kind, On)>,
    /// Where the stroke under way met a lens: it ends there, and its moves after are dropped.
    stop: Option<Stop>,
    /// A press held on the centre mark, and whether the next one there draws at once ([`Pad::ask_mark`]).
    pub(super) asking: Option<Asking>,
    pub(super) draws: bool,
}

#[derive(Clone, Copy, Debug)]
enum Stop {
    At(Point),
    /// Begun on a lens: nothing of it reaches the tool.
    Void,
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

impl Instruments {
    /// What a stroke starting at `p` is held to: an edge in reach, else the quick rule when asked for.
    fn capture(&self, p: &Point, scope: &Scope) -> Option<Held> {
        let band = BAND_PX[usize::from(p.pointer == Pointer::Touch)];
        let quick = Held::Ray { from: p.at, frame: Dir2::X, fine: false, dir: None };
        self.desk.capture(p.at, band, scope).or(p.mods.shift.then_some(quick))
    }

    /// The stroke's next points, held to its edge and cut where they first meet a lens.
    fn next(&mut self, p: Point, guided: bool, scope: &Scope) -> Vec<Point> {
        let from = self.last.map(|l| l.at);
        let mut path = self.round(&p, scope);
        path.extend(self.follow(p, scope));
        if !guided {
            return path;
        }
        let own = match self.held {
            Some(Held::Edge { kind, .. }) => Some(kind),
            _ => None,
        };
        let mut a = from.unwrap_or(p.at);
        let cut = path.iter().enumerate().find_map(|(i, b)| {
            let from = std::mem::replace(&mut a, b.at);
            let t = self.desk.lens_cut(from, b.at, own, scope)?;
            Some((i, Point { at: from.lerp(b.at, t), ..*b }))
        });
        if let Some((i, at)) = cut {
            self.stop = Some(if from.is_none() { Stop::Void } else { Stop::At(at) });
            path.truncate(i);
        }
        path
    }

    /// The points up to the corner the pen has gone round, the corner last; the stroke is held to the next edge from there.
    fn round(&mut self, p: &Point, scope: &Scope) -> Vec<Point> {
        let (Some(held), Some(boundary), Some(last)) = (self.held, self.boundary, self.last) else { return Vec::new() };
        let far = instrument::edge::TURN_PX[usize::from(p.pointer == Pointer::Touch)];
        let Some((next, edge, corner)) = self.desk.turn(&held, &boundary, [last.at, p.at], far, scope) else {
            return Vec::new();
        };
        let place = boundary.1;
        let at = place.sheet(corner);
        let (to, on) = (last.at.distance(at), at.distance(place.sheet(edge.project(place.local(p.at)))));
        let t = to / (to + on);
        let there = Point {
            at,
            pressure: lerp(last.pressure, p.pressure, t),
            tilt_deg: lerp(last.tilt_deg, p.tilt_deg, t),
            t_ms: lerp(last.t_ms, p.t_ms, t),
            ..*p
        };
        let path = self.follow(there, scope);
        (self.held, self.boundary) = (Some(next), Some((edge, place)));
        path
    }

    /// `p` held to the stroke's edge, after the points a round edge needs before it, with the pen's pressure, tilt
    /// and time in between.
    fn follow(&mut self, p: Point, scope: &Scope) -> Vec<Point> {
        let Some(held) = &mut self.held else {
            self.last = Some(p);
            return vec![p];
        };
        let (before, at) = self.boundary.map_or_else(
            || (Vec::new(), held.ray(p.at, scope.units_per_px)),
            |(edge, place)| {
                let at = place.sheet(edge.project(place.local(p.at)));
                let before = self.last.map_or_else(Vec::new, |l| instrument::edge::fill(&edge, &place, l.at, at));
                (before, at)
            },
        );
        let mut path = Vec::new();
        if let Some(last) = self.last {
            let n = before.len() as f64 + 1.0;
            for (i, b) in before.into_iter().enumerate() {
                let t = (i as f64 + 1.0) / n;
                path.push(Point {
                    at: b,
                    pressure: lerp(last.pressure, p.pressure, t),
                    tilt_deg: lerp(last.tilt_deg, p.tilt_deg, t),
                    t_ms: lerp(last.t_ms, p.t_ms, t),
                    ..p
                });
            }
        }
        let p = Point { at, ..p };
        self.last = Some(p);
        path.push(p);
        path
    }
}

impl Pad {
    pub(super) fn instrument_size(&mut self, kind: instrument::Kind, percent: f64) -> Result<(), super::PadError> {
        let scope = self.scope();
        if !self.instruments.desk.resize(kind, percent / 100.0, &scope) {
            return Err(super::PadError::Invalid("choose an instrument that is out and a percent within its range"));
        }
        self.changed.chrome = true;
        Ok(())
    }

    /// What sizes the desk now: the zoom, the screen and the active sheet. A sheet with no paper sizes a template
    /// on the glass.
    pub(super) fn scope(&self) -> Scope {
        let units_per_px = 1.0 / self.view.px_per_unit;
        let anchor = self.anchor();
        let glass = self.px_per_mm * units_per_px;
        Scope {
            units_per_px,
            px_per_mm: self.px_per_mm,
            real_per_unit: anchor.world_per_unit(),
            paper_per_unit: anchor.paper_per_unit().unwrap_or(1.0 / glass),
            dark: self.book.sheet(&self.sheet).is_some_and(|s| ground::of(&s.head).dark),
        }
    }

    /// The rectangle of the active sheet that is in view, its low and high corners.
    fn window(&self) -> (Point2, Point2) {
        let half = self.room * 0.5;
        let seen = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(x, y)| self.view.to_sheet(self.view.at + Vec2::new(half.x * x, half.y * y)));
        let lo = seen.iter().fold(seen[0], |a, c| Point2::new(a.x.min(c.x), a.y.min(c.y)));
        let hi = seen.iter().fold(seen[0], |a, c| Point2::new(a.x.max(c.x), a.y.max(c.y)));
        (lo, hi)
    }

    /// Lays an instrument out where it lay if that is in view, else in the middle of the view, whole; the one that was
    /// out goes back on the shelf. One already out comes into view.
    pub(super) fn lay(&mut self, kind: instrument::Kind) {
        let (seen, scope) = (self.window(), self.scope());
        let out: Vec<_> = self.instruments.desk.kinds().filter(|k| *k != kind).collect();
        for other in out {
            self.instruments.desk.remove(other);
        }
        self.instruments.desk.lay(kind, self.view.centre, seen, &scope);
    }

    /// Whether an instrument is out where it can be seen: its key then takes it away.
    pub(super) fn in_sight(&self, kind: instrument::Kind) -> bool {
        self.instruments.desk.in_view(kind, self.window(), &self.scope())
    }

    /// Whether a press there draws along an edge, and so holds no instrument.
    fn marks_at(&self, at: Point2, touch: bool, scope: &Scope) -> bool {
        self.tool.guided() && self.instruments.desk.capture(at, BAND_PX[usize::from(touch)], scope).is_some()
    }

    /// The part of an instrument that a mouse pressed there would hold.
    pub(super) fn holds_at(&self, at: Point2) -> Option<On> {
        let (desk, scope) = (&self.instruments.desk, self.scope());
        let (_, on) = desk.hit(at, &scope).filter(|_| !self.tool.before_desk())?;
        (!self.marks_at(at, false, &scope)).then_some(on)
    }

    /// Input the desk takes before the recognizer sees it; returns whether it took it.
    pub(super) fn desk_input(&mut self, e: &PointerInput) -> bool {
        if let Some(had) = self.asked(e) {
            return had;
        }
        let ins = &self.instruments;
        if ins.desk.is_empty() && ins.taken.is_empty() {
            return false;
        }
        let (scope, at, touch) = (self.scope(), self.view.to_sheet(e.at), e.pointer == Pointer::Touch);
        let taken = self.instruments.taken.contains(&e.id);
        if !taken && self.tool.before_desk() {
            return false;
        }
        match e.phase {
            Phase::Down if self.instruments.desk.grab().is_some() => {
                if !touch {
                    return false; // the pen draws while a finger holds the instrument
                }
                self.instruments.desk.press(e.id, at, true, &scope);
                self.instruments.taken.push(e.id);
                true
            }
            Phase::Down => {
                let mark = self.marks_at(at, touch, &scope);
                let ins = &mut self.instruments;
                let on = ins.desk.hit(at, &scope);
                let draws = std::mem::take(&mut ins.draws);
                if matches!(on, Some((_, On::Centre)))
                    && mark
                    && !draws
                    && e.button == Button::Primary
                    && self.recognizer.idle()
                {
                    self.ask_mark(e);
                    return true;
                }
                let take = e.button == Button::Primary
                    && self.recognizer.idle()
                    && !mark
                    && ins.desk.press(e.id, at, touch, &scope);
                if take {
                    ins.taken.push(e.id);
                    ins.hover = None;
                    if ins.tapped != on {
                        ins.taps = Taps::new(); // a series counts on one part of one instrument only
                        ins.tapped = on;
                    }
                    ins.taps.down(e.pointer, e.t_ms, e.at);
                }
                take
            }
            Phase::Move if taken => {
                self.instruments.taps.moved(e.at);
                let assist = self.assist.now;
                let steps = (assist.polar && assist.instruments) != e.mods.shift;
                self.instruments.desk.drag_by(e.id, at, e.mods, &scope, steps.then_some(assist.step));
                true
            }
            Phase::Up | Phase::Cancel if taken => {
                let ins = &mut self.instruments;
                ins.taken.retain(|&id| id != e.id);
                ins.desk.release(e.id);
                let double = ins.taps.up(e.t_ms).is_some_and(|n| n >= 2) && e.phase == Phase::Up;
                match (double, ins.tapped) {
                    (true, Some((kind, On::Grip))) => {
                        ins.taps = Taps::new();
                        ins.desk.level(kind, &scope);
                    }
                    (true, Some((kind, On::Knob))) => {
                        ins.taps = Taps::new();
                        ins.desk.unsize(kind);
                        self.lay(kind);
                    }
                    (true, Some((kind, On::Centre))) => {
                        ins.taps = Taps::new();
                        ins.desk.recentre(kind);
                    }
                    (true, Some((kind, On::Body))) => {
                        ins.taps = Taps::new();
                        self.removed(kind);
                    }
                    _ => {}
                }
                self.changed.chrome = true; // the desk is kept with the settings
                true
            }
            _ => false,
        }
    }

    /// A tool event with the desk applied: a stroke held from its start, hover within reach of an edge.
    pub(super) fn guide_event(&mut self, ev: Event, out: &mut Vec<Event>) {
        let scope = self.scope();
        let guided = self.tool.guided();
        let ins = &mut self.instruments;
        match ev {
            Event::Begin { p, count, latched } => {
                ins.held = if guided { ins.capture(&p, &scope) } else { None };
                ins.boundary = ins.held.and_then(|held| ins.desk.edge(&held, &scope));
                (ins.last, ins.hover, ins.stop) = (None, None, None);
                match ins.next(p, guided, &scope).pop() {
                    Some(p) => out.push(Event::Begin { p, count, latched }),
                    None => (ins.held, ins.boundary, ins.last) = (None, None, None),
                }
            }
            Event::Move { p } if ins.stop.is_none() => {
                out.extend(ins.next(p, guided, &scope).into_iter().map(|p| Event::Move { p }));
            }
            Event::Move { .. } => {}
            Event::End { p, tap } => {
                let (mut path, stopped) = match ins.stop {
                    None => (ins.next(p, guided, &scope), ins.stop.is_some()),
                    Some(_) => (Vec::new(), true),
                };
                let end = match ins.stop.take() {
                    Some(Stop::At(p)) => Some(p),
                    Some(Stop::Void) => None,
                    None => path.pop(),
                };
                out.extend(path.into_iter().map(|p| Event::Move { p }));
                if let Some(p) = end {
                    out.push(Event::End { p, tap: if stopped { None } else { tap } });
                }
            }
            Event::Hover { p } => {
                let band = BAND_PX[usize::from(p.pointer == Pointer::Touch)];
                let near = if guided { ins.desk.capture(p.at, band, &scope) } else { None };
                ins.hover = near.filter(|h| matches!(h, Held::Edge { .. }));
                out.push(ev);
            }
            ev => out.push(ev),
        }
    }

    /// Whether the stroke under way is held, so the aids leave it alone.
    pub(super) fn held(&self) -> bool {
        self.instruments.held.is_some()
    }

    /// What the stroke under way records.
    pub(super) fn guide(&self) -> Guide {
        let ins = &self.instruments;
        ins.boundary.map_or_else(
            || ins.held.and_then(|h| h.ray_guide()).unwrap_or_default(),
            |(edge, place)| edge.guide(&place),
        )
    }

    pub(super) fn edge_ink(&self) -> Option<EdgeInk> {
        let ins = &self.instruments;
        ins.boundary.map(|(edge, _)| EdgeInk { alignment: ins.alignment, inset: edge.inset() })
    }

    /// The stroke has ended or is void.
    pub(super) fn let_go(&mut self) {
        let ins = &mut self.instruments;
        (ins.held, ins.last, ins.boundary, ins.stop) = (None, None, None, None);
    }

    /// Queues the desk for the painter: bodies whose reading changed, the poses, and what is pointed out.
    pub(super) fn sync_desk(&mut self) {
        let scope = self.scope();
        let ins = &self.instruments;
        for form in ins.desk.forms() {
            let reading = Reading::of(form, &scope);
            self.scene.instrument(form.kind.code(), &reading, || look::body(form, &reading));
        }
        self.scene.desk(ins.desk.posed(&scope));
        let mut over = ins.desk.marks(&scope, ins.held.as_ref().or(ins.hover.as_ref()));
        if let (Some(Held::Ray { from, dir: Some(u), .. }), Some(last)) = (ins.held, ins.last) {
            over.push(instrument::straight(from, u, last.at, &scope));
        }
        over.extend(self.tool.figure(&scope));
        self.scene.over(over);
    }
}
