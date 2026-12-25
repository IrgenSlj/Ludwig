//! The building's grid by hand (A3, V228): a pick sets its corner, then each number typed is one more line so far on from the last,
//! to the right or up as the pointer is, and each pick is a line where it falls.

use super::{first, set};
use crate::steps::{Found, Heard, Steps, Takes, hand, shown};
use ludwig_book::Point2;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::grid::{GridDef, Row};
use ludwig_book::json;
use ludwig_book::model::Anchor;
use ludwig_book::paint::{Geom, Part};
use ludwig_sketchbook::tool::talk::{Number, Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, GUIDE, Outcome, Tool};

struct Layer {
    /// The first pick, while there is no grid.
    corner: Option<Point2>,
    /// Where the pointer was last.
    over: Point2,
    /// How many lines a step makes.
    times: Option<f64>,
    /// How far a new grid is turned, in degrees.
    turned: f64,
}

pub(super) fn tool() -> Box<dyn Tool> {
    hand(Layer { corner: None, over: Point2::default(), times: Some(1.0), turned: 0.0 })
}

/// A place that is typed, from the last line on, or picked, from the corner.
enum To {
    On(f64),
    At(Point2),
}

fn frame(cx: &Cx) -> Result<Frame, &'static str> {
    if !cx.layered {
        return Err("a sketch has no grid");
    }
    match cx.active().map(|s| &s.head.anchor) {
        Some(Anchor::View { frame, .. }) if frame.is_plan() => Ok(*frame),
        _ => Err("the grid is laid on a floor plan"),
    }
}

impl Layer {
    /// The grid there is, or the one that begins at the corner.
    fn def(&self, cx: &Cx) -> Option<GridDef> {
        cx.book.live_grid().map(|g| g.def.clone()).or_else(|| {
            let mut def = GridDef::new(self.corner?, self.turned);
            def.lay(Row::Across, &[0.0]);
            def.lay(Row::Up, &[0.0]);
            Some(def)
        })
    }

    /// The grid with the lines of this step.
    fn with(&self, mut def: GridDef, to: &To, cx: &Cx) -> Result<GridDef, &'static str> {
        let over = if let To::At(p) = to { *p } else { self.over };
        let over = frame(cx)?.to_world(over).ok_or("the grid is laid on a floor plan")?;
        let last = [Row::Across, Row::Up].map(|row| def.row(row).last().map_or(0.0, |l| l.place));
        let at = def.places(over);
        // The way the pointer lies from the last crossing says which row.
        let up = (at[1] - last[1]).abs() > (at[0] - last[0]).abs();
        let (row, i) = if up { (Row::Up, 1) } else { (Row::Across, 0) };
        let step = if let To::On(step) = to { *step } else { at[i] - last[i] };
        for n in 1..=self.times.map_or(1, |n| n as usize) {
            let place = last[i] + step * n as f64;
            if def.row(row).iter().any(|l| (l.place - place).abs() <= crate::refs::TOL.mm()) {
                return Err("a line of the grid is there");
            }
            def.add_next(row, place);
        }
        Ok(def)
    }

    fn make(&mut self, to: &To, cx: &mut Cx) -> Outcome {
        let Some(def) = self.def(cx) else { return Outcome::refusal("pick the corner of the grid first") };
        let def = match self.with(def, to, cx) {
            Ok(def) => def,
            Err(why) => return Outcome::refusal(why),
        };
        self.corner = None;
        let edits: Vec<Edit> = match cx.book.live_grid() {
            Some(grid) => set(grid, def),
            None => first(cx, def),
        };
        Outcome::commit(edits)
    }
}

impl Steps for Layer {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Place(None)
    }

    fn step(&mut self, Found { at, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        self.over = at;
        let frame = match frame(cx) {
            Ok(frame) => frame,
            Err(why) if take => return Outcome::refusal(why),
            Err(_) => return Outcome::clear(),
        };
        let Some(def) = self.def(cx) else {
            if take {
                self.corner = frame.to_world(at).map(|p| Point2::new(p.x, p.y));
            }
            return shown(mark, None);
        };
        if take {
            return self.make(&To::At(at), cx);
        }
        let lines = self.with(def, &To::At(at), cx).map(|def| def.on(&frame)).unwrap_or_default();
        shown(mark, [Part { geom: Geom::Lines { segs: lines, width: cx.units_per_px }, colour: GUIDE }])
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        match act {
            Act::Text { text, .. } => {
                let numbers =
                    json::from_str::<Vec<Option<f64>>>(text).unwrap_or_else(|_| vec![json::from_str(text).ok()]);
                self.times = numbers[0].filter(|n| (1.0..=MOST).contains(n));
                self.turned = numbers.get(1).copied().flatten().unwrap_or(self.turned);
                Heard::Again
            }
            Act::Measure(step) => Heard::Done(self.make(&To::On(*step), cx)),
            _ => Heard::Not,
        }
    }

    fn forget(&mut self) {
        self.corner = None;
    }

    fn begun(&self) -> bool {
        self.corner.is_some()
    }

    fn aims(&self) -> bool {
        true
    }

    fn talk(&self, at: &Where) -> Talk {
        let there = at.book.live_grid().is_some();
        let talk = Talk::new(if there || self.begun() {
            "Point right or up and type the step to the next line, or pick where it goes"
        } else {
            "Pick the corner of the grid"
        });
        let talk = talk.step(Step::Own("Step"));
        let talk = talk.number(&["steps_across", "steps_up"], "Times", Number::count(self.times, 1));
        if there { talk } else { talk.number(&["turned"], "Turned", Number::angle(Some(self.turned))) }
    }
}

/// The most lines of one step.
const MOST: f64 = 100.0;
