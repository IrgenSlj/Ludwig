//! Two keys by a press held on the centre mark (D21). A drawing tool draws over the mark where an edge or a ray begins there,
//! so such a press waits. Moved or lifted soon, it draws from where it went down, as if nothing had waited. Held still, it brings
//! "Draw" and "Move centre" beside the finger: slid to or tapped, one is chosen and stays lit until the next press, which does it.
//! A finger that slides over "Move centre" and on moves the mark at once, beside it, where it can be seen.

use super::Pad;
use crate::gesture::{Phase, PointerInput};
use crate::taps::{Pointer, Taps};
use crate::{Point2, Vec2};
use ludwig_book::json::{Out, ToJson};

/// How long the press holds still before it asks.
const HOLD_MS: f64 = 350.0;
/// How far it may stray and still hold: a mouse or pen, and a finger, screen px.
const STILL_PX: [f64; 2] = [4.0, 9.0];
/// The keys' centres from the press, and how far from one still counts as on it.
const OUT: Vec2 = Vec2::new(44.0, -84.0);
const KEY_PX: f64 = 34.0;
/// "Draw" is the first key, "Move centre" the second.
const CENTRE: usize = 1;

/// A press on the mark, from when it went down until its answer is used.
#[derive(Clone, Debug)]
pub(super) struct Asking {
    down: PointerInput,
    /// The keys' centres, once they are out.
    keys: Option<[Point2; 2]>,
    /// The pointer that is down since they came or on one of them.
    finger: Option<u32>,
    /// The key under it, or the one chosen when none is down.
    on: Option<usize>,
}

/// The two keys: where each one that is out has its centre, screen px, and the one that is lit: under the finger, or chosen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AskView {
    pub draw: Option<[f64; 2]>,
    pub centre: Option<[f64; 2]>,
    pub lit: Option<&'static str>,
}

impl ToJson for AskView {
    fn write(&self, out: &mut Out) {
        out.obj().field("draw", &self.draw).field("centre", &self.centre).field("lit", &self.lit);
    }
}

impl Pad {
    /// A press on the mark of the top instrument, where the tool in hand would draw.
    pub(super) fn ask_mark(&mut self, e: &PointerInput) {
        self.instruments.asking = Some(Asking { down: *e, keys: None, finger: Some(e.id), on: None });
    }

    /// Whether a press waits for the time to pass.
    pub(super) fn ask_waits(&self) -> bool {
        self.instruments.asking.as_ref().is_some_and(|a| a.keys.is_none())
    }

    /// The time is `t_ms`: a press that held still brings the keys, inside the view, above it or else below.
    pub(super) fn ask_at(&mut self, t_ms: f64) {
        let (half, mid) = (self.room * 0.5, self.view.at);
        let Some(a) = self.instruments.asking.as_mut().filter(|a| a.keys.is_none()) else { return };
        if t_ms - a.down.t_ms < HOLD_MS {
            return;
        }
        let side = half.x - OUT.x - KEY_PX;
        let x = a.down.at.x.min(mid.x + side).max(mid.x - side);
        let above = a.down.at.y + OUT.y;
        let y = if above - KEY_PX < mid.y - half.y { a.down.at.y - OUT.y } else { above };
        a.keys = Some([Point2::new(x - OUT.x, y), Point2::new(x + OUT.x, y)]);
        self.changed.chrome = true;
    }

    /// An event while a press waits or the keys are out: whether they had it, or `None` when it goes on as ever.
    pub(super) fn asked(&mut self, e: &PointerInput) -> Option<bool> {
        self.instruments.asking.as_ref()?;
        if self.ask_waits() && e.phase == Phase::Move {
            self.ask_at(e.t_ms);
        }
        let a = self.instruments.asking.as_mut()?;
        let mine = a.finger == Some(e.id);
        let Some(keys) = a.keys else {
            let slop = STILL_PX[usize::from(a.down.pointer == Pointer::Touch)];
            if mine && e.phase == Phase::Move && e.at.distance(a.down.at) <= slop {
                return Some(true);
            }
            // It drew all along.
            let down = a.down;
            self.instruments.asking = None;
            self.contact(&down);
            return None;
        };
        let before = a.on;
        let over = keys.iter().position(|k| k.distance(e.at) <= KEY_PX);
        self.changed.chrome = true;
        match e.phase {
            Phase::Move if mine => {
                if before == Some(CENTRE) && over.is_none() {
                    self.instruments.asking = None;
                    return Some(self.takes_centre(e));
                }
                a.on = over;
                Some(true)
            }
            Phase::Up if mine => {
                (a.finger, a.on) = (None, over);
                Some(true)
            }
            Phase::Down if a.finger.is_none() => match (before, over) {
                (None, Some(_)) => {
                    (a.finger, a.on) = (Some(e.id), over);
                    Some(true)
                }
                (Some(CENTRE), _) => {
                    self.instruments.asking = None;
                    Some(self.takes_centre(e))
                }
                (chosen, _) => {
                    self.instruments.asking = None;
                    self.instruments.draws = chosen.is_some();
                    None
                }
            },
            Phase::Move if a.finger.is_none() => None,
            // A second finger, or one that is lost.
            _ => {
                self.ask_ends();
                mine.then_some(true)
            }
        }
    }

    /// The pointer has the mark, which moves as it does from here.
    fn takes_centre(&mut self, e: &PointerInput) -> bool {
        let (at, scope) = (self.view.to_sheet(e.at), self.scope());
        let ins = &mut self.instruments;
        if ins.desk.press_centre(e.id, at, &scope) {
            ins.taken.push(e.id);
            (ins.taps, ins.tapped) = (Taps::new(), None);
        }
        true
    }

    /// The keys go, and the press that waits; whether there were any. Its pointer does nothing more until it lifts.
    pub(super) fn ask_ends(&mut self) -> bool {
        let Some(a) = self.instruments.asking.take() else { return false };
        if let Some(id) = a.finger {
            self.instruments.taken.push(id);
        }
        self.changed.chrome = true;
        a.keys.is_some()
    }

    pub(super) fn ask_view(&self) -> Option<AskView> {
        let a = self.instruments.asking.as_ref()?;
        let at = a.keys?;
        // Chosen, the other goes.
        let out = |i: usize| (a.on == Some(i) || a.on.is_none() || a.finger.is_some()).then_some([at[i].x, at[i].y]);
        Some(AskView {
            draw: out(0),
            centre: out(CENTRE),
            lit: a.on.map(|i| if i == CENTRE { "centre" } else { "draw" }),
        })
    }
}
