//! Revolve by two picks and by call (K3b): a closed path of a figure, with the closed paths in it as holes, is turned about a
//! straight line of the figure, a construction line, one drawn for it or a side of the outline itself. The part only names them, so the solid
//! follows the drawing.

use crate::Command;
use crate::extrude::{self, NO_FIGURE, NONE_CLOSED, NOT_CLOSED, closed, figure, holes, on_figure};
use crate::fields;
use crate::refs::{TOL, segment};
use crate::steps::{Found, Heard, Steps, Takes, drawn, hand, shown, unused};
use ludwig_book::edit::Edit;
use ludwig_book::json::{self, Value};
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

pub(crate) const COMMAND: Command = Command::new(
    "Makes a solid by turning a closed path about an axis.",
    Entry::tool(&ludwig::REVOLVE, tool, Call::new(call, r#"{"outline":"room","axis":{"item":"room"}}"#)),
    &[
        fields::OUTLINE,
        (
            "axis",
            r##"{"$ref":"#/$defs/curve","description":"The straight line the outline is turned about: a construction line, an item drawn for it, or a side of a path by its span. The outline may touch it but lies on one side."}"##,
        ),
        fields::DEGREES,
        fields::HOLES,
        fields::NAME,
        fields::ORIGINS,
        fields::PART,
    ],
);

const NO_LINE: &str =
    "pick a straight line to turn it about: a construction line, one drawn beside it, or a side of the outline";
const ACROSS: &str = "the outline lies on both sides of that line";
const ANGLE: &str = "type up to 360 degrees, either way, or nothing for all the way round";

/// The line of an item a part can turn about, where it lies.
fn line(item: &Item, span: usize) -> Option<[Point2; 2]> {
    (!item.meta.deleted).then(|| axis(item, span))?
}

fn how(degrees: f64, outline: &Laid, about: CurveRef, at: [Point2; 2]) -> Result<How, &'static str> {
    if degrees == 0.0 || !(-WHOLE_TURN..=WHOLE_TURN).contains(&degrees) {
        return Err(ANGLE);
    }
    if crate::split::crosses(outline, at) {
        return Err(ACROSS);
    }
    Ok(How::Turn(Turn { about, degrees }))
}

/// `{"outline": item id, "axis": {"item": id, "span": n}}` on a figure: the part, turned all the way about that straight
/// span, or by `"degrees"`, right-handed about it as it runs. The rest is as for Extrude.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    extrude::called(args, cx, |fields, sheet, outline, was| {
        let was = match was {
            Some(How::Depth(_)) => return Err("it goes by a depth: `extrude` changes it".into()),
            Some(How::Turn(turn)) => Some(turn),
            None => None,
        };
        let about = fields.opt::<CurveRef>("axis").map_err(|e| e.to_string())?;
        let about = about.or_else(|| was.map(|t| t.about.clone())).ok_or("name the line it turns about: `axis`")?;
        let degrees = fields.or("degrees", was.map_or(WHOLE_TURN, |t| t.degrees)).map_err(|e| e.to_string())?;
        let at = sheet.item(&about.item).and_then(|i| line(i, about.span));
        let at = at.ok_or_else(|| format!("`axis` is no straight line of this figure: {}", about.item.0))?;
        Ok(how(degrees, outline, about, at)?)
    })
}

pub(crate) fn tool() -> Box<dyn Tool> {
    hand(Revolve { degrees: WHOLE_TURN, of: Vec::new() })
}

/// The outline is picked, then the line. Over a line the image of the outline on its other side shows what comes.
struct Revolve {
    /// No number where what is typed is none.
    degrees: f64,
    of: Vec<ItemId>,
}

/// The nearest curve under the pointer of which `of` makes something. Of two on each other either will do.
fn under<T>(cx: &Cx, at: Point2, of: impl Fn(&CurveRef) -> Option<T>) -> Option<T> {
    let curves = crate::call::curves(cx);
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
    under(cx, at, |key| sheet.item(&key.item).and_then(closed).map(|_| key.item.clone()))
}

fn axis_at(cx: &Cx, sheet: &Sheet, at: Point2) -> Option<(CurveRef, [Point2; 2])> {
    under(cx, at, |key| Some((key.clone(), line(sheet.item(&key.item)?, key.span)?)))
}

impl Revolve {
    fn pick(&mut self, at: Point2, cx: &mut Cx) -> Result<Outcome, &'static str> {
        let (sheet, _) = figure(cx)?;
        self.of.retain(|id| sheet.item(id).and_then(closed).is_some());
        if self.of.is_empty() {
            self.of.push(outline_at(cx, sheet, at).ok_or(NOT_CLOSED)?);
            return Ok(self.show(cx, None));
        }
        let (about, at) = axis_at(cx, sheet, at).ok_or(NO_LINE)?;
        // The line it turns about may have been selected with them.
        let of: Vec<ItemId> = self.of.iter().filter(|id| **id != about.item || self.of.len() == 1).cloned().collect();
        let out = extrude::made_of(cx, &of, |outline| how(self.degrees, outline, about.clone(), at))?;
        self.of.clear();
        Ok(out)
    }

    /// The outlines in hand or the one under the pointer with their holes, and over a line that line and their image.
    fn show(&self, cx: &Cx, hover: Option<Point2>) -> Outcome {
        let mut paths = Vec::new();
        let Ok((sheet, _)) = figure(cx) else { return shown(None, None) };
        let under = hover.filter(|_| self.of.is_empty()).and_then(|at| outline_at(cx, sheet, at));
        for id in self.of.iter().chain(&under) {
            if let Some(outline) = sheet.item(id).and_then(closed) {
                paths.extend(holes(sheet, &id.0, &outline).iter().filter_map(|id| closed(sheet.item(id)?)));
                paths.push(outline);
            }
        }
        if !self.of.is_empty()
            && let Some((_, [a, b])) = hover.and_then(|at| axis_at(cx, sheet, at))
            && let Ok(over) = Motion::mirrored(a, b, TOL)
        {
            let images: Vec<Laid> = paths.iter().filter_map(|path| over.path(path, TOL).ok()).collect();
            paths.extend(images);
            paths.extend(segment(a, b, TOL));
        }
        shown(None, paths.into_iter().map(|path| drawn(cx, path)))
    }
}

impl Steps for Revolve {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Side
    }

    fn step(&mut self, Found { at, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        if take { self.pick(at, cx).unwrap_or_else(Outcome::refusal) } else { self.show(cx, Some(at)) }
    }

    fn heard(&mut self, act: &Act, _cx: &mut Cx) -> Heard {
        let Act::Text { text, .. } = act else { return Heard::Not };
        self.degrees = if text.is_empty() { WHOLE_TURN } else { json::from_str(text).unwrap_or(f64::NAN) };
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
        Talk::new(wants).number(&["degrees"], "Turned", Number::angle(turned))
    }
}
