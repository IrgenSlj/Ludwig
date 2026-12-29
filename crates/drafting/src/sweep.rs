//! Sweep by two picks and by call (OC15d): a closed path of a figure, with the closed paths in it as holes, is carried along
//! another path of the figure, of lines and arcs: a handrail, a gutter, a frame. It stands upright on that and square to it,
//! and two lines that meet in a corner end in one mitre. The part only names the paths, so the solid follows the drawing.

use crate::Command;
use crate::extrude::{self, NO_FIGURE, NONE_CLOSED, changed_by, figure, laid, on_figure, rings};
use crate::fields;
use crate::refs::{Ref, TOL};
use crate::steps::{Found, Heard, Steps, Takes, drawn, hand, numbers, shown, unused};
use ludwig_book::edit::Edit;
use ludwig_book::json::{self, Fields, Value};
use ludwig_book::model::{Along, How, ItemId, Sheet, Span};
use ludwig_book::part::carries;
use ludwig_math::area::loop_area;
use ludwig_ops::table::ludwig;
use ludwig_plane::curve::Curve;
use ludwig_plane::path::Path as Laid;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Field};
use ludwig_sketchbook::tool::talk::{Number, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Outcome, Status, Tool};
use ludwig_sketchbook::{Point2, Vec2};

const CLIMB: Field = (
    "climb",
    r#"{"type":"number","description":"How much higher the path ends than it starts, evenly along it, in mm: a ramp along a spiral. The path is open and has no corners."}"#,
);

pub(crate) const COMMAND: Command = Command::new(
    "Makes a solid by carrying a closed path along another.",
    Entry::tool(&ludwig::SWEEP, tool, Call::new(call, r#"{"outline":"room","item":"line","rise":900}"#)),
    &[
        fields::OUTLINE,
        fields::ITEM,
        fields::RISE,
        CLIMB,
        fields::AT,
        fields::MIRRORED,
        fields::HOLES,
        fields::NAME,
        fields::ORIGINS,
        fields::PART,
    ],
);

const NO_PATH: &str = "pick the path it goes along: lines and arcs, no ellipse and no smooth curve";
const ITSELF: &str = "that is the outline itself: pick the path it goes along";

/// A path of the figure that an outline can go along, where it lies.
fn way(sheet: &Sheet, id: &ItemId) -> Option<Laid> {
    sheet.item(id).filter(|i| !i.meta.deleted && carries(i)).and_then(laid)
}

/// Why this path cannot go up on the way: a closed one ends where it starts, and at a corner its two sides would lie at
/// different heights.
fn level(path: &Laid, climb: f64) -> Option<&'static str> {
    if climb == 0.0 {
        return None;
    }
    if path.closed() {
        return Some("a closed path ends as high as it starts: it cannot climb");
    }
    let bent = |w: &[Curve]| w[0].tangent(1.0).cross(w[1].tangent(0.0)).abs() > 1e-9;
    path.curves().windows(2).any(bent).then_some("a path that climbs has no corners: round them first, with `fillet`")
}

/// Whether a path is closed and runs clockwise: its right is then the inside.
fn inward(path: &Laid) -> bool {
    let points: Vec<Point2> = path.curves().iter().filter_map(|c| c.ends()).map(|(a, _)| a).collect();
    let spans: Vec<Span> = path.curves().iter().map(|c| c.way()).collect();
    path.closed() && loop_area(&points, &spans, TOL).is_ok_and(|area| area < 0.0)
}

/// `{"outline": item id, "item": the id of the path}` on a figure: the part, upright on the path by the middle of its foot, `"rise"`
/// over it, or by the point `"at"` of its drawing, and `"climb"` higher at its end. What is right on the drawing lies right of the path as it runs, and outside
/// round a closed one; `"mirrored"` turns that round. The rest is as for Extrude.
fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = || {
        let f = Fields::of(args)?;
        let climb = f.opt::<f64>("climb")?;
        let at = f.opt::<Ref>("at")?;
        let curves = at.is_some().then(|| crate::refs::curves(cx));
        let at = at.map(|at| curves.as_ref().and_then(|c| c.resolve(&at, TOL)));
        Ok::<_, json::Error>((at, f.opt::<f64>("rise")?, f.opt::<bool>("mirrored")?, f.opt::<String>("item")?, climb))
    };
    let (at, rise, mirrored, item, climb) = read().map_err(|e| e.to_string())?;
    let at = at.map(|at| at.ok_or("at: reference does not resolve")).transpose()?;
    if at.is_some() && rise.is_some() {
        return Err("give `rise` or `at`, one of the two".into());
    }
    extrude::called(args, cx, |_, sheet, outline, was| {
        let was = match was {
            Some(How::Along(along)) => Some(along),
            Some(how) => return Err(changed_by(how).into()),
            None => None,
        };
        let new = item.map(|id| Along::new(ItemId(id)));
        let mut along = match (was, new) {
            (Some(was), Some(new)) => Along { path: new.path, ..was.clone() },
            (Some(was), None) => was.clone(),
            (None, new) => new.ok_or("name the path it goes along: `item`")?,
        };
        let path = way(sheet, &along.path).ok_or_else(|| format!("`item`: {NO_PATH}"))?;
        if mirrored.is_some() || was.is_none() {
            along.mirrored = mirrored.unwrap_or(false) != inward(&path);
        }
        along.climb = climb.unwrap_or(along.climb);
        level(&path, along.climb).map_or(Ok(()), Err)?;
        if let Some(rise) = rise {
            along.at.y = -rise;
        }
        if let Some(at) = at {
            let foot = Along { at: Vec2::ZERO, ..along.clone() };
            along.at = foot.laid(outline).ok_or("the outline has no height or no width")?.point(at).to_vec();
        }
        Ok(How::Along(along))
    })
}

fn tool() -> Box<dyn Tool> {
    hand(Sweep { of: Vec::new(), rise: Some(0.0), climb: Some(0.0), mirrored: false })
}

/// The outline is picked, then the path.
struct Sweep {
    of: Vec<ItemId>,
    /// How high its foot goes over the path; none where what is typed is no number.
    rise: Option<f64>,
    /// How much higher it ends than it starts.
    climb: Option<f64>,
    mirrored: bool,
}

impl Sweep {
    fn make(&mut self, on: ItemId, cx: &mut Cx) -> Result<Outcome, &'static str> {
        let (sheet, _) = figure(cx)?;
        // The path may have been selected with the outlines.
        let of: Vec<ItemId> = self.of.iter().filter(|id| **id != on).cloned().collect();
        if of.is_empty() {
            return Err(ITSELF);
        }
        let path = way(sheet, &on).ok_or(NO_PATH)?;
        let at = Vec2::new(0.0, -self.rise.ok_or("type how high it goes over the path")?);
        let climb = self.climb.ok_or("type how much higher it ends than it starts")?;
        level(&path, climb).map_or(Ok(()), Err)?;
        let along = Along { at, climb, mirrored: self.mirrored != inward(&path), ..Along::new(on) };
        let out = extrude::made_of(cx, &of, |_| Ok(How::Along(along.clone())))?;
        self.of.clear();
        Ok(out)
    }

    fn show(&self, path: Option<Laid>, cx: &Cx) -> Outcome {
        let held = self.of.iter().filter_map(|id| rings(id, cx).ok()).flatten();
        shown(None, held.chain(path.map(|path| drawn(cx, path))))
    }
}

impl Steps for Sweep {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Curve
    }

    fn step(&mut self, Found { curve, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        if self.of.is_empty() {
            return match curve.and_then(|key| Ok((rings(&key.item, cx)?, key.item))) {
                Err(why) if take => Outcome::refusal(why),
                Err(_) => Outcome::clear(),
                Ok((rings, outline)) => {
                    if take {
                        self.of = vec![outline];
                    }
                    shown(None, rings)
                }
            };
        }
        match curve {
            Ok(key) if take => self.make(key.item, cx).unwrap_or_else(Outcome::refusal),
            Err(why) if take => Outcome::refusal(why),
            Ok(key) => {
                let path = cx.active().and_then(|sheet| way(sheet, &key.item));
                self.show(path, cx)
            }
            Err(_) => self.show(None, cx),
        }
    }

    fn given(&mut self, items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        self.of = if figure(cx).is_ok() { extrude::outlines(cx, &items) } else { Vec::new() };
        if self.of.is_empty() { unused(&items, NONE_CLOSED) } else { self.show(None, cx) }
    }

    fn heard(&mut self, act: &Act, _cx: &mut Cx) -> Heard {
        match act {
            Act::Text { text, .. } => {
                let typed = if text.is_empty() { Vec::new() } else { numbers(text) };
                [self.rise, self.climb] = [0, 1].map(|k| typed.get(k).copied().unwrap_or(Some(0.0)));
            }
            Act::Cycle => self.mirrored = !self.mirrored,
            _ => return Heard::Not,
        }
        Heard::Again
    }

    fn forget(&mut self) {
        self.of.clear();
    }

    fn begun(&self) -> bool {
        !self.of.is_empty()
    }

    fn status(&self) -> Status {
        Status { choice: Some([usize::from(self.mirrored), 2]), ..Status::default() }
    }

    fn talk(&self, at: &Where) -> Talk {
        let wants = match self.of[..] {
            _ if !on_figure(at) => NO_FIGURE,
            [_, ..] => "Pick the path it goes along · Esc ends",
            [] => "Pick the outline, then the path it goes along",
        };
        let [rise, climb] = [self.rise, self.climb].map(Number::offset);
        let talk = Talk::new(wants).is(&["mirrored"], "Mirrored", self.mirrored);
        talk.number(&["rise"], "Rise", rise).number(&["climb"], "Climb", climb)
    }
}
