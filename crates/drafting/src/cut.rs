//! Drafting picks and atomic path edits for the kernel's finite trim and extend operations.

use crate::Command;
use crate::refs::{CurveRef, Curves, Reach, TOL};
use crate::steps::{Found, Heard, Steps, Takes, drawn, hand, unused};
use ludwig_book::edit::{Edit, Went};
use ludwig_book::json::{self, Fields, Value};
use ludwig_book::layer::Ink;
use ludwig_book::made;
use ludwig_book::model::{self, Body, Item, ItemId};
use ludwig_book::paint;
use ludwig_math::sorted;
use ludwig_ops::table::ludwig;
use ludwig_plane::curve::{Curve, Refusal, Seg};
use ludwig_plane::cut::{self, End, Fault};
use ludwig_plane::hit::{Hit, hits};
use ludwig_plane::parts;
use ludwig_plane::path::{Path, Span};
use ludwig_plane::place::Motion;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Field};
use ludwig_sketchbook::tool::talk::{Number, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Outcome, Status, Tool};

const PICK: Field = ("pick", r##"{"$ref":"#/$defs/pick"}"##);
const BOUNDARIES: Field = (
    "boundaries",
    r##"{"type":"array","items":{"$ref":"#/$defs/curve"},"description":"The curves to cut at; every other curve when left out."}"##,
);

pub(crate) const TRIM_COMMAND: Command = Command::new(
    "Takes off part of a line, up to what crosses it.",
    Entry::tool(&ludwig::TRIM, trim_tool, Call::new(trim_call, r#"{"pick":{"curve":{"item":"wall"},"near":[250,0]}}"#)),
    &[PICK, BOUNDARIES, DRAWN_ON],
);

pub(crate) const EXTEND_COMMAND: Command = Command::new(
    "Runs an end of a line on to what it meets.",
    Entry::tool(
        &ludwig::EXTEND,
        extend_tool,
        Call::new(extend_call, r#"{"pick":{"curve":{"item":"wall"},"near":[250,0]},"boundaries":[{"item":"stop"}]}"#),
    ),
    &[PICK, BOUNDARIES, DRAWN_ON, BY],
);

const BY: Field = (
    "longer_by",
    r#"{"type":"number","exclusiveMinimum":0,"description":"So much longer, whatever is there; in place of boundaries and drawn_on."}"#,
);

const DRAWN_ON: Field = (
    "drawn_on",
    r##"{"type":"boolean","description":"True to reckon with the curves as if they were drawn on past their ends."}"##,
);

#[derive(Clone, Copy)]
enum Operation {
    Trim,
    Extend,
    /// Runs on by so much, whatever is there.
    Longer(f64),
}

pub(crate) fn trim_tool() -> Box<dyn Tool> {
    hand(Hands::of(Operation::Trim))
}

pub(crate) fn extend_tool() -> Box<dyn Tool> {
    hand(Hands::of(Operation::Extend))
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
            if let Some((sheet, item)) = cx.active().and_then(|s| Some((s, s.item(&self.id)?))) {
                edits.extend(made::piece(sheet, item, &id));
            }
        }
        let (sheet, id) = (cx.sheet.clone(), self.id);
        edits.insert(0, Edit::RebuildPath { sheet, id, path: first.path, kept, moved });
        edits
    }

    pub(crate) fn preview(self) -> Outcome {
        let hidden = vec![self.id.clone()];
        Outcome::draft(Draft { parts: self.parts().collect(), hidden })
    }

    /// What is left, as it is drawn.
    fn parts(self) -> impl Iterator<Item = paint::Part> {
        let (scale, pen) = (self.scale, self.ink.pen);
        let drawn = move |piece: Piece| paint::path(&model::Path::new(piece.path, scale), pen, model::Place::IDENTITY);
        self.paths.into_iter().map(drawn)
    }
}

impl Operation {
    fn call(self, args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
        if let Value::Obj(keys) = args
            && keys.iter().any(|(key, _)| !matches!(&**key, "pick" | "boundaries" | "drawn_on" | "longer_by"))
        {
            return Err("expected pick, and optional boundaries and drawn_on; for extend also longer_by".into());
        }
        let fields = Fields::of(args).map_err(|e| e.to_string())?;
        let has = |key| fields.opt::<Value>(key).is_ok_and(|v| v.is_some());
        let op = match (self, fields.opt::<f64>("longer_by").map_err(|e| e.to_string())?) {
            (Self::Extend, Some(by)) if by > 0.0 && !has("boundaries") && !has("drawn_on") => Self::Longer(by),
            (_, Some(_)) => {
                return Err("longer_by is for extend alone: above zero, without boundaries and drawn_on".into());
            }
            (op, None) => op,
        };
        let pick = fields.need("pick").and_then(Fields::of).map_err(|e| e.to_string())?;
        let key = pick.req("curve").map_err(|e| e.to_string())?;
        let near = pick.req("near").map_err(|e| e.to_string())?;
        let explicit: Option<Vec<CurveRef>> = fields.opt("boundaries").map_err(|e| e.to_string())?;
        let curves = crate::refs::curves(cx);
        let on = fields.opt("drawn_on").map_err(|e| e.to_string())?.unwrap_or(false);
        let change = op.change(cx, &curves, &[(key, near)], explicit.as_deref(), on)?;
        Ok(change.edits(cx))
    }

    /// The path that all these picks are on, cut at each: every one against the curves as they are before the first. A pick
    /// that can cut nothing is passed over as long as another does.
    fn change(
        self,
        cx: &Cx,
        curves: &Curves,
        picks: &[(CurveRef, Point2)],
        explicit: Option<&[CurveRef]>,
        drawn_on: bool,
    ) -> Result<Change, &'static str> {
        let sheet =
            cx.active().filter(|s| !s.head.locked && !s.head.hidden).ok_or("choose a visible, unlocked sheet")?;
        let id = &picks.first().ok_or("pick a line")?.0.item;
        let item = sheet.item(id).filter(|i| !i.meta.deleted).ok_or("picked item is missing")?;
        let Body::Path(body) = &item.body else { return Err("pick an exact line") };
        let path = if item.place.is_identity() { body.path.clone() } else { placed_path(item, &body.path)? };
        let round = path.ellipse().is_some();
        let mut paths = vec![Piece { path, sources: (0..body.count()).map(Source::Span).collect() }];
        let mut cut = Err("pick a line");
        for (n, (key, near)) in picks.iter().enumerate() {
            // A whole ellipse is two spans, and neither bounds the other.
            let own = |k: &CurveRef| if round { k.item == key.item } else { k == key };
            let mut edges = boundaries(curves, &own, explicit)?;
            let named = body.index(key.span).ok_or("picked span is missing")?;
            // After a cut the picked place is on one of the pieces, or gone with what was cut off.
            let Some((at, span)) = (if n == 0 { Some((0, named)) } else { on_piece(&paths, *near) }) else { continue };
            if drawn_on && let Some(picked) = curves.curve(key) {
                edges = edges.iter().map(|c| cut::drawn_on(c, &picked, TOL)).collect();
            }
            match self.cut(&paths[at], span, *near, edges) {
                Ok(pieces) => {
                    paths.splice(at..=at, pieces);
                    cut = Ok(());
                }
                Err(why) => cut = cut.or(Err(why)),
            }
        }
        cut.map(|()| Change { id: id.clone(), ink: cx.book.ink(item), scale: body.scale, paths })
    }

    /// What is left of a piece, each span by what it was of the path that was there first.
    fn cut(self, of: &Piece, span: usize, near: Point2, edges: Vec<Curve>) -> Result<Vec<Piece>, &'static str> {
        let mut pieces = match self {
            Self::Trim => trim_path(&of.path, span, near, edges)?,
            Self::Extend | Self::Longer(_) => {
                let path = extend_path(&of.path, span, near, |curve, end| match self {
                    Self::Longer(by) => cut::lengthen(curve, end, by, TOL),
                    _ => cut::extend(curve, end, edges, TOL),
                })?;
                vec![Piece { path, sources: (0..of.sources.len()).map(Source::Span).collect() }]
            }
        };
        for source in pieces.iter_mut().flat_map(|p| &mut p.sources) {
            *source = source.kept().map_or(Source::New, |i| of.sources[i]);
        }
        Ok(pieces)
    }
}

/// The piece and its span that a point lies on.
fn on_piece(pieces: &[Piece], at: Point2) -> Option<(usize, usize)> {
    let spans =
        pieces.iter().enumerate().flat_map(|(n, p)| p.path.curves().iter().enumerate().map(move |(i, c)| (n, i, c)));
    let near = |c: &Curve| c.nearest(at).is_some_and(|(_, p)| p.distance(at) <= TOL.mm());
    spans.filter(|(.., c)| near(c)).map(|(n, i, _)| (n, i)).next()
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

/// The path with the span at a free end of it run on.
fn extend_path(
    path: &Path,
    span: usize,
    near: Point2,
    on: impl FnOnce(&Curve, End) -> Result<Curve, Fault>,
) -> Result<Path, &'static str> {
    if path.closed() {
        return Err("extension needs an open path");
    }
    let mut curves = path.curves().to_vec();
    let picked = curves.get_mut(span).ok_or("picked span is missing")?;
    let end = cut::picked_end(picked, near, TOL).map_err(reason)?;
    if (end == End::Start && span != 0) || (end == End::Finish && span + 1 != path.curves().len()) {
        return Err("pick near a free end of the path");
    }
    *picked = on(picked, end).map_err(reason)?;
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
        Fault::NoBoundary => "no usable boundary in the picked direction or interval: Tab takes lines as if drawn on",
        Fault::Overlap => "the picked span and a boundary overlap",
        Fault::NoEnd => "a smooth curve ends where it ends; only a line, an arc or an ellipse goes on",
        Fault::Refused(r) => refusal(r),
    }
}

/// The curve that a pick there means, no farther from it than `aperture`.
pub(crate) fn nearest<'a>(curves: &Reach<'a>, near: Point2, aperture: f64) -> Result<&'a CurveRef, &'static str> {
    let mut best = None;
    let mut closest = f64::INFINITY;
    let mut next = f64::INFINITY;
    for (i, curve) in curves.iter() {
        let Some((_, at)) = curve.nearest(near) else { continue };
        let distance = at.distance(near);
        if distance < closest {
            best = curves.all.key(i);
            next = closest;
            closest = distance;
        } else {
            next = next.min(distance);
        }
    }
    let key = best.filter(|_| closest <= aperture).ok_or("no exact line is near enough: point closer to one")?;
    if next - closest <= TOL.mm() {
        return Err("pick where one span is clearly nearer");
    }
    Ok(key)
}

/// Trim or Extend in hand; Shift is the other one for as long as it is down.
struct Hands {
    of: Operation,
    shift: bool,
    drawn_on: bool,
    /// Extend: by so much, where that was typed.
    by: Option<f64>,
}

impl Hands {
    fn of(of: Operation) -> Self {
        Self { of, shift: false, drawn_on: false, by: None }
    }

    fn now(&self) -> Operation {
        match (self.of, self.shift) {
            (Operation::Trim, false) | (Operation::Extend, true) => Operation::Trim,
            _ => self.by.filter(|by| *by > 0.0).map_or(Operation::Extend, Operation::Longer),
        }
    }
}

/// What a line from one place to another crosses, in that order.
fn crossed(from: Point2, to: Point2, curves: &Curves) -> Vec<(CurveRef, Point2)> {
    let Ok(line) = Seg::new(from, to, TOL).map(Curve::from) else { return Vec::new() };
    let mut all: Vec<(f64, usize, Point2)> = Vec::new();
    for (i, c) in curves.iter() {
        all.extend(hits(&line, c, TOL).into_iter().filter_map(|h| match h {
            Hit::Cross { at, t1, .. } => Some((t1, i, at)),
            _ => None,
        }));
    }
    sorted::sort_by(&mut all, |a, b| a.0.total_cmp(&b.0));
    all.into_iter().filter_map(|(_, i, at)| Some((curves.key(i)?.clone(), at))).collect()
}

impl Steps for Hands {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Curve
    }

    fn shifted(&mut self, down: bool) {
        self.shift = down;
    }

    fn step(&mut self, Found { at, curve, curves, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        match curve.and_then(|key| self.now().change(cx, &curves, &[(key, at)], None, self.drawn_on)) {
            Ok(change) if take => Outcome::commit(change.edits(cx)),
            Ok(change) => change.preview(),
            Err(message) if take => Outcome::refusal(message),
            Err(_) => Outcome::clear(),
        }
    }

    /// A drag cuts all that it crosses, each where it is crossed. One that crosses nothing picks at its end.
    fn drag(&mut self, from: Point2, to: Point2, take: bool, cx: &mut Cx) -> Option<Outcome> {
        let curves = crate::refs::curves(cx);
        let crossed = crossed(from, to, &curves);
        let mut ids: Vec<ItemId> = Vec::new();
        for (key, _) in &crossed {
            if !ids.contains(&key.item) {
                ids.push(key.item.clone());
            }
        }
        if ids.is_empty() {
            return None;
        }
        let said = cx.free(&mut ids);
        let (mut changes, mut why) = (Vec::new(), None);
        for id in ids {
            let picks: Vec<_> = crossed.iter().filter(|(key, _)| key.item == id).cloned().collect();
            match self.now().change(cx, &curves, &picks, None, self.drawn_on) {
                Ok(change) => changes.push(change),
                Err(fault) => why = why.or(Some(fault)),
            }
        }
        if take {
            return Some(match why.filter(|_| changes.is_empty()) {
                Some(why) => Outcome::refusal(why),
                None => Outcome { said, ..Outcome::commit(changes.into_iter().flat_map(|c| c.edits(cx)).collect()) },
            });
        }
        let mut shown = Draft { parts: Vec::new(), hidden: Vec::new() };
        for change in changes {
            shown.hidden.push(change.id.clone());
            shown.parts.extend(change.parts());
        }
        shown.parts.extend(Path::new(from, &[Span::Line { to }], TOL).ok().map(|line| drawn(cx, line)));
        Some(Outcome::draft(shown))
    }

    fn heard(&mut self, act: &Act, _cx: &mut Cx) -> Heard {
        match act {
            Act::Cycle => self.drawn_on = !self.drawn_on,
            Act::Text { text, .. } if matches!(self.of, Operation::Extend) => {
                self.by = json::from_str::<f64>(text).ok().filter(|by| by.is_finite() && *by >= 0.0);
            }
            _ => return Heard::Not,
        }
        Heard::Again
    }

    fn status(&self) -> Status {
        Status { choice: Some([usize::from(self.drawn_on), 2]), ..Status::default() }
    }

    fn given(&mut self, items: Vec<ItemId>, _cx: &mut Cx) -> Outcome {
        unused(&items, "every line here is an edge to cut at or to reach, selected or not")
    }

    fn talk(&self, _at: &Where) -> Talk {
        let talk = Talk::new(match self.of {
            Operation::Trim => "Pick the part to remove, or drag across several · Shift extends",
            _ => "Pick near the end to extend, or drag across several · Shift trims",
        });
        let talk = talk.is(&["drawn_on"], "To lines drawn on", self.drawn_on);
        match self.of {
            Operation::Trim => talk,
            _ => talk.number(&["longer_by"], "Longer by", Number::length(self.by).or_pointer()),
        }
    }
}
