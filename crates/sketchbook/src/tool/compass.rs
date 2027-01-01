//! The compass: a press sets the needle, a drag opens it to the radius, then each drag swings an arc about the
//! needle.
//!
//! Opening: a tap instead of a drag leaves the compass open with the radius following the pointer, and the next
//! press (not on the needle) sets it. Set: the lead waits where the pointer points; a press within reach of the
//! needle moves it with the radius kept, a press anywhere else swings. A swing follows the pointer's direction
//! round the needle and draws as far as it has reached, one way round, at most a whole turn; a tap swings on
//! hover until the next press. Arcs under 2 px are dropped. Escape puts the compass away. Arcs record
//! [`Guide::Compass`].

use std::f64::consts::PI;

use super::freehand::Live;
use super::{Cx, Event, Outcome, Tool};
use crate::gesture::Point;
use crate::instrument::{self, Scope, Shown, Sweep};
use crate::{Dir2, Point2, Vec2};
use ludwig_book::model::Guide;
use ludwig_book::within::Within;
use ludwig_math::angle;

/// Screen px: the least opening, how near the needle a press moves it, the shortest arc kept.
const OPEN_PX: f64 = 4.0;
const NEEDLE_PX: f64 = 14.0;
const ARC_PX: f64 = 2.0;
const TURN: f64 = 2.0 * PI;

/// An arc being swung.
#[derive(Clone, Debug)]
struct Swing {
    /// Direction from the needle where the arc starts, and the pointer's last direction.
    start: Dir2,
    last: Dir2,
    /// Radians turned from `start` (counter-clockwise positive), and the furthest drawn, one way round.
    turn: f64,
    reach: f64,
    /// The direction at `reach`, and when the pointer was last there or behind it, ms.
    edge: Dir2,
    at_ms: f64,
    live: Live,
    /// The contact is down; else the swing follows hover until the next press.
    pressed: bool,
}

#[derive(Clone, Debug, Default)]
enum Stage {
    /// Put away.
    #[default]
    Idle,
    /// The needle is in; the lead follows the pointer. `pressed` while a drag opens it.
    Opening {
        needle: Point2,
        lead: Point2,
        pressed: bool,
        moved: bool,
    },
    Set {
        needle: Point2,
        lead: Point2,
    },
    /// The needle follows the pointer by `grab` (needle − press point), the radius kept.
    Moving {
        needle: Point2,
        lead: Point2,
        grab: Vec2,
    },
    Swinging {
        needle: Point2,
        r: f64,
        swing: Box<Swing>,
    },
}

/// The compass tool.
#[derive(Clone, Debug, Default)]
pub struct Compass {
    stage: Stage,
}

impl Compass {
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts a swing at the pointer's direction from the needle.
    fn swing(needle: Point2, r: f64, lead: Point2, p: &Point, cx: &Cx) -> Stage {
        let start = Dir2::new(p.at - needle).or(Dir2::new(lead - needle)).unwrap_or(Dir2::X);
        let live = Live::start(&Point { at: needle + start * r, ..*p }, cx, None).held();
        let swing =
            Swing { start, last: start, turn: 0.0, reach: 0.0, edge: start, at_ms: p.t_ms, live, pressed: true };
        Stage::Swinging { needle, r, swing: Box::new(swing) }
    }

    /// The swing follows the pointer at `p`; returns the arc's draft when it grew.
    fn follow(needle: Point2, r: f64, s: &mut Swing, p: &Point, cx: &Cx) -> Option<Outcome> {
        let since = std::mem::replace(&mut s.at_ms, p.t_ms);
        let u = Dir2::new(p.at - needle)?;
        s.turn = (s.turn + angle::between(s.last, u)).within(-TURN, TURN);
        s.last = u;
        let ccw = s.turn > 0.0;
        if s.turn.abs() <= s.reach.abs() || (s.reach != 0.0 && ccw != (s.reach > 0.0)) {
            return None; // back over what is drawn, or the other way round from the start
        }
        let to = if s.turn.abs() >= TURN { s.start } else { u };
        if s.reach.abs() >= TURN {
            return None;
        }
        // The points between are on the arc, and as late as the pointer passed them.
        let steps = angle::steps(s.edge, to, ccw);
        let each = (p.t_ms - since) / (steps.len() as f64 + 1.0);
        for (i, d) in steps.into_iter().chain([to]).enumerate() {
            s.live.push(&Point { at: needle + d * r, t_ms: since + each * (i as f64 + 1.0), ..*p });
        }
        (s.reach, s.edge) = (s.turn, to);
        Some(s.live.draft(cx))
    }

    /// Ends a swing: keeps its arc if it is long enough, and leaves the compass set where the lead stopped.
    fn close(needle: Point2, r: f64, swing: Swing, cx: &mut Cx) -> (Stage, Outcome) {
        let lead = needle + swing.edge * r;
        let stage = Stage::Set { needle, lead };
        if swing.reach.abs() * r < ARC_PX * cx.units_per_px {
            return (stage, Outcome::clear());
        }
        let edits = swing.live.into_edits(cx, Guide::Compass { centre: needle, radius: r });
        (stage, Outcome::commit(edits))
    }
}

impl Tool for Compass {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        let px = cx.units_per_px;
        let (stage, out) = match (std::mem::take(&mut self.stage), *ev) {
            (Stage::Idle, Event::Begin { p, .. }) => {
                (Stage::Opening { needle: p.at, lead: p.at, pressed: true, moved: false }, Outcome::default())
            }
            (Stage::Opening { needle, pressed: false, .. }, Event::Begin { p, .. })
                if p.at.distance(needle) <= OPEN_PX * px =>
            {
                (Stage::Opening { needle, lead: p.at, pressed: false, moved: false }, Outcome::default())
            }
            (Stage::Opening { needle, pressed: false, .. }, Event::Begin { p, .. }) => {
                (Stage::Opening { needle, lead: p.at, pressed: true, moved: true }, Outcome::default())
            }
            (Stage::Opening { needle, moved, pressed, .. }, Event::Move { p } | Event::Hover { p }) => {
                let moved = moved || (pressed && p.at.distance(needle) > OPEN_PX * px);
                (Stage::Opening { needle, lead: p.at, pressed, moved }, Outcome::default())
            }
            (Stage::Opening { needle, moved, .. }, Event::End { p, .. }) => {
                if !moved {
                    (Stage::Opening { needle, lead: p.at, pressed: false, moved: false }, Outcome::default())
                } else if p.at.distance(needle) > OPEN_PX * px {
                    (Stage::Set { needle, lead: p.at }, Outcome::default())
                } else {
                    (Stage::Idle, Outcome::default())
                }
            }
            (Stage::Set { needle, lead }, Event::Hover { p }) => {
                let r = lead.distance(needle);
                let lead = Dir2::new(p.at - needle).map_or(lead, |u| needle + u * r);
                (Stage::Set { needle, lead }, Outcome::default())
            }
            (Stage::Set { needle, lead }, Event::Begin { p, .. }) if p.at.distance(needle) <= NEEDLE_PX * px => {
                (Stage::Moving { needle, lead, grab: needle - p.at }, Outcome::default())
            }
            (Stage::Set { needle, lead }, Event::Begin { p, .. }) => {
                let mut stage = Self::swing(needle, lead.distance(needle), lead, &p, cx);
                let draft = match &mut stage {
                    Stage::Swinging { swing, .. } => swing.live.draft(cx),
                    _ => Outcome::clear(),
                };
                (stage, draft)
            }
            (Stage::Moving { needle, lead, grab }, Event::Move { p }) => {
                let to = p.at + grab;
                (Stage::Moving { needle: to, lead: lead + (to - needle), grab }, Outcome::default())
            }
            (Stage::Moving { needle, lead, .. }, Event::End { .. } | Event::Cancel) => {
                (Stage::Set { needle, lead }, Outcome::default())
            }
            (Stage::Swinging { needle, r, mut swing }, Event::Move { p } | Event::Hover { p }) => {
                let out = Self::follow(needle, r, &mut swing, &p, cx).unwrap_or_default();
                (Stage::Swinging { needle, r, swing }, out)
            }
            (Stage::Swinging { needle, r, mut swing }, Event::End { tap: Some(_), .. }) if swing.reach == 0.0 => {
                swing.pressed = false;
                (Stage::Swinging { needle, r, swing }, Outcome::default())
            }
            (Stage::Swinging { needle, r, swing }, Event::End { .. } | Event::Begin { .. }) => {
                Self::close(needle, r, *swing, cx)
            }
            (Stage::Swinging { needle, r, swing }, Event::Cancel) => {
                (Stage::Set { needle, lead: needle + swing.start * r }, Outcome::clear())
            }
            (Stage::Opening { .. }, Event::Cancel) => (Stage::Idle, Outcome::default()),
            (stage, _) => (stage, Outcome::default()),
        };
        self.stage = stage;
        out
    }

    fn abort(&mut self) -> Outcome {
        self.stage = Stage::Idle;
        Outcome::clear()
    }

    fn busy(&self) -> bool {
        !matches!(self.stage, Stage::Idle)
    }

    fn crosses_papers(&self) -> bool {
        matches!(self.stage, Stage::Swinging { .. })
    }

    fn finish(&mut self, cx: &mut Cx) -> Outcome {
        match std::mem::take(&mut self.stage) {
            Stage::Swinging { needle, r, swing } => Self::close(needle, r, *swing, cx).1,
            _ => Outcome::clear(),
        }
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }

    fn figure(&self, scope: &Scope) -> Option<Shown> {
        let (needle, lead, sweep) = match &self.stage {
            Stage::Idle => return None,
            Stage::Opening { needle, lead, .. } | Stage::Set { needle, lead } | Stage::Moving { needle, lead, .. } => {
                (*needle, *lead, None)
            }
            Stage::Swinging { needle, r, swing } => {
                let lead = *needle + swing.last * *r;
                (*needle, lead, Some(Sweep { start: swing.start, turn: swing.reach }))
            }
        };
        Some(instrument::compass(needle, lead, sweep, scope))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::taps::Pointer;
    use crate::tool::{Ids, Style};
    use ludwig_book::cache::Cache;
    use ludwig_book::edit::Edit;
    use ludwig_book::model::{Anchor, Body, Book, SheetId, SheetKind};

    fn pt(x: f64, y: f64) -> Point {
        Point {
            at: Point2::new(x, y),
            pressure: 0.5,
            tilt_deg: 0.0,
            toward_deg: 0.0,
            t_ms: 0.0,
            pointer: Pointer::Mouse,
            mods: Default::default(),
        }
    }

    fn book() -> (Book, SheetId) {
        let mut book = Book::new("t");
        let id = SheetId("s".into());
        let add = Edit::AddSheet { id: id.clone(), name: "S".into(), kind: SheetKind::Paper, anchor: Anchor::PAGE };
        ludwig_book::edit::commit(
            &mut book,
            &mut Default::default(),
            vec![add],
            ludwig_book::edit::Stamp { nonce: 1, at_ms: 0 },
        )
        .unwrap();
        (book, id)
    }

    fn run(t: &mut Compass, evs: &[Event]) -> Vec<Edit> {
        let (book, sheet) = book();
        let (mut cache, mut ids) = (Cache::default(), Ids::new("c"));
        let mut cx = Cx {
            book: &book,
            cache: &mut cache,
            sheet: &sheet,
            style: Style::default(),
            units_per_px: 1.0,
            pointer: Pointer::Mouse,
            ids: &mut ids,
            guide: Guide::Hand,
            edge_ink: None,
            stabilization: None,
            in_space: false,
            epoch_ms: 0.0,
            high: None,
            held: None,
            assist: Default::default(),
            points: &Default::default(),
            notes: Vec::new(),
            layered: false,
            layer: None,
            aim: crate::tool::Aim::default(),
            follow: None,
            engine: None,
        };
        evs.iter().flat_map(|e| t.on(e, &mut cx).edits).collect()
    }

    fn down(x: f64, y: f64) -> Event {
        Event::Begin { p: pt(x, y), count: 1, latched: false }
    }
    fn mv(x: f64, y: f64) -> Event {
        Event::Move { p: pt(x, y) }
    }
    fn up(x: f64, y: f64, tap: bool) -> Event {
        Event::End { p: pt(x, y), tap: tap.then_some(1) }
    }

    #[test]
    fn open_then_swing_a_quarter_round_the_needle() {
        let mut t = Compass::new();
        let edits = run(&mut t, &[down(0.0, 0.0), mv(30.0, 0.0), up(50.0, 0.0, false)]);
        assert!(edits.is_empty(), "opening draws nothing");
        assert!(matches!(t.stage, Stage::Set { lead, .. } if lead == Point2::new(50.0, 0.0)));
        let edits = run(&mut t, &[down(80.0, 1.0), mv(60.0, 60.0), mv(0.0, 90.0), up(0.0, 90.0, false)]);
        let [Edit::Add { layer: None, body: Body::Stroke(s), .. }] = edits.as_slice() else { panic!("{edits:?}") };
        assert_eq!(s.guide, Guide::Compass { centre: Point2::default(), radius: 50.0 });
        assert!(
            s.samples.iter().all(|x| (x.at.distance(Point2::ORIGIN) - 50.0).abs() < 1e-9),
            "every sample on the circle"
        );
        assert!(s.samples.windows(2).all(|w| w[0].at.distance(w[1].at) <= 50.0 * 0.0524), "steps under 3°");
        assert!(s.samples.last().unwrap().at.distance(Point2::new(0.0, 50.0)) < 1e-9);
    }

    #[test]
    fn a_swing_back_draws_nothing_more_and_a_whole_turn_closes() {
        let mut t = Compass::new();
        run(&mut t, &[down(0.0, 0.0), mv(10.0, 0.0), up(10.0, 0.0, false)]);
        let mut evs = vec![down(20.0, 0.0)];
        for deg in (0..=400).step_by(20) {
            let d = angle::degree(deg);
            evs.push(mv(d.x() * 20.0, d.y() * 20.0));
        }
        evs.push(mv(20.0, -5.0)); // back below the start: drawn already
        evs.push(up(20.0, -5.0, false));
        let edits = run(&mut t, &evs);
        let [Edit::Add { layer: None, body: Body::Stroke(s), .. }] = edits.as_slice() else { panic!() };
        let first = s.samples.first().unwrap().at;
        let last = s.samples.last().unwrap().at;
        assert!(first.distance(Point2::new(10.0, 0.0)) < 1e-9 && last.distance(first) < 1e-9, "a closed circle, once");
        assert_eq!(s.samples.len(), 18 * 8 + 1, "the start, then each 20° move in eight steps of 2.5°");
    }

    /// Comment P2: a fast turn came out cornered. The pointer's few samples were joined by true points, but all as
    /// late as each other, and the smoothing cut across them.
    #[test]
    fn a_fast_turn_is_drawn_as_a_true_arc() {
        let mut t = Compass::new();
        run(&mut t, &[down(0.0, 0.0), mv(30.0, 0.0), up(100.0, 0.0, false)]);
        let at = |deg: i32, ms: f64| {
            let d = angle::degree(deg);
            Point { t_ms: ms, ..pt(d.x() * 100.0, d.y() * 100.0) }
        };
        let evs = [
            Event::Begin { p: at(0, 0.0), count: 1, latched: false },
            Event::Move { p: at(80, 16.0) },
            Event::Move { p: at(170, 32.0) },
            Event::End { p: at(170, 40.0), tap: None },
        ];
        let edits = run(&mut t, &evs);
        let [Edit::Add { pen, body: Body::Stroke(s), .. }] = edits.as_slice() else { panic!("{edits:?}") };
        let nodes = ludwig_book::outline::trace(pen.medium, pen.size, s);
        let off = nodes.iter().map(|n| (n.at.distance(Point2::ORIGIN) - 100.0).abs()).fold(0.0, f64::max);
        assert!(nodes.len() > 50 && off < 1e-9, "{} points, {off} off the circle", nodes.len());
        assert!(s.samples.windows(2).all(|w| w[0].t_ms < w[1].t_ms), "each point a little later than the one before");
    }

    #[test]
    fn a_press_on_the_needle_moves_it_and_a_tiny_opening_puts_it_away() {
        let mut t = Compass::new();
        run(
            &mut t,
            &[down(0.0, 0.0), mv(40.0, 0.0), up(40.0, 0.0, false), down(3.0, 3.0), mv(13.0, 3.0), up(13.0, 3.0, false)],
        );
        assert!(
            matches!(t.stage, Stage::Set { needle, lead } if needle == Point2::new(10.0, 0.0) && lead == Point2::new(50.0, 0.0))
        );
        let mut t = Compass::new();
        run(&mut t, &[down(0.0, 0.0), mv(6.0, 0.0), up(2.0, 0.0, false)]);
        assert!(matches!(t.stage, Stage::Idle));
    }

    #[test]
    fn a_tap_opens_on_hover_and_the_next_press_sets_the_radius() {
        let mut t = Compass::new();
        run(&mut t, &[down(0.0, 0.0), up(0.0, 0.0, true), Event::Hover { p: pt(25.0, 0.0) }]);
        assert!(matches!(t.stage, Stage::Opening { pressed: false, lead, .. } if lead == Point2::new(25.0, 0.0)));
        run(&mut t, &[down(1.0, 1.0)]);
        assert!(matches!(t.stage, Stage::Opening { pressed: false, .. }), "a press on the needle is ignored");
        run(&mut t, &[down(30.0, 0.0), up(30.0, 0.0, true)]);
        assert!(matches!(t.stage, Stage::Set { lead, .. } if lead == Point2::new(30.0, 0.0)));
    }
}
