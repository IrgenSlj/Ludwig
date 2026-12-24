//! Revolve by two picks and by call (K3b): a closed path of a figure, with the closed paths in it as holes, is turned about a
//! straight line of the figure, one drawn for it or a side of the outline itself. The part only names them, so the solid
//! follows the drawing.

use crate::fields;
use ludwig_book::edit::Edit;
use ludwig_book::json::{self, Value};
use ludwig_book::model::{self, Body, How, Item, ItemId, Path, Place, Sheet, Turn, WHOLE_TURN};
use ludwig_book::paint;
use ludwig_book::refs::CurveRef;
use ludwig_ops::table::ludwig;
use ludwig_plane::path::Path as Laid;
use ludwig_plane::place::Motion;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Takes};
use ludwig_sketchbook::tool::talk::{Number, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Event, Outcome, Status, Tool};

use crate::cut::placed_path;
use crate::extrude::{self, NO_FIGURE, NOT_CLOSED, closed, figure, holes, on_figure};
use crate::refs::{TOL, segment};
use crate::tool::APERTURE_PX;

/// The command as it is offered.
pub(crate) const ENTRY: Entry =
    Entry::tool(&ludwig::REVOLVE, tool, Call::new(call, r#"{"outline":"room","axis":{"item":"room"}}"#));

/// What a program writes to call `revolve`.
pub(crate) const TAKES: Takes = Takes {
    id: "revolve",
    fields: &[
        fields::OUTLINE,
        (
            "axis",
            r##"{"$ref":"#/$defs/curve","description":"The straight line the outline is turned about: an item drawn for it, or a side of a path by its span. The outline may touch it but lies on one side."}"##,
        ),
        fields::DEGREES,
        fields::HOLES,
        fields::NAME,
        fields::ORIGINS,
    ],
};

const NO_LINE: &str = "pick a straight line to turn it about: one drawn beside it, or a side of the outline";
const ACROSS: &str = "the outline lies on both sides of that line";
const ANGLE: &str = "type up to 360 degrees, either way, or nothing for all the way round";

/// A straight span of an item, where it lies.
fn line(item: &Item, span: usize) -> Option<[Point2; 2]> {
    let Body::Path(path) = &item.body else { return None };
    let laid = placed_path(item, &path.path).ok().filter(|_| !item.meta.deleted)?;
    Path { path: laid, ..path.clone() }.side(span)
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
    extrude::called(args, cx, |fields, sheet, outline| {
        let about: CurveRef = fields.req("axis").map_err(|e| e.to_string())?;
        let degrees = fields.or("degrees", WHOLE_TURN).map_err(|e| e.to_string())?;
        let at = sheet.item(&about.item).and_then(|i| line(i, about.span));
        let at = at.ok_or_else(|| format!("`axis` is no straight line of this figure: {}", about.item.0))?;
        Ok(how(degrees, outline, about, at)?)
    })
}

pub(crate) fn tool() -> Box<dyn Tool> {
    Box::new(Revolve { degrees: WHOLE_TURN, of: None, hover: None })
}

/// The outline is picked, then the line. Over a line the image of the outline on its other side shows what comes.
struct Revolve {
    /// No number where what is typed is none.
    degrees: f64,
    of: Option<ItemId>,
    hover: Option<Point2>,
}

/// The nearest curve under the pointer of which `of` makes something. Of two on each other either will do.
fn under<T>(cx: &Cx, at: Point2, of: impl Fn(&CurveRef) -> Option<T>) -> Option<T> {
    let curves = crate::call::curves(cx);
    let mut best = (APERTURE_PX * cx.units_per_px, None);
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
        let (sheet, frame) = figure(cx)?;
        let of = self.of.as_ref().and_then(|id| Some((id.clone(), sheet.item(id).and_then(closed)?)));
        let Some((id, outline)) = of else {
            self.of = Some(outline_at(cx, sheet, at).ok_or(NOT_CLOSED)?);
            return Ok(Outcome::draft(self.drawn(cx, None)));
        };
        let (about, at) = axis_at(cx, sheet, at).ok_or(NO_LINE)?;
        let how = how(self.degrees, &outline, about, at)?;
        let holes = holes(sheet, &id.0, &outline);
        let def = extrude::part(cx, (sheet, frame), id, holes, how);
        self.of = None;
        Ok(Outcome { draft: Some(Draft::default()), ..Outcome::commit(extrude::edit(cx, def)) })
    }

    /// The outline in hand or under the pointer with its holes, and over a line that line and their image.
    fn drawn(&self, cx: &Cx, hover: Option<Point2>) -> Draft {
        let mut shown = Vec::new();
        if let Ok((sheet, _)) = figure(cx)
            && let Some(id) = self.of.clone().or_else(|| outline_at(cx, sheet, hover?))
            && let Some(outline) = sheet.item(&id).and_then(closed)
        {
            shown.extend(holes(sheet, &id.0, &outline).iter().filter_map(|id| closed(sheet.item(id)?)));
            shown.push(outline);
            if self.of.is_some()
                && let Some((_, [a, b])) = hover.and_then(|at| axis_at(cx, sheet, at))
                && let Ok(over) = Motion::mirrored(a, b, TOL)
            {
                let images: Vec<Laid> = shown.iter().filter_map(|path| over.path(path, TOL).ok()).collect();
                shown.extend(images);
                shown.extend(segment(a, b, TOL));
            }
        }
        let paint = |path| paint::path(&model::Path::new(path, cx.nib()), cx.style.pen, Place::IDENTITY);
        Draft { parts: shown.into_iter().map(paint).collect(), hidden: Vec::new() }
    }
}

impl Tool for Revolve {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::End { p, .. } => self.pick(p.at, cx).unwrap_or_else(Outcome::refusal),
            Event::Move { p } | Event::Hover { p } => {
                self.hover = Some(p.at);
                Outcome::draft(self.drawn(cx, self.hover))
            }
            Event::Cancel => {
                self.hover = None;
                Outcome::draft(self.drawn(cx, None))
            }
            _ => Outcome::default(),
        }
    }

    fn act(&mut self, act: &Act, _cx: &mut Cx) -> Outcome {
        if let Act::Text { text, .. } = act {
            self.degrees = if text.is_empty() { WHOLE_TURN } else { json::from_str(text).unwrap_or(f64::NAN) };
        }
        Outcome::default()
    }

    fn finish(&mut self, _cx: &mut Cx) -> Outcome {
        self.abort()
    }

    fn abort(&mut self) -> Outcome {
        self.of = None;
        Outcome::clear()
    }

    fn busy(&self) -> bool {
        self.of.is_some()
    }

    fn status(&self) -> Status {
        Status { choice: Some([usize::from(self.of.is_some()), 2]), ..Status::default() }
    }

    fn talk(&self, at: &Where) -> Talk {
        let wants = match self.of {
            _ if !on_figure(at) => NO_FIGURE,
            Some(_) => "Pick the straight line it turns about, or a side of it · Esc ends",
            None => "Pick the outline, then the line it turns about",
        };
        let turned = Some(self.degrees).filter(|n| n.is_finite());
        Talk::new(wants).number(&["degrees"], "Turned", Number::angle(turned))
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
