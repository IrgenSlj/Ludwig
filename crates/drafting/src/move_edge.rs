//! Move edge by pick and by call: straight edges of one path go along their normals and the edges beside them follow
//! (`docs/PLANE.md`, PLAN L3). The path keeps its spans and their names, so what is kept on them follows.

use crate::cut::{nearest, placed_path, refusal};
use crate::refs::{CurveRef, Curves, TOL};
use crate::tool::{APERTURE_PX, target};
use ludwig_book::edit::Edit;
use ludwig_book::json::{self, Fields, Value};
use ludwig_book::model::{self, Body, Item, Sheet, SheetId};
use ludwig_book::paint;
use ludwig_plane::curve::Curve;
use ludwig_plane::edge::{self, Fault};
use ludwig_plane::path::Path;
use ludwig_plane::snap::{On, Snap};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::{Act, Cx, Draft, Event, Outcome, Status, Tool};
use std::borrow::Cow;

const NO_OPPOSITE: &str = "this path has no single edge opposite; move one edge at a time";

/// The path whose edges move, where it lies on the sheet.
struct Source<'a> {
    item: &'a Item,
    body: &'a model::Path,
    path: Cow<'a, Path>,
}

impl<'a> Source<'a> {
    fn new(sheet: Option<&'a Sheet>, key: &CurveRef) -> Result<Self, &'static str> {
        let sheet = sheet.filter(|s| !s.head.locked && !s.head.hidden).ok_or("choose a visible, unlocked sheet")?;
        let item = sheet.item(&key.item).filter(|i| !i.meta.deleted).ok_or("picked item is missing")?;
        let Body::Path(body) = &item.body else { return Err("pick an exact path") };
        if body.path.circle().is_some() {
            return Err("pick a straight edge");
        }
        let path = if item.place.is_identity() {
            Cow::Borrowed(&body.path)
        } else {
            Cow::Owned(placed_path(item, &body.path)?)
        };
        Ok(Self { item, body, path })
    }

    fn index(&self, key: &CurveRef) -> Result<usize, &'static str> {
        self.body.index(key.span).ok_or("picked span is missing")
    }

    /// The path with these edges moved by one distance, to the left of the way it runs.
    fn moved(&self, edges: &[usize], left: f64) -> Result<Path, Fault> {
        let mut by = vec![0.0; self.body.count()];
        edges.iter().for_each(|&k| by[k] = left);
        edge::moved(&self.path, &by, TOL)
    }

    fn edit(&self, sheet: &SheetId, path: Path) -> Edit {
        Edit::Reshape { sheet: sheet.clone(), id: model::ItemId(self.item.meta.id.clone()), path }
    }
}

/// What is wrong, and the index of the span it is wrong with.
fn why(fault: Fault) -> (&'static str, usize) {
    match fault {
        Fault::Curved { span } => ("an arc cannot move so, nor follow an edge beside it", span),
        Fault::InLine { span } => ("runs on in line with the edge that moves; move both", span),
        Fault::Folds { span } => ("would fold over; move it less", span),
        Fault::Meets { span, .. } => ("would run into another edge of the path", span),
        Fault::Refused(r) => (refusal(r.why), r.span),
    }
}

/// `{"edges": [{"item": id, "span": n}, ...], "by": number}`: the edges, all of one path, moved `by` out of a closed
/// path, or to the left of an open one as it runs; below zero the other way.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let edges: Vec<CurveRef> = fields.req("edges").map_err(|e| e.to_string())?;
    let by: f64 = fields.req("by").map_err(|e| e.to_string())?;
    let first = edges.first().ok_or("name at least one edge")?;
    if edges.iter().any(|e| e.item != first.item) {
        return Err("the edges belong to one path".into());
    }
    if !by.is_finite() || by == 0.0 {
        return Err("`by` is a distance above or below zero".into());
    }
    let source = Source::new(cx.active(), first)?;
    let spans = edges.iter().map(|e| source.index(e)).collect::<Result<Vec<_>, _>>()?;
    let path = source.moved(&spans, by * edge::outside(&source.path)).map_err(|fault| {
        let (what, span) = why(fault);
        format!("edge {}: {what}", source.body.names.name(span))
    })?;
    Ok(vec![source.edit(cx.sheet, path)])
}

pub(crate) fn tool() -> Box<dyn Tool> {
    Box::new(MoveEdge { edge: None, hover: None, distance: None, both: false })
}

/// Pick an edge, then where it goes: it follows the pointer, or lies the typed distance to the pointer's side.
struct MoveEdge {
    edge: Option<(SheetId, CurveRef)>,
    hover: Option<Point2>,
    /// The number typed; `None` follows the pointer.
    distance: Option<f64>,
    /// The opposite edge goes as far the other way, so the middle stays.
    both: bool,
}

impl MoveEdge {
    fn choose(&mut self, at: Point2, place: bool, cx: &mut Cx) -> Outcome {
        if self.edge.as_ref().is_some_and(|(sheet, _)| sheet != cx.sheet) {
            self.edge = None;
        }
        let Some((_, key)) = &self.edge else { return self.pick(at, place, cx) };
        let (_, hit) = target(at, cx, None, &[]);
        let to = hit.as_ref().map_or(at, |s| s.at);
        let made = Source::new(cx.active(), key).and_then(|source| {
            let (edges, left) = self.going(&source, key, to)?;
            if left == 0.0 {
                return Ok(None);
            }
            let path = source.moved(&edges, left).map_err(|fault| why(fault).0)?;
            Ok(Some((source.edit(cx.sheet, path.clone()), path, source.item.pen(), source.body.scale)))
        });
        match made {
            Ok(None) if place => Outcome::refusal("pick to one side of the edge"),
            Ok(Some((edit, ..))) if place => {
                self.edge = None;
                self.hover = None;
                Outcome::commit(vec![edit])
            }
            Ok(made) => {
                let mut draft = Draft::default();
                if let Some((_, path, pen, scale)) = made {
                    draft.parts.push(paint::path(&model::Path::new(path, scale), pen, model::Place::IDENTITY));
                    draft.hidden.push(key.item.clone());
                }
                draft.parts.extend(hit.map(|s| crate::mark::mark(&s, cx.units_per_px)));
                Outcome::draft(draft)
            }
            Err(message) if place => Outcome::refusal(message),
            Err(_) => Outcome::clear(),
        }
    }

    /// The edges that move and how far, to the left of the way the path runs.
    fn going(&self, source: &Source, key: &CurveRef, to: Point2) -> Result<(Vec<usize>, f64), &'static str> {
        let span = source.index(key)?;
        let Curve::Seg(edge) = &source.path.curves()[span] else { return Err("pick a straight edge") };
        let mut edges = vec![span];
        if self.both {
            edges.push(edge::opposite(&source.path, span).ok_or(NO_OPPOSITE)?);
        }
        let off = (to - edge.a()).dot(edge.tangent(0.0).vec().perp());
        let left = match self.distance {
            _ if off.abs() <= TOL.mm() => 0.0,
            Some(typed) => typed.copysign(off),
            None => off,
        };
        Ok((edges, left))
    }

    /// The first pick: the edge nearest the pointer, marked while it is only pointed at.
    fn pick(&mut self, at: Point2, place: bool, cx: &mut Cx) -> Outcome {
        let curves: Curves = crate::call::curves(cx);
        let straight = |key: &CurveRef| match curves.curve(key) {
            Some(Curve::Seg(_)) => Source::new(cx.active(), key).map(drop),
            _ => Err("pick a straight edge"),
        };
        let key = match nearest(&curves, at, APERTURE_PX * cx.units_per_px).and_then(|k| straight(k).map(|()| k)) {
            Ok(key) => key,
            Err(message) if place => return Outcome::refusal(message),
            Err(_) => return Outcome::clear(),
        };
        if place {
            self.edge = Some((cx.sheet.clone(), key.clone()));
        }
        let mut draft = Draft::default();
        if let Some((t, at)) = curves.curve(key).and_then(|c| c.nearest(at)) {
            draft.parts.push(crate::mark::mark(&Snap { at, on: On::Nearest { curve: (), t } }, cx.units_per_px));
        }
        Outcome::draft(draft)
    }
}

impl Tool for MoveEdge {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::End { p, .. } => self.choose(p.at, true, cx),
            Event::Move { p } | Event::Hover { p } => {
                self.hover = Some(p.at);
                self.choose(p.at, false, cx)
            }
            Event::Cancel => {
                self.edge = None;
                self.hover = None;
                Outcome::clear()
            }
            _ => Outcome::default(),
        }
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        match act {
            Act::Text { text, .. } => {
                self.distance = json::from_str::<f64>(text).ok().filter(|n| n.is_finite() && *n > 0.0);
            }
            Act::Cycle => self.both = !self.both,
            _ => return Outcome::default(),
        }
        self.hover.map_or_else(Outcome::default, |at| self.choose(at, false, cx))
    }

    fn status(&self) -> Status {
        Status {
            selected: usize::from(self.edge.is_some()),
            choice: Some([usize::from(self.both), 2]),
            ..Status::default()
        }
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
