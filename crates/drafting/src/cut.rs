//! Drafting picks and atomic path edits for the kernel's finite trim and extend operations.

use crate::refs::{CurveRef, Curves, TOL};
use crate::tool::APERTURE_PX;
use ludwig_book::edit::{Edit, Went};
use ludwig_book::group;
use ludwig_book::json::{Fields, Value};
use ludwig_book::layer::Ink;
use ludwig_book::model::{self, Body, Item, ItemId};
use ludwig_book::paint;
use ludwig_ops::table::ludwig;
use ludwig_plane::curve::{Curve, Refusal};
use ludwig_plane::cut::{self, End, Fault};
use ludwig_plane::parts;
use ludwig_plane::path::{Path, Span};
use ludwig_plane::place::Motion;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Field, Takes};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Cx, Draft, Event, Outcome, Tool};

const PICK: Field = ("pick", r##"{"$ref":"#/$defs/pick"}"##);
const BOUNDARIES: Field = (
    "boundaries",
    r##"{"type":"array","items":{"$ref":"#/$defs/curve"},"description":"The curves to cut at; every other curve when left out."}"##,
);

/// The command as it is offered.
pub(crate) const TRIM_ENTRY: Entry =
    Entry::tool(&ludwig::TRIM, trim_tool, Call::new(trim_call, r#"{"pick":{"curve":{"item":"wall"},"near":[250,0]}}"#));

/// What a program writes to call `trim`.
pub(crate) const TRIM_TAKES: Takes = Takes { id: "trim", fields: &[PICK, BOUNDARIES] };

/// The command as it is offered.
pub(crate) const EXTEND_ENTRY: Entry = Entry::tool(
    &ludwig::EXTEND,
    extend_tool,
    Call::new(extend_call, r#"{"pick":{"curve":{"item":"wall"},"near":[250,0]},"boundaries":[{"item":"stop"}]}"#),
);

/// What a program writes to call `extend`.
pub(crate) const EXTEND_TAKES: Takes = Takes { id: "extend", fields: &[PICK, BOUNDARIES] };

#[derive(Clone, Copy)]
enum Operation {
    Trim,
    Extend,
}

pub(crate) fn trim_tool() -> Box<dyn Tool> {
    Box::new(Operation::Trim)
}

pub(crate) fn extend_tool() -> Box<dyn Tool> {
    Box::new(Operation::Extend)
}

pub(crate) fn trim_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    Operation::Trim.call(args, cx)
}

pub(crate) fn extend_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    Operation::Extend.call(args, cx)
}

/// A path of the sheet in one or more pieces, the first in its place.
pub(crate) struct Change {
    pub(crate) id: ItemId,
    pub(crate) ink: Ink,
    pub(crate) scale: f64,
    pub(crate) paths: Vec<Piece>,
}

pub(crate) struct Piece {
    pub(crate) path: Path,
    /// What each span is of the cut path.
    sources: Vec<Source>,
}

/// What a span is of the path that was cut.
#[derive(Clone, Copy)]
enum Source {
    New,
    /// This span, or what is left of it: it keeps the name.
    Span(usize),
    /// The stretch of a span between two of its parameters.
    Stretch(usize, f64, f64),
}

impl Source {
    fn kept(&self) -> Option<usize> {
        if let Source::Span(i) = self { Some(*i) } else { None }
    }

    /// Where it went, now that it is `to`.
    fn went(&self, to: CurveRef) -> Option<Went> {
        match *self {
            Source::New => None,
            Source::Span(span) => Some(Went::whole(span, to)),
            Source::Stretch(span, from, till) => Some(Went { span, to, from, till }),
        }
    }
}

impl Piece {
    pub(crate) fn from_parts(
        parts: impl IntoIterator<Item = (Curve, Option<usize>)>,
    ) -> Result<Option<Self>, &'static str> {
        let mut sources = Vec::new();
        let path = path_from(parts.into_iter().map(|(curve, source)| {
            sources.push(source.map_or(Source::New, Source::Span));
            curve
        }))?;
        Ok(path.map(|path| Self { path, sources }))
    }

    /// The pieces of a cut path, end to end; `None` of none.
    pub(crate) fn of(parts: &[parts::Piece]) -> Result<Option<Self>, &'static str> {
        let whole = |p: &parts::Piece| p.from == 0.0 && p.till == 1.0;
        let source = |p| if whole(p) { Source::Span(p.span) } else { Source::Stretch(p.span, p.from, p.till) };
        let path = path_from(parts.iter().map(|p| p.curve))?;
        Ok(path.map(|path| Self { path, sources: parts.iter().map(source).collect() }))
    }

    /// The old span each new one continues whole.
    fn kept(&self) -> Vec<Option<usize>> {
        self.sources.iter().map(Source::kept).collect()
    }

    pub(crate) fn edit(self, sheet: model::SheetId, id: ItemId) -> Edit {
        let kept = self.kept();
        Edit::RebuildPath { sheet, id, path: self.path, kept, moved: Vec::new() }
    }
}

impl Change {
    pub(crate) fn edits(self, cx: &mut Cx) -> Vec<Edit> {
        let mut paths = self.paths.into_iter();
        let first = paths.next().expect("a cut keeps at least one path");
        let (mut moved, mut edits) = (Vec::new(), Vec::new());
        let kept = first.kept();
        if let Some(Body::Path(was)) = cx.active().and_then(|s| s.item(&self.id)).map(|i| &i.body)
            && let Some(now) = was.names.rebuilt(was.count(), &kept)
        {
            let of = |(i, source): (usize, &Source)| {
                let to = CurveRef { item: self.id.clone(), span: now.name(i) };
                source.went(to).filter(|_| source.kept().is_none())
            };
            moved.extend(first.sources.iter().enumerate().filter_map(of));
        }
        for piece in paths {
            let id = cx.ids.item(cx.book.sheet(cx.sheet));
            let of = |(span, source): (usize, &Source)| source.went(CurveRef { item: id.clone(), span });
            moved.extend(piece.sources.iter().enumerate().filter_map(of));
            let body = Body::Path(model::Path::new(piece.path, self.scale));
            let Ink { pen, layer } = self.ink.clone();
            edits.push(Edit::Add { sheet: cx.sheet.clone(), id: id.clone(), pen, layer, body });
            let item = cx.active().and_then(|s| s.item(&self.id));
            edits.extend(item.and_then(|item| group::kept(cx.sheet, item, &id)));
        }
        let (sheet, id) = (cx.sheet.clone(), self.id);
        edits.insert(0, Edit::RebuildPath { sheet, id, path: first.path, kept, moved });
        edits
    }

    pub(crate) fn preview(self) -> Outcome {
        let parts = self
            .paths
            .into_iter()
            .map(|piece| paint::path(&model::Path::new(piece.path, self.scale), self.ink.pen, model::Place::IDENTITY))
            .collect();
        Outcome::draft(Draft { parts, hidden: vec![self.id] })
    }
}

impl Operation {
    fn call(self, args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
        if let Value::Obj(keys) = args
            && keys.iter().any(|(key, _)| !matches!(key.as_str(), "pick" | "boundaries"))
        {
            return Err("expected pick and optional boundaries".into());
        }
        let fields = Fields::of(args).map_err(|e| e.to_string())?;
        let pick = fields.need("pick").and_then(Fields::of).map_err(|e| e.to_string())?;
        let key = pick.req("curve").map_err(|e| e.to_string())?;
        let near = pick.req("near").map_err(|e| e.to_string())?;
        let explicit: Option<Vec<CurveRef>> = fields.opt("boundaries").map_err(|e| e.to_string())?;
        let curves = crate::call::curves(cx);
        let change = self.change(cx, &curves, &key, near, explicit.as_deref())?;
        Ok(change.edits(cx))
    }

    fn change(
        self,
        cx: &Cx,
        curves: &Curves,
        key: &CurveRef,
        near: Point2,
        explicit: Option<&[CurveRef]>,
    ) -> Result<Change, &'static str> {
        let sheet =
            cx.active().filter(|s| !s.head.locked && !s.head.hidden).ok_or("choose a visible, unlocked sheet")?;
        let item = sheet.item(&key.item).filter(|i| !i.meta.deleted).ok_or("picked item is missing")?;
        let Body::Path(body) = &item.body else { return Err("pick an exact path") };
        let placed;
        let path = if item.place.is_identity() {
            &body.path
        } else {
            placed = placed_path(item, &body.path)?;
            &placed
        };
        // A whole ellipse is two spans, and neither bounds the other.
        let own = |k: &CurveRef| if path.ellipse().is_some() { k.item == key.item } else { k == key };
        let boundaries = boundaries(curves, &own, explicit)?;
        let span = body.index(key.span).ok_or("picked span is missing")?;
        let paths = match self {
            Self::Trim => trim_path(path, span, near, boundaries)?,
            Self::Extend => vec![Piece {
                path: extend_path(path, span, near, boundaries)?,
                sources: (0..body.count()).map(Source::Span).collect(),
            }],
        };
        Ok(Change { id: key.item.clone(), ink: cx.book.ink(item), scale: body.scale, paths })
    }
}

pub(crate) fn placed_path(item: &Item, path: &Path) -> Result<Path, &'static str> {
    let model::Place { a, b, t } = item.place;
    let motion = Motion::similar(a, b, t).map_err(|_| "path placement is invalid")?;
    motion.path(path, TOL).map_err(|r| refusal(r.why))
}

fn boundaries(
    curves: &Curves,
    own: &dyn Fn(&CurveRef) -> bool,
    explicit: Option<&[CurveRef]>,
) -> Result<Vec<Curve>, &'static str> {
    match explicit {
        Some([]) => Err("choose at least one boundary"),
        Some(keys) => keys
            .iter()
            .map(|b| {
                if own(b) {
                    Err("the picked span cannot be its own boundary")
                } else {
                    curves.curve(b).ok_or("boundary does not resolve")
                }
            })
            .collect(),
        None => Ok(curves.iter().filter(|(i, _)| !curves.key(*i).is_some_and(own)).map(|(_, c)| *c).collect()),
    }
}

fn trim_path(path: &Path, span: usize, near: Point2, boundaries: Vec<Curve>) -> Result<Vec<Piece>, &'static str> {
    if let Some(round) = path.circle().map(Curve::from).or_else(|| path.ellipse().map(Curve::from)) {
        let result = cut::trim(&round, near, boundaries, TOL).map_err(reason)?;
        return Piece::from_parts(result.after.into_iter().map(|curve| (curve, None))).map(|p| p.into_iter().collect());
    }
    let curves = path.curves();
    let picked = curves.get(span).ok_or("picked span is missing")?;
    let result = cut::trim(picked, near, boundaries, TOL).map_err(reason)?;
    // Two surviving fragments cannot inherit a construction over the whole selected span.
    let source = (!(result.before.is_some() && result.after.is_some())).then_some(span);
    let unchanged = |from: usize, to: usize| (from..to).map(|i| (curves[i], Some(i)));
    let left = unchanged(0, span).chain(result.before.map(|c| (c, source)));
    let right = result.after.into_iter().map(|c| (c, source)).chain(unchanged(span + 1, curves.len()));
    if path.closed() {
        return Piece::from_parts(right.chain(left)).map(|p| p.into_iter().collect());
    }
    Ok([Piece::from_parts(left)?, Piece::from_parts(right)?].into_iter().flatten().collect())
}

fn extend_path(path: &Path, span: usize, near: Point2, boundaries: Vec<Curve>) -> Result<Path, &'static str> {
    if path.closed() {
        return Err("extension needs an open path");
    }
    let mut curves = path.curves().to_vec();
    let picked = curves.get_mut(span).ok_or("picked span is missing")?;
    let end = cut::picked_end(picked, near, TOL).map_err(reason)?;
    if (end == End::Start && span != 0) || (end == End::Finish && span + 1 != path.curves().len()) {
        return Err("pick near a free end of the path");
    }
    *picked = cut::extend(picked, end, boundaries, TOL).map_err(reason)?;
    path_from(curves)?.ok_or("extension produced an empty path")
}

pub(crate) fn path_from(curves: impl IntoIterator<Item = Curve>) -> Result<Option<Path>, &'static str> {
    let mut curves = curves.into_iter().peekable();
    let Some((from, _)) = curves.peek().and_then(Curve::ends) else { return Ok(None) };
    let mut at = from;
    let mut spans = Vec::new();
    for curve in curves {
        let (start, end) = curve.ends().ok_or("expected a finite span")?;
        if start != at {
            return Err("resulting spans do not share an endpoint");
        }
        spans.push(Span::of(&curve));
        at = end;
    }
    Path::new(from, &spans, TOL).map(Some).map_err(|r| refusal(r.why))
}

pub(crate) fn refusal(r: Refusal) -> &'static str {
    match r {
        Refusal::OutOfSpace => "cut leaves model space",
        Refusal::Degenerate => "cut leaves an edge at or below model resolution",
        Refusal::OffCircle => "cut does not meet the arc within model resolution",
    }
}

fn reason(fault: Fault) -> &'static str {
    match fault {
        Fault::InvalidPick => "pick nearer the intended end or interval",
        Fault::PickAtCut => "pick to one side of the boundary",
        Fault::NoBoundary => "no usable boundary in the picked direction or interval",
        Fault::Overlap => "the picked span and a boundary overlap",
        Fault::NoEnd => "a smooth curve ends where it ends; only a line, an arc or an ellipse goes on",
        Fault::Refused(r) => refusal(r),
    }
}

pub(crate) fn nearest(curves: &Curves, near: Point2, aperture: f64) -> Result<&CurveRef, &'static str> {
    let mut best = None;
    let mut closest = f64::INFINITY;
    let mut next = f64::INFINITY;
    for (i, curve) in curves.iter() {
        let Some((_, at)) = curve.nearest(near) else { continue };
        let distance = at.distance(near);
        if distance < closest {
            best = curves.key(i);
            next = closest;
            closest = distance;
        } else {
            next = next.min(distance);
        }
    }
    let key = best.filter(|_| closest <= aperture).ok_or("pick an exact path within the cursor aperture")?;
    if next - closest <= TOL.mm() {
        return Err("pick where one span is clearly nearer");
    }
    Ok(key)
}

impl Tool for Operation {
    fn talk(&self, _at: &Where) -> Talk {
        Talk::new(match self {
            Operation::Trim => "Pick the portion to remove",
            Operation::Extend => "Pick near the end to extend",
        })
    }

    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        let (near, pick) = match *ev {
            Event::End { p, .. } => (p.at, true),
            Event::Move { p } | Event::Hover { p } => (p.at, false),
            Event::Cancel => return Outcome::clear(),
            _ => return Outcome::default(),
        };
        let curves = crate::call::curves(cx);
        let change = nearest(&curves, near, APERTURE_PX * cx.units_per_px)
            .and_then(|key| self.change(cx, &curves, key, near, None));
        match change {
            Ok(change) if pick => Outcome::commit(change.edits(cx)),
            Ok(change) => change.preview(),
            Err(message) if pick => Outcome::refusal(message),
            Err(_) => Outcome::clear(),
        }
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
