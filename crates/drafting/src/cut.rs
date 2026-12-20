//! Drafting picks and atomic path edits for the kernel's finite trim and extend operations.

use crate::refs::{self, CurveRef, Curves, TOL};
use crate::tool::APERTURE_PX;
use ludwig_plane::curve::{Curve, Refusal};
use ludwig_plane::cut::{self, End, Fault};
use ludwig_plane::path::Path;
use ludwig_plane::place::Motion;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::edit::Edit;
use ludwig_sketchbook::json::{Fields, Value};
use ludwig_sketchbook::model::{self, Body, Item, ItemId};
use ludwig_sketchbook::paint;
use ludwig_sketchbook::tool::{Cx, Draft, Event, Outcome, Tool};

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

struct Change {
    id: ItemId,
    pen: ludwig_sketchbook::pen::Pen,
    scale: f64,
    paths: Vec<Piece>,
    old_spans: usize,
}

pub(crate) struct Piece {
    pub(crate) path: Path,
    sources: Vec<Option<usize>>,
}

impl Piece {
    pub(crate) fn from_parts(
        parts: impl IntoIterator<Item = (Curve, Option<usize>)>,
    ) -> Result<Option<Self>, &'static str> {
        let mut sources = Vec::new();
        let path = path_from(parts.into_iter().map(|(curve, source)| {
            sources.push(source);
            curve
        }))?;
        Ok(path.map(|path| Self { path, sources }))
    }

    fn record(&self, id: &ItemId, successors: &mut [Option<CurveRef>]) {
        for (span, source) in self.sources.iter().enumerate() {
            if let Some(source) = source {
                successors[*source] = Some(CurveRef { item: id.clone(), span });
            }
        }
    }

    pub(crate) fn edit(self, sheet: model::SheetId, id: ItemId, old_spans: usize) -> Edit {
        let mut successors = vec![None; old_spans];
        self.record(&id, &mut successors);
        Edit::RebuildPath { sheet, id, path: self.path, successors }
    }
}

impl Change {
    fn edits(self, cx: &mut Cx) -> Vec<Edit> {
        let mut paths = self.paths.into_iter();
        let first = paths.next().expect("a cut keeps at least one path");
        let mut successors = vec![None; self.old_spans];
        first.record(&self.id, &mut successors);
        let mut edits = Vec::new();
        for piece in paths {
            let id = cx.ids.item(cx.book.sheet(cx.sheet));
            piece.record(&id, &mut successors);
            let body = Body::Path(model::Path { path: piece.path, scale: self.scale });
            edits.push(Edit::Add { sheet: cx.sheet.clone(), id, pen: self.pen, body });
        }
        edits.insert(0, Edit::RebuildPath { sheet: cx.sheet.clone(), id: self.id, path: first.path, successors });
        edits
    }

    fn preview(self) -> Outcome {
        let parts = self
            .paths
            .into_iter()
            .map(|piece| {
                paint::path(&model::Path { path: piece.path, scale: self.scale }, self.pen, model::Place::IDENTITY)
            })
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
        let boundaries = boundaries(curves, key, explicit)?;
        let old_spans = if path.circle().is_some() { 1 } else { path.curves().len() };
        let paths = match self {
            Self::Trim => trim_path(path, key.span, near, boundaries)?,
            Self::Extend => vec![Piece {
                path: extend_path(path, key.span, near, boundaries)?,
                sources: (0..old_spans).map(Some).collect(),
            }],
        };
        Ok(Change { id: key.item.clone(), pen: item.pen(), scale: body.scale, paths, old_spans })
    }
}

pub(crate) fn placed_path(item: &Item, path: &Path) -> Result<Path, &'static str> {
    let model::Place { a, b, t } = item.place;
    let motion = Motion::similar(a, b, t).map_err(|_| "path placement is invalid")?;
    motion.path(path, TOL).map_err(|r| refusal(r.why))
}

fn boundaries(curves: &Curves, key: &CurveRef, explicit: Option<&[CurveRef]>) -> Result<Vec<Curve>, &'static str> {
    match explicit {
        Some([]) => Err("choose at least one boundary"),
        Some(keys) => keys
            .iter()
            .map(|b| {
                if b == key {
                    Err("the picked span cannot be its own boundary")
                } else {
                    curves.curve(b).ok_or("boundary does not resolve")
                }
            })
            .collect(),
        None => Ok(curves.iter().filter(|(i, _)| curves.key(*i) != Some(key)).map(|(_, c)| *c).collect()),
    }
}

fn trim_path(path: &Path, span: usize, near: Point2, boundaries: Vec<Curve>) -> Result<Vec<Piece>, &'static str> {
    if let Some(circle) = path.circle() {
        if span != 0 {
            return Err("an authored circle has only span 0");
        }
        let result = cut::trim(&circle.into(), near, boundaries, TOL).map_err(reason)?;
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
        spans.push(refs::span(&curve));
        at = end;
    }
    Path::new(from, &spans, TOL).map(Some).map_err(|r| refusal(r.why))
}

fn refusal(r: Refusal) -> &'static str {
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
        Fault::NoEnd => "extension needs an open path",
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
