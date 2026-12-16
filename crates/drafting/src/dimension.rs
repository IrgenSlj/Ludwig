//! Dimension (docs/PLANE.md 12.3): Ludwig's linear and aligned dimension over the sheet's exact curves.
//!
//! A call names its two points and a point its line passes through, `{"a": ref, "b": ref, "line": ref}`, each a
//! point reference as a line's are ([`crate::call`]). `"along": deg` makes it linear, measured along that direction
//! in whole degrees; without it, it is aligned with its points. A point made by a snap on a curve keeps that
//! construction, so the writer moves the point with its curve. The number is measured in whole millimetres where
//! the sheet is to scale, as a drawing gives it; `"text"` types it instead, and a sheet not to scale needs it.
//!
//! The hand picks the same three references with the line's snaps and builds the same arguments: linear,
//! horizontal or vertical as its line lies off the two points, or aligned after Tab. Where the sheet is not to
//! scale, the pad's number field opens on the dimension laid, to type its number.

use crate::mark;
use crate::refs::{CurveRef, Curves, Ref, TOL};
use crate::tool::{picked, target};
use ludwig_math::angle;
use ludwig_plane::snap::On;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::edit::Edit;
use ludwig_sketchbook::json::{Error, Fields, Value};
use ludwig_sketchbook::model::{Body, Dimension, DimensionKind, ItemId, Measure, Number, Place};
use ludwig_sketchbook::paint;
use ludwig_sketchbook::tool::{Act, Cx, Dimensioner, Draft, Event, Outcome, Status, Tool};

/// What a call reads and the hand's picks build.
struct Args {
    a: Ref,
    b: Ref,
    at: Ref,
    /// Linear along this direction, in degrees; `None`: aligned.
    along: Option<i32>,
    /// A typed number; `None`: measured.
    text: Option<String>,
}

const APART: &str = "its points are not apart along it";

/// Dimension: `{"a": ref, "b": ref, "line": ref, "along": deg, "text": "..."}`, the last two optional.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = |f: Fields| {
        let text = f.opt::<String>("text")?.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty());
        Ok::<_, Error>(Args { a: f.req("a")?, b: f.req("b")?, at: f.req("line")?, along: f.opt("along")?, text })
    };
    let args = Fields::of(args).and_then(read).map_err(|e| e.to_string())?;
    let d = dimension(&args, &crate::call::curves(cx), cx)?;
    if d.text.is_empty() {
        return Err("the sheet is not to scale, so the number cannot be measured: give it as text".into());
    }
    Ok(vec![add(cx, d).1])
}

/// The dimension `args` name on `curves`, in the pen at this zoom, each point kept on the curve its snap named.
fn dimension(args: &Args, curves: &Curves, cx: &Cx) -> Result<Dimension, String> {
    let point = |r: &Ref, name: &str| {
        curves.resolve(r, TOL).ok_or_else(|| format!("{name} does not resolve on the sheet's curves"))
    };
    let (a, b, at) = (point(&args.a, "a")?, point(&args.b, "b")?, point(&args.at, "line")?);
    let kind = args.along.map_or(DimensionKind::Aligned, |deg| DimensionKind::Linear(angle::degree(deg).vec()));
    let mut d = Dimensioner::laid(kind, a, b, Number::Plain, cx);
    if !matches!(d.measure(), Measure::Length(l) if l > TOL.mm()) {
        return Err(APART.into());
    }
    d.at = Some(at);
    *d.on = [kept(&args.a), kept(&args.b), None];
    if let Some(text) = &args.text {
        d.text.clone_from(text);
        d.number = Number::Typed;
    }
    Ok(d)
}

/// The construction a point keeps: a snap's on the sheet's curves; a value or a guide keeps none.
fn kept(r: &Ref) -> Option<On<CurveRef>> {
    match r {
        Ref::On(on) if !on.curves().is_empty() => Some(on.clone()),
        _ => None,
    }
}

/// The edit that keeps a dimension as a new item on the active sheet, in the pen, and its id.
fn add(cx: &mut Cx, d: Dimension) -> (ItemId, Edit) {
    let id = cx.ids.item(cx.book.sheet(cx.sheet));
    let edit = Edit::Add { sheet: cx.sheet.clone(), id: id.clone(), pen: cx.style.pen, body: Body::Dimension(d) };
    (id, edit)
}

/// A linear dimension's direction by where its line lies: horizontal (0°) when `at` lies further above or below
/// the points than beside them, vertical (90°) when further beside; between them, as the points lie widest.
fn level(a: Point2, b: Point2, at: Point2) -> i32 {
    let off = |v: f64, p: f64, q: f64| (v - p.max(q)).max(p.min(q) - v).max(0.0);
    let (dx, dy) = (off(at.x, a.x, b.x), off(at.y, a.y, b.y));
    let wide = (b.x - a.x).abs() >= (b.y - a.y).abs();
    if (dx.max(dy) <= 0.0 && wide) || dy > dx { 0 } else { 90 }
}

pub(crate) fn tool() -> Box<dyn Tool> {
    Box::new(Dimensioning::default())
}

/// Two picks for the points, a third for the line.
#[derive(Clone, Debug, Default)]
struct Dimensioning {
    /// The points picked, each with the reference it came from.
    picks: Vec<(Point2, Ref)>,
    /// Aligned with its points, after Tab; else linear.
    aligned: bool,
    cursor: Option<Point2>,
    /// The pad's number field, open on a dimension laid where the sheet is not to scale.
    typing: Dimensioner,
}

impl Dimensioning {
    /// The arguments the two picks and a third build.
    fn args(&self, at: (Point2, Ref)) -> Option<Args> {
        let [(pa, a), (pb, b)] = self.picks.as_slice() else { return None };
        let along = (!self.aligned).then(|| level(*pa, *pb, at.0));
        Some(Args { a: a.clone(), b: b.clone(), at: at.1, along, text: None })
    }

    fn pick(&mut self, p: Point2, cx: &mut Cx) -> Outcome {
        let (curves, hit) = target(p, cx, self.picks.last().map(|x| x.0), &[]);
        let next = picked(p, &curves, hit.as_ref());
        if self.picks.len() < 2 {
            if self.picks.first().is_some_and(|(a, _)| a.distance(next.0) <= TOL.mm()) {
                return Outcome::refusal(APART);
            }
            self.picks.push(next);
            return self.hover(p, cx);
        }
        let Some(args) = self.args(next) else { return Outcome::clear() };
        let Ok(d) = dimension(&args, &curves, cx) else { return Outcome::refusal(APART) };
        self.picks.clear();
        let pen = cx.style.pen;
        let (id, edit) = add(cx, d.clone());
        let shown = if d.text.is_empty() { self.typing.open(id, d, pen) } else { Outcome::clear() };
        Outcome { edits: vec![edit], ..shown }
    }

    /// The draft: the dimension as the next pick would lay it, and the target's mark.
    fn hover(&mut self, p: Point2, cx: &Cx) -> Outcome {
        self.cursor = Some(p);
        let (curves, hit) = target(p, cx, self.picks.last().map(|x| x.0), &[]);
        let next = picked(p, &curves, hit.as_ref());
        let pen = cx.style.pen;
        let laid = match self.picks.as_slice() {
            [(a, _)] if a.distance(next.0) > TOL.mm() => {
                Some(Dimensioner::laid(DimensionKind::Aligned, *a, next.0, Number::Plain, cx))
            }
            [_, _] => self.args(next).and_then(|args| dimension(&args, &curves, cx).ok()),
            _ => None,
        };
        let mut parts = laid.map(|d| paint::dimension(&d, pen, &Place::IDENTITY)).unwrap_or_default();
        parts.extend(hit.as_ref().map(|s| mark::mark(s, cx.units_per_px)));
        Outcome::draft(Draft { parts, hidden: Vec::new() })
    }
}

impl Tool for Dimensioning {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        if self.typing.busy() {
            // A press elsewhere keeps the number typed; its release picks.
            return match ev {
                Event::Begin { .. } => self.typing.finish(cx),
                _ => Outcome::default(),
            };
        }
        match *ev {
            Event::End { p, .. } => self.pick(p.at, cx),
            Event::Move { p } | Event::Hover { p } => self.hover(p.at, cx),
            Event::Cancel => self.abort(),
            _ => Outcome::default(),
        }
    }

    fn finish(&mut self, cx: &mut Cx) -> Outcome {
        self.picks.clear();
        self.typing.finish(cx)
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        if self.typing.busy() {
            return self.typing.act(act, cx);
        }
        match (act, self.cursor) {
            (Act::Cycle, Some(p)) => {
                self.aligned = !self.aligned;
                self.hover(p, cx)
            }
            _ => Outcome::default(),
        }
    }

    fn status(&self) -> Status {
        if self.typing.busy() {
            return self.typing.status();
        }
        let choice = (!self.picks.is_empty()).then_some([usize::from(self.aligned), 2]);
        Status { choice, ..Status::default() }
    }

    fn abort(&mut self) -> Outcome {
        self.picks.clear();
        self.typing.abort()
    }

    fn busy(&self) -> bool {
        !self.picks.is_empty() || self.typing.busy()
    }

    fn latching(&self) -> bool {
        false
    }

    /// The tool snaps on its own; the pad's aids would move the point first.
    fn aided(&self) -> bool {
        false
    }
}
