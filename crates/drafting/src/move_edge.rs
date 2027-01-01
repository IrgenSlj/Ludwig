//! Move edge by pick and by call: edges of one path go along their normals, arcs about their centres, and the edges beside
//! them follow. The path keeps its spans and their names, so what is kept on them follows. An edge
//! seen through a placed view is the figure's: it moves there, in model mm, and every view of it follows.

use crate::Command;
use crate::cut::placed_path;
use crate::fields;
use crate::look::{Look, find_edge};
use crate::refs::{CurveRef, TOL};
use crate::steps::{Found, Heard, Steps, Takes, hand, unused};
use ludwig_book::edit::Edit;
use ludwig_book::family::{mm, why};
use ludwig_book::json::{self, Fields, Value};
use ludwig_book::model::{self, Body, Item, ItemId, Sheet, SheetId};
use ludwig_book::types::Size;
use ludwig_book::{paint, placed};
use ludwig_ops::table::ludwig;
use ludwig_plane::curve::Curve;
use ludwig_plane::edge::{self, Fault};
use ludwig_plane::path::Path;
use ludwig_plane::snap::{On, Snap};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Number, Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Outcome, Status, Tool};
use std::borrow::Cow;

pub(crate) const COMMAND: Command = Command::new(
    "Moves edges sideways; their neighbours follow.",
    Entry::tool(
        &ludwig::MOVE_EDGE,
        tool,
        Call::new(call, r#"{"edges":[{"item":"room","span":1},{"item":"room","span":3}],"by":10}"#),
    ),
    &[
        (
            "edges",
            r##"{"type":"array","items":{"$ref":"#/$defs/curve"},"minItems":1,"description":"Straight edges or arcs. They move together, an arc about its centre to another radius, and the edges beside them grow or shrink on their own lines. One side of an outline and of its hole, moved together, keep the ring as wide."}"##,
        ),
        (
            "by",
            r#"{"type":"number","description":"How far, in the sheet's units: above zero out of a closed path, or to the left of an open one as it runs; below zero the other way. Both sides of an opening by 10 make it 20 wider about its centre."}"#,
        ),
        fields::VIEW,
    ],
);

const NO_OPPOSITE: &str = "this path has no single edge opposite; move one edge at a time";

/// What goes along with the edge that is picked.
const WAYS: [&str; 3] = ["Nothing", "Opposite edge", "Ring's other edge"];
const OPPOSITE: usize = 1;
const RING: usize = 2;

const NO_RING: &str = "this edge bounds no solid with a hole along it; let nothing go along";

const FITTED: &str =
    "this copy has other values than its block is drawn at; change them, or move the edge in the block";

/// The path whose edges move, where it lies on its sheet.
struct Source<'a> {
    sheet: &'a Sheet,
    item: &'a Item,
    body: &'a model::Path,
    path: Cow<'a, Path>,
}

impl<'a> Source<'a> {
    fn new(look: &Look, cx: &Cx<'a>, key: &CurveRef) -> Result<Self, &'static str> {
        let sheet = look.sheet(cx).ok_or("choose a visible, unlocked sheet")?;
        // A figure hidden on screen still shows in its views.
        if sheet.head.locked || (sheet.head.hidden && look.seen.is_none()) {
            return Err(if look.seen.is_some() {
                "the figure's sheet is locked"
            } else {
                "choose a visible, unlocked sheet"
            });
        }
        if look.seen.as_ref().is_some_and(|s| s.fitted) {
            return Err(FITTED);
        }
        let item = sheet.item(&key.item).filter(|i| !i.meta.deleted).ok_or("picked item is missing")?;
        let Body::Path(body) = &item.body else { return Err("pick an exact line") };
        let path = if item.place.is_identity() {
            Cow::Borrowed(&body.path)
        } else {
            Cow::Owned(placed_path(item, &body.path)?)
        };
        Ok(Self { sheet, item, body, path })
    }

    fn index(&self, key: &CurveRef) -> Result<usize, &'static str> {
        self.body.index(key.span).ok_or("picked span is missing")
    }

    /// The path with these edges moved by one distance, to the left of the way it runs.
    fn moved(&self, edges: &[usize], left: f64) -> Result<Path, Fault> {
        let mut by = vec![0.0; self.path.curves().len()];
        edges.iter().for_each(|&k| by[k] = left);
        if self.path.circle().is_some() {
            by.fill(left); // its two halves are one edge
        }
        edge::moved(&self.path, &by, TOL)
    }

    /// The edges that lie along this one in the solids it bounds: of a hole beside the outline, or of the outline beside a hole.
    fn along(&self, look: &Look, cx: &Cx<'a>, span: usize) -> Vec<(Self, usize)> {
        let (id, sheet) = (ItemId(self.item.meta.id.clone()), self.sheet.id());
        let mut others: Vec<&ItemId> = Vec::new();
        for def in cx.book.parts.iter().filter(|p| !p.meta.deleted && p.def.of == sheet).map(|p| &p.def) {
            let beside = match def.outline == id {
                true => &def.holes[..],
                false if def.holes.contains(&id) => std::slice::from_ref(&def.outline),
                false => &[],
            };
            for other in beside {
                if !others.contains(&other) {
                    others.push(other);
                }
            }
        }
        let nearest = |other: &ItemId| {
            let source = Self::new(look, cx, &CurveRef { item: other.clone(), span: 0 }).ok()?;
            let spans = 0..source.path.curves().len();
            let far = spans.filter_map(|k| Some((apart((&self.path, span), (&source.path, k))?, k)));
            let (far, k) = far.min_by(|a, b| a.0.total_cmp(&b.0))?;
            Some((far, source, k))
        };
        let found: Vec<_> = others.into_iter().filter_map(nearest).collect();
        let least = found.iter().map(|f| f.0).fold(f64::INFINITY, f64::min);
        found.into_iter().filter(|f| f.0 <= least + TOL.mm()).map(|(_, source, k)| (source, k)).collect()
    }

    fn edit(&self, path: Path) -> Edit {
        Edit::Reshape { sheet: self.sheet.id(), id: ItemId(self.item.meta.id.clone()), path }
    }
}

/// How far apart these edges of two paths lie, where both look out the same way: two lines, or two arcs about one centre.
fn apart(a: (&Path, usize), b: (&Path, usize)) -> Option<f64> {
    let about = |x: Point2, y: Point2| x.distance(y) <= TOL.mm();
    if let (Some(a), Some(b)) = (a.0.circle(), b.0.circle()) {
        return about(a.center(), b.center()).then(|| (a.radius() - b.radius()).abs());
    }
    let [(one, out), (other, beside)] = [a, b].map(|(path, span)| {
        let edge = &path.curves()[span];
        (edge, edge.tangent(0.5).vec().perp() * edge::outside(path))
    });
    let alike = match (one, other) {
        (Curve::Seg(_), Curve::Seg(_)) => true,
        (Curve::Arc(a), Curve::Arc(b)) => about(a.center(), b.center()),
        _ => false,
    };
    (alike && out.dot(beside) > 1.0 - 1e-9).then(|| (other.at(0.5) - one.at(0.5)).dot(out).abs())
}

/// `{"edges": [{"item": id, "span": n}, ...], "by": number}`: the edges moved `by` out of a closed path, or to the left
/// of an open one as it runs; below zero the other way. With `"view": id` the edges are the figure's, seen through that
/// view. Of several paths each is changed once, and all of them in one step.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let edges: Vec<CurveRef> = fields.req("edges").map_err(|e| e.to_string())?;
    let by: f64 = fields.req("by").map_err(|e| e.to_string())?;
    let view = fields.opt::<String>("view").map_err(|e| e.to_string())?.map(ItemId);
    if edges.is_empty() {
        return Err("name at least one edge".into());
    }
    if !by.is_finite() || by == 0.0 {
        return Err("`by` is a distance above or below zero".into());
    }
    let mut paths: Vec<Vec<&CurveRef>> = Vec::new();
    for edge in &edges {
        match paths.iter_mut().find(|path| path[0].item == edge.item) {
            Some(path) => path.push(edge),
            None => paths.push(vec![edge]),
        }
    }
    let look = Look::at(cx, view.as_ref())?;
    let (mut edits, mut notes) = (Vec::new(), Vec::new());
    for edges in &paths {
        let source = Source::new(&look, cx, edges[0])?;
        let spans = edges.iter().map(|e| source.index(e)).collect::<Result<Vec<_>, _>>()?;
        let path = source.moved(&spans, by * edge::outside(&source.path)).map_err(|fault| {
            let (what, span) = why(fault);
            let of = if paths.len() > 1 { format!(" of {}", edges[0].item.0) } else { String::new() };
            format!("edge {}{of}: {what}", source.body.names.name(span))
        })?;
        notes.extend(other_width(cx, &source, &path));
        edits.push(source.edit(path));
    }
    cx.notes.extend(notes);
    Ok(edits)
}

/// The solids whose type gives them a width that this outline had and no longer has. A type's size is for the next one
/// drawn, so the solid stays of its type and the answer says that it differs.
fn other_width(cx: &Cx, source: &Source, now: &Path) -> Vec<String> {
    let id = &source.item.meta.id;
    let made = cx.book.parts.iter().filter(|p| !p.meta.deleted && p.def.outline.0 == *id);
    let typed = made.filter_map(|p| Some((p, &cx.book.part_type(p.def.about.part_type.as_ref()?)?.def)));
    let differs = typed.filter_map(|(p, of)| {
        let wide = match of.size {
            Size::Wall { thickness, .. } => thickness,
            Size::Beam { width, .. } => width,
            _ => return None,
        };
        let had = |path: &Path| {
            (0..path.curves().len()).any(|k| across(path, k).is_some_and(|w| (w - wide).abs() <= TOL.mm()))
        };
        (had(&source.path) && !had(now))
            .then(|| format!("{} is no longer {} mm wide, as its type {} is", p.def.name, mm(wide), of.name))
    });
    differs.collect()
}

/// How far the edge opposite this one lies from it.
fn across(path: &Path, span: usize) -> Option<f64> {
    let (a, b) = (&path.curves()[span], &path.curves()[edge::opposite(path, span)?]);
    Some((b.at(0.0) - a.at(0.0)).cross(a.tangent(0.0).vec()).abs())
}

pub(crate) fn tool() -> Box<dyn Tool> {
    hand(MoveEdge { edge: None, distance: None, with: 0 })
}

/// The edge picked: the sheet it was picked on, the view it was seen through, and its name.
struct Picked {
    sheet: SheetId,
    view: Option<ItemId>,
    key: CurveRef,
}

/// Pick an edge, then where it goes: it follows the pointer. A distance typed for it goes outward, or inward below zero; one
/// set before waits for Enter, or for a pick that says the side.
struct MoveEdge {
    edge: Option<Picked>,
    /// The number typed; `None` follows the pointer.
    distance: Option<f64>,
    /// Which of [`WAYS`]: the opposite edge goes as far the other way, so the middle stays; the ring's goes the same way, so the
    /// ring stays as wide.
    with: usize,
}

impl MoveEdge {
    fn choose(&mut self, at: Point2, place: bool, cx: &mut Cx) -> Outcome {
        if self.edge.as_ref().is_some_and(|e| e.sheet != *cx.sheet) {
            self.edge = None;
        }
        let Some(Picked { view, key, .. }) = &self.edge else { return self.pick(at, place, cx) };
        let look = match Look::at(cx, view.as_ref()) {
            Ok(look) => look,
            Err(message) if place => return Outcome::refusal(message),
            Err(_) => return Outcome::clear(),
        };
        let hit = look.target(at, cx, None);
        let to = hit.as_ref().map_or_else(|| look.there(at), |s| s.at);
        let made = Source::new(&look, cx, key).and_then(|source| {
            let left = self.beside(&source, key, to)?;
            if left == 0.0 {
                return Ok(Vec::new());
            }
            self.moved(&look, cx, source, key, left)
        });
        match made {
            Ok(made) if place && made.is_empty() => Outcome::refusal("pick to one side of the edge"),
            Ok(made) if place => {
                let edits = made.into_iter().map(|(source, path)| source.edit(path)).collect();
                self.edge = None;
                Outcome::commit(edits)
            }
            Ok(made) => {
                let mut draft = Draft::default();
                let paths =
                    made.iter().map(|(source, path)| (source, model::Path::new(path.clone(), source.body.scale)));
                let paths: Vec<_> =
                    paths.map(|(source, path)| (source.item, ItemId(source.item.meta.id.clone()), path)).collect();
                match view.as_ref().and_then(|id| Some((id, cx.active()?.item(id)?))) {
                    _ if paths.is_empty() => {}
                    Some((id, item)) => {
                        if let Body::View(shown) = &item.body {
                            let swap: Vec<_> = paths.iter().map(|(_, id, path)| (id, path)).collect();
                            let pen = cx.book.pen(item);
                            draft.parts = placed::parts(cx.book, cx.print(), shown, item.place, pen, &swap);
                        }
                        draft.hidden.push(id.clone());
                    }
                    None => {
                        for (item, id, path) in paths {
                            draft.parts.push(paint::path(&path, cx.book.pen(item), model::Place::IDENTITY));
                            draft.hidden.push(id);
                        }
                    }
                }
                draft.parts.extend(hit.map(|s| look.mark(&s, cx)));
                Outcome::draft(draft)
            }
            Err(message) if place => Outcome::refusal(message),
            Err(_) => Outcome::clear(),
        }
    }

    /// The edge in hand goes this far outward at once, or inward below zero, wherever the pointer is.
    fn outward(&mut self, by: f64, cx: &mut Cx) -> Outcome {
        let Some(Picked { view, key, .. }) = self.edge.as_ref().filter(|e| e.sheet == *cx.sheet) else {
            return Outcome::refusal("pick an edge");
        };
        if !by.is_finite() || by == 0.0 {
            return Outcome::refusal("type how far: above zero outward, below zero inward");
        }
        let edit = Look::at(cx, view.as_ref()).and_then(|look| {
            let source = Source::new(&look, cx, key)?;
            let left = by * edge::outside(&source.path);
            self.moved(&look, cx, source, key, left)
        });
        match edit {
            Ok(made) => {
                let edits = made.into_iter().map(|(source, path)| source.edit(path)).collect();
                self.edge = None;
                Outcome::commit(edits)
            }
            Err(message) => Outcome::refusal(message),
        }
    }

    /// The paths with the edge moved to the left of the way it runs, and with what goes along.
    fn moved<'a>(
        &self,
        look: &Look,
        cx: &Cx<'a>,
        source: Source<'a>,
        key: &CurveRef,
        left: f64,
    ) -> Result<Vec<(Source<'a>, Path)>, &'static str> {
        let span = source.index(key)?;
        let mut edges = vec![span];
        if self.with == OPPOSITE {
            edges.push(edge::opposite(&source.path, span).ok_or(NO_OPPOSITE)?);
        }
        let along = if self.with == RING { source.along(look, cx, span) } else { Vec::new() };
        if self.with == RING && along.is_empty() {
            return Err(NO_RING);
        }
        let out = left * edge::outside(&source.path);
        let all = std::iter::once((source, edges)).chain(along.into_iter().map(|(source, k)| (source, vec![k])));
        let moved = all.map(|(source, edges)| {
            let path = source.moved(&edges, out * edge::outside(&source.path)).map_err(|fault| why(fault).0)?;
            Ok((source, path))
        });
        moved.collect()
    }

    /// How far the pointer has the edge go, to the left of the way the path runs: to itself, or as far as was typed.
    fn beside(&self, source: &Source, key: &CurveRef, to: Point2) -> Result<f64, &'static str> {
        let off = match &source.path.curves()[source.index(key)?] {
            Curve::Seg(edge) => (to - edge.a()).dot(edge.tangent(0.0).vec().perp()),
            // Towards the centre is to the left of an arc that runs counter-clockwise.
            Curve::Arc(arc) => (arc.radius() - to.distance(arc.center())) * if arc.ccw() { 1.0 } else { -1.0 },
            Curve::Circle(circle) => circle.radius() - to.distance(circle.center()),
            Curve::Free(_) => return Err("an ellipse or a smooth curve has no edge to move beside itself"),
        };
        Ok(match self.distance {
            _ if off.abs() <= TOL.mm() => 0.0,
            Some(typed) => typed.copysign(off),
            None => off,
        })
    }

    /// The first pick: the edge nearest the pointer, marked while it is only pointed at.
    fn pick(&mut self, at: Point2, place: bool, cx: &mut Cx) -> Outcome {
        let found = find_edge(at, cx).and_then(|(look, key)| match look.curves.curve(&key) {
            Some(edge) => Source::new(&look, cx, &key).map(|_| (look, key, edge)),
            None => Err("pick an edge"),
        });
        let (look, key, edge) = match found {
            Ok(found) => found,
            Err(message) if place => return Outcome::refusal(message),
            Err(_) => return Outcome::clear(),
        };
        let (t, foot) = edge.nearest(look.there(at)).unwrap_or((0.0, edge.at(0.0)));
        let mark = look.mark(&Snap { at: foot, on: On::Nearest { curve: 0, t } }, cx);
        if place {
            self.edge = Some(Picked { sheet: cx.sheet.clone(), view: look.seen.map(|s| s.id), key });
        }
        Outcome::draft(Draft { parts: vec![mark], hidden: Vec::new() })
    }
}

impl Steps for MoveEdge {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Side
    }

    fn step(&mut self, Found { at, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        self.choose(at, take, cx)
    }

    fn given(&mut self, items: Vec<ItemId>, _cx: &mut Cx) -> Outcome {
        unused(&items, "pick the edge itself: what was selected does not count here")
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        match act {
            Act::Text { text, .. } => {
                self.distance = json::from_str::<f64>(text).ok().filter(|n| n.is_finite() && *n != 0.0);
            }
            Act::Measure(by) if self.edge.is_some() => return Heard::Done(self.outward(*by, cx)),
            Act::Cycle => self.with = (self.with + 1) % WAYS.len(),
            _ => return Heard::Not,
        }
        Heard::Again
    }

    fn enter(&mut self, cx: &mut Cx) -> Option<Outcome> {
        self.edge.as_ref()?;
        Some(self.outward(self.distance?, cx))
    }

    fn forget(&mut self) {
        self.edge = None;
    }

    fn begun(&self) -> bool {
        self.edge.is_some()
    }

    fn status(&self) -> Status {
        Status {
            selected: usize::from(self.edge.is_some()),
            choice: Some([self.with, WAYS.len()]),
            ..Status::default()
        }
    }

    fn talk(&self, _at: &Where) -> Talk {
        let (wants, step) = match (&self.edge, self.distance) {
            (Some(_), Some(_)) => ("Enter moves it outward, or pick the side", Step::Own("Distance")),
            (Some(_), None) => ("Pick where it goes to, or type how far out", Step::Own("Distance")),
            (None, _) => ("Pick the edge to move", Step::default()),
        };
        let by = Number::offset(self.distance).or_pointer();
        Talk::new(wants).step(step).way(&["edges"], "Goes along", self.with, &WAYS).number(&["by"], "Distance", by)
    }
}
