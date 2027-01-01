//! Revolve by two picks and by call (K3b): a closed path of a figure, with the closed paths in it as holes, is turned about a
//! straight line of the figure, a construction line, one drawn for it or a side of the outline itself. The part only names them, so the solid
//! follows the drawing. It may rise along the line on the way: a round ramp, a rail, a spring.

use crate::Command;
use crate::extrude::{self, NO_FIGURE, NONE_CLOSED, NOT_CLOSED, closed, figure, hollows, on_figure};
use crate::fields;
use crate::refs::{TOL, segment};
use crate::steps::{Found, Heard, Steps, Takes, drawn, hand, numbers, shown, unused};
use ludwig_book::edit::Edit;
use ludwig_book::json::Value;
use ludwig_book::model::{How, Item, ItemId, Sheet, Turn, WHOLE_TURN};
use ludwig_book::part::axis;
use ludwig_book::refs::CurveRef;
use ludwig_ops::table::ludwig;
use ludwig_plane::path::Path as Laid;
use ludwig_plane::place::Motion;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Number, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Outcome, Status, Tool};
use std::borrow::Cow;

pub(crate) const COMMAND: Command = Command::new(
    "Turns a closed path about an axis to a solid.",
    Entry::tool(&ludwig::REVOLVE, tool, Call::new(call, r#"{"outline":"room","axis":{"item":"room"}}"#)),
    &[
        fields::OUTLINE,
        (
            "axis",
            r##"{"$ref":"#/$defs/curve","description":"The straight line the outline is turned about: a construction line, an item drawn for it, or a side of a path by its span. The outline may touch it but lies on one side."}"##,
        ),
        fields::DEGREES,
        fields::RISE,
        fields::PITCH,
        fields::HOLES,
        fields::NAME,
        fields::ORIGINS,
        fields::SHIFTS,
        fields::PART,
        fields::LAYER,
    ],
);

const NO_LINE: &str =
    "pick a straight line to turn it about: a construction line, one drawn beside it, or a side of the outline";
const ACROSS: &str = "the outline lies on both sides of that line";
const ANGLE: &str = "type up to 360 degrees, either way, or nothing for all the way round";
const TURNS: &str = "what rises as it turns goes round up to 100 times, either way";
const TOUCHES: &str = "the outline touches that line: what rises as it turns keeps clear of it";

/// The line of an item a part can turn about, where it lies.
fn line(item: &Item, span: usize) -> Option<[Point2; 2]> {
    (!item.meta.deleted).then(|| axis(item, span))?
}

fn how(turn: Turn, outline: &Laid, at: [Point2; 2]) -> Result<How, &'static str> {
    if turn.fault().is_some() {
        return Err(if turn.rise == 0.0 { ANGLE } else { TURNS });
    }
    if crate::split::crosses(outline, at) {
        return Err(ACROSS);
    }
    let touches = |[right, left]: [f64; 2]| right <= TOL.mm() && left >= -TOL.mm();
    if turn.rise != 0.0 && crate::split::beside(outline, at).is_some_and(touches) {
        return Err(TOUCHES);
    }
    Ok(How::Turn(turn))
}

/// How far it goes round when one turn takes `pitch` of the rise, the way it went so far.
fn round(rise: f64, pitch: f64, so_far: f64) -> f64 {
    (WHOLE_TURN * rise / pitch).abs().copysign(so_far)
}

/// `{"outline": item id, "axis": {"item": id, "span": n}}` on a figure: the part, turned all the way about that straight
/// span, or by `"degrees"`, right-handed about it as it runs, and by `"rise"` along it; `"pitch"` says how much of that each turn
/// takes. The rest is as for Extrude.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    extrude::called(args, cx, |fields, sheet, outline, was| {
        let was = match was {
            Some(How::Turn(turn)) => Some(turn),
            Some(how) => return Err(extrude::changed_by(how).into()),
            None => None,
        };
        let about = fields.opt::<CurveRef>("axis").map_err(|e| e.to_string())?;
        let about = about.or_else(|| was.map(|t| t.about.clone())).ok_or("name the line it turns about: `axis`")?;
        let number = |key: &str| fields.opt::<f64>(key).map_err(|e| e.to_string());
        let so_far = was.map_or(WHOLE_TURN, |t| t.degrees);
        let rise = number("rise")?.or(was.map(|t| t.rise)).unwrap_or(0.0);
        let degrees = match (number("degrees")?, number("pitch")?) {
            (Some(_), Some(_)) => return Err("give `degrees` or `pitch`, one of the two".into()),
            (_, Some(_)) if rise == 0.0 => return Err("`pitch` shares out a `rise`: give that too".into()),
            (_, Some(pitch)) => round(rise, pitch, so_far),
            (degrees, None) => degrees.unwrap_or(so_far),
        };
        let at = sheet.item(&about.item).and_then(|i| line(i, about.span));
        let at = at.ok_or_else(|| format!("`axis` is no straight line of this figure: {}", about.item.0))?;
        Ok(how(Turn { about, degrees, rise }, outline, at)?)
    })
}

pub(crate) fn tool() -> Box<dyn Tool> {
    hand(Revolve { degrees: WHOLE_TURN, rise: 0.0, pitch: None, of: Vec::new() })
}

/// The outline is picked, then the line. Over a line the image of the outline on its other side shows what comes.
struct Revolve {
    /// No number where what is typed is none.
    degrees: f64,
    /// How far it goes along the line meanwhile.
    rise: f64,
    /// How much of that each turn takes, where that was typed and not how far it goes round.
    pitch: Option<f64>,
    of: Vec<ItemId>,
}

/// The nearest curve under the pointer of which `of` makes something. Of two on each other either will do.
fn under<T>(cx: &Cx, at: Point2, of: impl Fn(&CurveRef) -> Option<T>) -> Option<T> {
    let curves = crate::refs::curves(cx);
    let mut best = (cx.aperture(), None);
    for (i, curve) in curves.iter() {
        let far = curve.nearest(at).map_or(f64::INFINITY, |(_, p)| p.distance(at));
        if far <= best.0
            && let Some(found) = curves.key(i).and_then(&of)
        {
            best = (far, Some(found));
        }
    }
    best.1
}

fn outline_at(cx: &Cx, sheet: &Sheet, at: Point2) -> Option<ItemId> {
    let on = under(cx, at, |key| sheet.item(&key.item).and_then(closed).map(|_| key.item.clone()));
    on.or_else(|| extrude::outline_at(cx, Err(NOT_CLOSED), at).ok())
}

fn axis_at(cx: &Cx, sheet: &Sheet, at: Point2) -> Option<(CurveRef, [Point2; 2])> {
    under(cx, at, |key| Some((key.clone(), line(sheet.item(&key.item)?, key.span)?)))
}

impl Revolve {
    /// One number is how far it goes round; more are that, the rise, and how much of it a turn takes. Of the first and the last
    /// the one that is new counts.
    fn typed(&mut self, text: &str) {
        let typed = numbers(text);
        let [degrees, rise, pitch] = [0, 1, 2].map(|k| typed.get(k).copied().flatten());
        if degrees != Some(self.degrees) {
            self.pitch = None;
        } else if pitch != self.each() {
            self.pitch = pitch.filter(|p| *p > 0.0);
        }
        self.rise = rise.unwrap_or(0.0);
        self.pitch = self.pitch.filter(|_| self.rise != 0.0);
        let degrees = degrees.unwrap_or(f64::NAN);
        self.degrees = self.pitch.map_or(degrees, |pitch| round(self.rise, pitch, degrees));
    }

    /// How much of the rise one turn takes.
    fn each(&self) -> Option<f64> {
        let each = self.pitch.unwrap_or((WHOLE_TURN * self.rise / self.degrees).abs());
        Some(each).filter(|n| self.rise != 0.0 && n.is_finite())
    }

    fn pick(&mut self, at: Point2, cx: &mut Cx) -> Result<Outcome, Cow<'static, str>> {
        let (sheet, _) = figure(cx)?;
        self.of.retain(|id| sheet.item(id).and_then(closed).is_some());
        if self.of.is_empty() {
            self.of.push(outline_at(cx, sheet, at).ok_or(NOT_CLOSED)?);
            return Ok(self.show(cx, None));
        }
        let (about, at) = axis_at(cx, sheet, at).ok_or(NO_LINE)?;
        // The line it turns about may have been selected with them.
        let of: Vec<ItemId> = self.of.iter().filter(|id| **id != about.item || self.of.len() == 1).cloned().collect();
        let out = extrude::made_of(cx, &of, |outline| {
            how(Turn { about: about.clone(), degrees: self.degrees, rise: self.rise }, outline, at)
        })?;
        self.of.clear();
        Ok(out)
    }

    /// The outlines in hand or the one under the pointer with their holes, and over a line that line and their image: where they
    /// are after half a turn, so moved along by what they rise till then.
    fn show(&self, cx: &Cx, hover: Option<Point2>) -> Outcome {
        let mut paths = Vec::new();
        let Ok((sheet, _)) = figure(cx) else { return shown(None, None) };
        let under = hover.filter(|_| self.of.is_empty()).and_then(|at| outline_at(cx, sheet, at));
        for id in self.of.iter().chain(&under) {
            if let Some(outline) = sheet.item(id).and_then(closed) {
                paths.extend(hollows(cx.book, sheet, id, &outline).iter().filter_map(|id| closed(sheet.item(id)?)));
                paths.push(outline);
            }
        }
        if !self.of.is_empty()
            && let Some((_, [a, b])) = hover.and_then(|at| axis_at(cx, sheet, at))
            && let Ok(over) = Motion::mirrored(a, b, TOL)
        {
            let half = Some(0.5 * self.rise * WHOLE_TURN / self.degrees.abs()).filter(|h| h.is_finite());
            let along = Motion::moved((b - a) * (half.unwrap_or(0.0) / a.distance(b)));
            let image = |path: &Laid| along.path(&over.path(path, TOL).ok()?, TOL).ok();
            let images: Vec<Laid> = paths.iter().filter_map(image).collect();
            paths.extend(images);
            paths.extend(segment(a, b, TOL));
        }
        shown(None, paths.into_iter().map(|path| drawn(cx, path)))
    }
}

impl Steps for Revolve {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        if self.of.is_empty() { Takes::Outline } else { Takes::Curve }
    }

    fn step(&mut self, Found { at, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        if take { self.pick(at, cx).unwrap_or_else(Outcome::refusal) } else { self.show(cx, Some(at)) }
    }

    fn heard(&mut self, act: &Act, _cx: &mut Cx) -> Heard {
        let Act::Text { text, .. } = act else { return Heard::Not };
        match text.is_empty() {
            true => (self.degrees, self.rise, self.pitch) = (WHOLE_TURN, 0.0, None),
            false => self.typed(text),
        }
        Heard::Done(Outcome::default())
    }

    fn given(&mut self, items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        self.of = if figure(cx).is_ok() { extrude::outlines(cx, &items) } else { Vec::new() };
        if self.of.is_empty() { unused(&items, NONE_CLOSED) } else { self.show(cx, None) }
    }

    fn forget(&mut self) {
        self.of.clear();
    }

    fn begun(&self) -> bool {
        !self.of.is_empty()
    }

    fn status(&self) -> Status {
        Status { choice: Some([usize::from(!self.of.is_empty()), 2]), ..Status::default() }
    }

    fn talk(&self, at: &Where) -> Talk {
        let wants = match self.of[..] {
            _ if !on_figure(at) => NO_FIGURE,
            [_, ..] => "Pick the straight line it turns about, or a side of it · Esc ends",
            [] => "Pick the outline, then the line it turns about",
        };
        let turned = Some(self.degrees).filter(|n| n.is_finite());
        let talk = Talk::new(wants).number(&["degrees"], "Turned", Number::angle(turned)).number(
            &["rise"],
            "Rise",
            Number::offset(Some(self.rise)),
        );
        if self.rise == 0.0 { talk } else { talk.number(&["pitch"], "Each turn", Number::length(self.each())) }
    }
}
