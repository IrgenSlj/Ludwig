//! Typed and pointer corner edits over the same resolved paths.

use crate::Command;
use crate::cut::{Piece, placed_path};
use crate::fields;
use crate::length::Length;
use crate::refs::{self, CurveRef, TOL};
use crate::steps::{Found, Heard, Steps, Takes, hand, unused};
use crate::tool::add_in;
use ludwig_book::edit::Edit;
use ludwig_book::group;
use ludwig_book::json::{self, Fields, Value};
use ludwig_book::layer::Ink;
use ludwig_book::made;
use ludwig_book::model::{self, Body, Item, ItemId, Sheet, SheetId};
use ludwig_book::paint;
use ludwig_math::num;
use ludwig_ops::table::ludwig;
use ludwig_plane::corner::{self, Corner, Fault, Pick, Side};
use ludwig_plane::curve::{Curve, Refusal};
use ludwig_plane::path::Path;
use ludwig_plane::snap::{On, Snap};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Field};
use ludwig_sketchbook::tool::talk::{Number, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Outcome, Status, Tool};
use std::borrow::Cow;

const PICKS: Field = ("picks", r##"{"type":"array","items":{"$ref":"#/$defs/pick"},"minItems":2,"maxItems":2}"##);

pub(crate) const FILLET_COMMAND: Command = Command::new(
    "Rounds the corner of two lines.",
    Entry::tool(
        &ludwig::FILLET,
        fillet_tool,
        Call::new(
            fillet_call,
            r#"{"picks":[{"curve":{"item":"wall"},"near":[15,0]},{"curve":{"item":"beam"},"near":[-13,20]}],"radius":10}"#,
        ),
    ),
    &[PICKS, fields::RADIUS],
);

pub(crate) const CHAMFER_COMMAND: Command = Command::new(
    "Cuts the corner of two lines off straight.",
    Entry::tool(
        &ludwig::CHAMFER,
        chamfer_tool,
        Call::new(
            chamfer_call,
            r#"{"picks":[{"curve":{"item":"wall"},"near":[15,0]},{"curve":{"item":"beam"},"near":[-13,20]}],"setbacks":[8,12]}"#,
        ),
    ),
    &[
        PICKS,
        (
            "setbacks",
            r#"{"type":"array","items":{"type":"number","exclusiveMinimum":0},"minItems":2,"maxItems":2,"description":"Along the first pick's curve, then the second's."}"#,
        ),
    ],
);

/// The length it starts with, in mm on the drawing's paper: 250 mm at 1:50.
const START: f64 = 5.0;

#[derive(Clone, Copy)]
enum Operation {
    Fillet,
    Chamfer,
}

#[derive(Clone)]
struct Witness {
    key: CurveRef,
    near: Point2,
}

struct Target<'a> {
    path: Cow<'a, Path>,
    index: usize,
    ink: Ink,
    scale: f64,
}

impl<'a> Target<'a> {
    fn new(cx: &Cx, sheet: &'a Sheet, key: &CurveRef) -> Result<Self, &'static str> {
        let item = sheet.item(&key.item).filter(|i| !i.meta.deleted).ok_or("picked item is missing")?;
        let Body::Path(body) = &item.body else { return Err("pick an exact line") };
        if body.path.circle().is_some() {
            return Err("pick a segment or an open arc span");
        }
        let path = if item.place.is_identity() {
            Cow::Borrowed(&body.path)
        } else {
            Cow::Owned(placed_path(item, &body.path)?)
        };
        let index = body.index(key.span).ok_or("picked span is missing")?;
        Ok(Self { path, index, ink: cx.book.ink(item), scale: body.scale })
    }

    fn picked(&self, near: Point2) -> Pick {
        Pick { curve: self.path.curves()[self.index], near }
    }

    fn parts(&self, range: std::ops::Range<usize>) -> impl Iterator<Item = (Curve, Option<usize>)> {
        range.map(|i| (self.path.curves()[i], Some(i)))
    }

    fn keep(&self, side: Side) -> Result<Option<Piece>, &'static str> {
        let len = self.path.curves().len();
        if self.path.closed() || if side.keeps_start { self.index + 1 != len } else { self.index != 0 } {
            return Err("choose free corner ends or two adjacent spans of one path");
        }
        let kept = side.kept.map(|c| (if side.keeps_start { c.reversed() } else { c }, Some(self.index)));
        if side.keeps_start {
            Piece::from_parts(self.parts(0..self.index).chain(kept))
        } else {
            Piece::from_parts(kept.into_iter().chain(self.parts(self.index + 1..len)))
        }
    }

    /// Whether the span `next` follows this one, at once or over the arc that rounds their corner, which then goes.
    fn meets(&self, next: usize) -> bool {
        let curves = self.path.curves();
        let after = |i: usize| (i + 1 < curves.len() || self.path.closed()).then(|| (i + 1) % curves.len());
        let Some(over) = after(self.index) else { return false };
        over == next || after(over) == Some(next) && rounds(&curves[over], &curves[self.index], &curves[next])
    }

    fn join(&self, next: usize, a: Side, b: Side, bridge: Option<Curve>) -> Result<Piece, &'static str> {
        if !self.meets(next) {
            return Err("choose consecutive corner spans of one path");
        }
        let a = a.kept.map(|c| (c.reversed(), Some(self.index)));
        let b = b.kept.map(|c| (c, Some(next)));
        let bridge = bridge.map(|c| (c, None));
        let path = if next < self.index {
            // Over the closing seam: start at the new outgoing contact (or the next unchanged span).
            Piece::from_parts(b.into_iter().chain(self.parts(next + 1..self.index)).chain(a).chain(bridge))?
        } else {
            let rest = self.parts(next + 1..self.path.curves().len());
            Piece::from_parts(self.parts(0..self.index).chain(a).chain(bridge).chain(b).chain(rest))?
        };
        path.ok_or("corner would consume the entire path")
    }

    fn replacement(&self, id: ItemId, piece: Option<Piece>) -> Change {
        Change { id: Some(id), piece, ink: self.ink.clone(), scale: self.scale }
    }
}

/// Whether an arc goes on from the end of one curve into the start of the next without a bend.
fn rounds(arc: &Curve, from: &Curve, to: &Curve) -> bool {
    let on = |a: ludwig_math::vec::Dir2, b: ludwig_math::vec::Dir2| {
        let (a, b) = (a.vec(), b.vec());
        a.dot(b) > 0.0 && a.cross(b).abs() < 1e-6
    };
    matches!(arc, Curve::Arc(_)) && on(from.tangent(1.0), arc.tangent(0.0)) && on(arc.tangent(1.0), to.tangent(0.0))
}

/// The arc that an earlier fillet left between two ends of separate lines.
fn between(sheet: &Sheet, ends: [Point2; 2]) -> Option<(&Item, &model::Path)> {
    let near = |a: Point2, b: Point2| a.distance(b) <= TOL.mm();
    sheet.live().find_map(|item| {
        let Body::Path(body) = &item.body else { return None };
        let [from, to] = [body.path.start(), body.path.end()].map(|p| item.place.apply(p));
        let there = near(from, ends[0]) && near(to, ends[1]) || near(from, ends[1]) && near(to, ends[0]);
        (body.corner && there).then_some((item, body))
    })
}

struct CornerEdit {
    changes: Vec<Change>,
    limited_radius: Option<f64>,
}

struct Change {
    id: Option<ItemId>,
    piece: Option<Piece>,
    ink: Ink,
    scale: f64,
}

impl CornerEdit {
    /// The edits; a connector lies as high as the first of its two items, and between two of one group it is in that.
    fn edits(self, cx: &mut Cx) -> Vec<Edit> {
        let on = cx.book.sheet(cx.sheet);
        let of: Vec<&Item> = self.changes.iter().filter_map(|c| on?.item(c.id.as_ref()?)).collect();
        let mut edits: Vec<Edit> = self.changes.into_iter().map(|change| change.edit(cx)).collect();
        let new = edits.iter().find_map(|e| if let Edit::Add { id, .. } = e { Some(id.clone()) } else { None });
        if let (Some(id), Some(on), [first, second, ..]) = (new, on, of.as_slice()) {
            edits.extend(made::level(on, first, &id));
            edits.extend(group::kept(cx.sheet, first, &id).filter(|_| first.tied == second.tied));
        }
        edits
    }
}

impl Change {
    fn edit(self, cx: &mut Cx) -> Edit {
        match (self.id, self.piece) {
            (Some(id), Some(piece)) => piece.edit(cx.sheet.clone(), id),
            (Some(id), None) => Edit::Delete { sheet: cx.sheet.clone(), id },
            (None, Some(piece)) => {
                let mut made = add_in(cx, self.ink, self.scale, piece.path);
                if let Edit::Add { body: Body::Path(path), .. } = &mut made {
                    path.corner = true;
                }
                made
            }
            (None, None) => unreachable!("a new connector has a path"),
        }
    }

    fn preview(self, draft: &mut Draft) {
        draft.hidden.extend(self.id);
        if let Some(piece) = self.piece {
            draft.parts.push(paint::path(
                &model::Path::new(piece.path, self.scale),
                self.ink.pen,
                model::Place::IDENTITY,
            ));
        }
    }
}

impl Operation {
    fn changes(self, cx: &Cx, picks: [&Witness; 2], lengths: [f64; 2]) -> Result<CornerEdit, &'static str> {
        let sheet =
            cx.active().filter(|s| !s.head.locked && !s.head.hidden).ok_or("choose a visible, unlocked sheet")?;
        let [first, second] = picks;
        if first.key == second.key {
            return Err("pick a second span");
        }
        let a = Target::new(cx, sheet, &first.key)?;
        let b = Target::new(cx, sheet, &second.key)?;
        let picks = [a.picked(first.near), b.picked(second.near)];
        let Corner { sides: [left, right], bridge, radius } = match self {
            Self::Fillet => corner::fillet(picks, lengths[0], TOL),
            Self::Chamfer => corner::chamfer(picks, lengths, TOL),
        }
        .map_err(refusal)?;
        let limited_radius = (matches!(self, Self::Fillet) && lengths[0] - radius > TOL.mm()).then_some(radius);
        if first.key.item == second.key.item {
            let path = match (left.keeps_start, right.keeps_start) {
                (true, false) => a.join(b.index, left, right, bridge),
                (false, true) => b.join(a.index, right, left, bridge.map(|c| c.reversed())),
                _ => Err("choose opposite sides of the path corner"),
            }?;
            return Ok(CornerEdit { changes: vec![a.replacement(first.key.item.clone(), Some(path))], limited_radius });
        }
        // An earlier fillet's arc takes the new radius, or goes with a sharp corner.
        let end = |t: &Target, side: &Side| {
            let ends = (t.path.start(), t.path.end());
            if side.keeps_start { ends.1 } else { ends.0 }
        };
        let was = between(sheet, [end(&a, &left), end(&b, &right)]);
        let mut sides = [
            a.replacement(first.key.item.clone(), a.keep(left)?),
            b.replacement(second.key.item.clone(), b.keep(right)?),
        ];
        // For separate objects the connector is a new path in the current pen, in a stable direction.
        let reverse = first.key.item.0 > second.key.item.0;
        if reverse {
            sides.swap(0, 1);
        }
        let mut changes = Vec::from(sides);
        if let Some(curve) = bridge {
            let curve = if reverse { curve.reversed() } else { curve };
            let piece = Piece::from_parts([(curve, None)])?;
            changes.push(match was {
                Some((item, body)) => {
                    Change { id: Some(ItemId(item.meta.id.clone())), piece, ink: cx.book.ink(item), scale: body.scale }
                }
                None => Change { id: None, piece, ink: cx.ink(), scale: cx.nib() },
            });
        } else if let Some((item, body)) = was {
            changes.push(Change {
                id: Some(ItemId(item.meta.id.clone())),
                piece: None,
                ink: cx.book.ink(item),
                scale: body.scale,
            });
        }
        Ok(CornerEdit { changes, limited_radius })
    }

    /// Why a chamfer is refused, with the longest setbacks that work where they are too long: each side has its own.
    fn fitting(self, why: &str, cx: &Cx, picks: [&Witness; 2], lengths: [f64; 2]) -> String {
        let works = |lengths| self.changes(cx, picks, lengths).is_ok();
        let most = |size: f64, with: &dyn Fn(f64) -> [f64; 2]| {
            if works(with(size)) { Some(size) } else { num::most(size, |size| works(with(size))) }
        };
        // The other side is as good as uncut meanwhile.
        let longest = || Some([most(lengths[0], &|size| [size, 0.01])?, most(lengths[1], &|size| [0.01, size])?]);
        match (why == TOO_LONG).then(longest).flatten().filter(|both| works(*both)) {
            Some([a, b]) => format!("{why}; up to [{}, {}] works", json::to_string(&a), json::to_string(&b)),
            None => why.into(),
        }
    }

    fn call(self, args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
        let key = match self {
            Self::Fillet => "radius",
            Self::Chamfer => "setbacks",
        };
        if !matches!(args, Value::Obj(keys) if keys.len() == 2) {
            return Err(format!("expected picks and {key}"));
        }
        let fields = Fields::of(args).map_err(|e| e.to_string())?;
        let raw = fields.need("picks").map_err(|e| e.to_string())?;
        let Value::Arr(picks) = raw else { return Err("expected two picks".into()) };
        let [a, b] = picks.as_slice() else { return Err("expected two picks".into()) };
        let curves = refs::curves(cx);
        let read = |value| refs::pick(value, &curves).map(|(key, near)| Witness { key, near });
        let a = read(a).map_err(|e| e.to_string())?;
        let b = read(b).map_err(|e| e.to_string())?;
        if a.key == b.key {
            return Err(
                "both picks are the same side of that path: put each `near` at its own side, or give `span`".into()
            );
        }
        let lengths = match self {
            Self::Fillet => [fields.req(key).map_err(|e| e.to_string())?; 2],
            Self::Chamfer => fields.req(key).map_err(|e| e.to_string())?,
        };
        let made = self.changes(cx, [&a, &b], lengths).map_err(|why| self.fitting(why, cx, [&a, &b], lengths))?;
        // The hand sees the smaller one it is given instead; a program would take the size it asked for as drawn.
        if let Some(most) = made.limited_radius {
            let (asked, most) = (json::to_string(&lengths[0]), json::to_string(&((most * 100.0).floor() / 100.0)));
            cx.notes.push(format!("a radius of {asked} does not fit this corner: it is {most}, the most here"));
        }
        Ok(made.edits(cx))
    }

    fn tool(self) -> Box<dyn Tool> {
        let length = Length::Paper(START);
        hand(CornerTool { op: self, first: None, length, sharp: false, limited_radius: None })
    }
}

const TOO_LONG: &str = "a setback exceeds the available span";

fn refusal(fault: Fault) -> &'static str {
    match fault {
        Fault::InvalidValue => "enter a finite, non-negative corner length",
        Fault::InvalidPick => "pick distinct spans on the sides to keep",
        Fault::NoCorner => "the two do not meet, however long",
        Fault::Ambiguous => "pick nearer the intended crossing",
        Fault::Overlap => "the picked spans overlap",
        Fault::SetbackTooLong => TOO_LONG,
        Fault::NoFillet => "no resolved fillet fits this corner",
        Fault::Refused(Refusal::OutOfSpace) => "the corner leaves model space",
        Fault::Refused(Refusal::Degenerate) => "the connector is at or below model resolution",
        Fault::Refused(Refusal::OffCircle) => "the corner does not resolve",
    }
}

pub(crate) fn fillet_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    Operation::Fillet.call(args, cx)
}

pub(crate) fn chamfer_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    Operation::Chamfer.call(args, cx)
}

pub(crate) fn fillet_tool() -> Box<dyn Tool> {
    Operation::Fillet.tool()
}

pub(crate) fn chamfer_tool() -> Box<dyn Tool> {
    Operation::Chamfer.tool()
}

struct CornerTool {
    op: Operation,
    first: Option<(SheetId, Witness)>,
    length: Length,
    /// Shift is down: the two sides just meet.
    sharp: bool,
    limited_radius: Option<f64>,
}

fn mark(draft: &mut Draft, curves: &crate::refs::Curves, p: &Witness, units_per_px: f64) {
    if let Some((t, at)) = curves.curve(&p.key).and_then(|c| c.nearest(p.near)) {
        draft.parts.push(crate::mark::mark(&Snap { at, on: On::Nearest { curve: (), t } }, units_per_px));
    }
}

impl Steps for CornerTool {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Curve
    }

    fn shifted(&mut self, down: bool) {
        self.sharp = down;
    }

    fn step(&mut self, Found { at: near, curve, curves, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        if self.first.as_ref().is_some_and(|(sheet, _)| sheet != cx.sheet) {
            self.first = None;
        }
        self.limited_radius = None;
        let mut draft = Draft::default();
        let result = curve.and_then(|key| {
            let second = Witness { key, near };
            let Some((_, first)) = &self.first else {
                if take {
                    let sheet = cx.active().filter(|s| !s.head.locked && !s.head.hidden);
                    Target::new(cx, sheet.ok_or("choose a visible, unlocked sheet")?, &second.key)?;
                    self.first = Some((cx.sheet.clone(), second.clone()));
                }
                mark(&mut draft, &curves, &second, cx.units_per_px);
                return Ok(None);
            };
            let length = if self.sharp { Some(0.0) } else { self.length.at(cx.nib()) };
            let length = length.ok_or("enter a finite, non-negative corner length")?;
            self.op.changes(cx, [first, &second], [length; 2]).map(Some)
        });
        match result {
            Ok(Some(edit)) => {
                self.limited_radius = edit.limited_radius;
                if take {
                    self.first = None;
                    return Outcome::commit(edit.edits(cx));
                }
                for change in edit.changes {
                    change.preview(&mut draft);
                }
            }
            Err(message) if take => return Outcome::refusal(message),
            _ => {
                if let Some((_, first)) = &self.first {
                    mark(&mut draft, &curves, first, cx.units_per_px);
                }
            }
        }
        Outcome::draft(draft)
    }

    fn given(&mut self, items: Vec<ItemId>, _cx: &mut Cx) -> Outcome {
        unused(&items, "pick the two sides themselves: where you click is what stays")
    }

    fn heard(&mut self, act: &Act, _cx: &mut Cx) -> Heard {
        let Act::Text { text, .. } = act else { return Heard::Not };
        self.length = Length::Typed(json::from_str::<f64>(text).ok().filter(|n| n.is_finite() && *n >= 0.0));
        Heard::Again
    }

    fn forget(&mut self) {
        (self.first, self.limited_radius) = (None, None);
    }

    fn begun(&self) -> bool {
        self.first.is_some()
    }

    fn status(&self) -> Status {
        Status { selected: usize::from(self.first.is_some()), limited_length: self.limited_radius, ..Status::default() }
    }

    fn talk(&self, at: &Where) -> Talk {
        let wants = match self.first {
            Some(_) => "Pick the second side to keep · Shift leaves it sharp",
            None => "Pick the first side to keep",
        };
        let length = Number::length(self.length.at(at.nib));
        match self.op {
            Operation::Fillet => Talk::new(wants).number(&["radius"], "Radius", length),
            Operation::Chamfer => Talk::new(wants).number(&["setbacks"], "Setback", length),
        }
    }
}
