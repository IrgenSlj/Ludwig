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
    "Moves straight edges sideways; their neighbours follow.",
    Entry::tool(
        &ludwig::MOVE_EDGE,
        tool,
        Call::new(call, r#"{"edges":[{"item":"room","span":1},{"item":"room","span":3}],"by":10}"#),
    ),
    &[
        (
            "edges",
            r##"{"type":"array","items":{"$ref":"#/$defs/curve"},"minItems":1,"description":"Edges of one path, straight or arcs. They move together, an arc about its centre to another radius, and the edges beside them grow or shrink on their own lines."}"##,
        ),
        (
            "by",
            r#"{"type":"number","description":"How far, in the sheet's units: above zero out of a closed path, or to the left of an open one as it runs; below zero the other way. Both sides of an opening by 10 make it 20 wider about its centre."}"#,
        ),
        fields::VIEW,
    ],
);

const NO_OPPOSITE: &str = "this path has no single edge opposite; move one edge at a time";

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

    fn edit(&self, path: Path) -> Edit {
        Edit::Reshape { sheet: self.sheet.id(), id: ItemId(self.item.meta.id.clone()), path }
    }
}

/// `{"edges": [{"item": id, "span": n}, ...], "by": number}`: the edges, all of one path, moved `by` out of a closed
/// path, or to the left of an open one as it runs; below zero the other way. With `"view": id` the edges are the
/// figure's, seen through that view.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let edges: Vec<CurveRef> = fields.req("edges").map_err(|e| e.to_string())?;
    let by: f64 = fields.req("by").map_err(|e| e.to_string())?;
    let view = fields.opt::<String>("view").map_err(|e| e.to_string())?.map(ItemId);
    let first = edges.first().ok_or("name at least one edge")?;
    if edges.iter().any(|e| e.item != first.item) {
        return Err("the edges belong to one path".into());
    }
    if !by.is_finite() || by == 0.0 {
        return Err("`by` is a distance above or below zero".into());
    }
    let source = Source::new(&Look::at(cx, view.as_ref())?, cx, first)?;
    let spans = edges.iter().map(|e| source.index(e)).collect::<Result<Vec<_>, _>>()?;
    let path = source.moved(&spans, by * edge::outside(&source.path)).map_err(|fault| {
        let (what, span) = why(fault);
        format!("edge {}: {what}", source.body.names.name(span))
    })?;
    let notes = other_width(cx, &source, &path);
    cx.notes.extend(notes);
    Ok(vec![source.edit(path)])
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
    hand(MoveEdge { edge: None, distance: None, both: false })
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
    /// The opposite edge goes as far the other way, so the middle stays.
    both: bool,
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
                return Ok(None);
            }
            let path = self.moved(&source, key, left)?;
            Ok(Some((source, path)))
        });
        match made {
            Ok(None) if place => Outcome::refusal("pick to one side of the edge"),
            Ok(Some((source, path))) if place => {
                let edit = source.edit(path);
                self.edge = None;
                Outcome::commit(vec![edit])
            }
            Ok(made) => {
                let mut draft = Draft::default();
                if let Some((source, path)) = made {
                    let path = model::Path::new(path, source.body.scale);
                    match view.as_ref().and_then(|id| Some((id, cx.active()?.item(id)?))) {
                        Some((id, item)) => {
                            if let Body::View(shown) = &item.body {
                                let swap = Some((&key.item, &path));
                                let pen = cx.book.pen(item);
                                draft.parts = placed::parts(cx.book, cx.print(), shown, item.place, pen, swap);
                            }
                            draft.hidden.push(id.clone());
                        }
                        None => {
                            draft.parts.push(paint::path(&path, cx.book.pen(source.item), model::Place::IDENTITY));
                            draft.hidden.push(key.item.clone());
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
            Ok(source.edit(self.moved(&source, key, by * edge::outside(&source.path))?))
        });
        match edit {
            Ok(edit) => {
                self.edge = None;
                Outcome::commit(vec![edit])
            }
            Err(message) => Outcome::refusal(message),
        }
    }

    /// The path with the edge moved to the left of the way it runs, and the one opposite too where that is asked for.
    fn moved(&self, source: &Source, key: &CurveRef, left: f64) -> Result<Path, &'static str> {
        let span = source.index(key)?;
        let mut edges = vec![span];
        if self.both {
            edges.push(edge::opposite(&source.path, span).ok_or(NO_OPPOSITE)?);
        }
        source.moved(&edges, left).map_err(|fault| why(fault).0)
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
            Act::Cycle => self.both = !self.both,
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
            choice: Some([usize::from(self.both), 2]),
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
        Talk::new(wants).step(step).is(&["edges"], "Opposite edge too", self.both).number(&["by"], "Distance", by)
    }
}
