//! Line and polyline as calls (docs/PLANE.md 3.2, D5): their references typed as JSON, built by the batch's
//! functions, as the hand's picks are, so a call makes the hand's items to the bit.
//!
//! A reference is `[x, y]`, a value in sheet units, or a construction on the sheet's curves named the snap's way
//! ([`On`]), as `{"on": "end", "curve": {"item": "wall", "span": 0}, "t": 0}`. Its kinds and fields: `end`
//! (curve, t), `intersection` (a, b, t1, t2), `middle` and `centre` (curve), `quadrant` (curve, quarter),
//! `perpendicular` and `tangent` (curve, from, t), `nearest` (curve, t), `guides` (a, b), `guide_curve`
//! (guide, curve, t), `along` (guide, d). A curve's span is 0 when left out; a guide is `{"through": [x, y], "deg": d}`.

use crate::operator::{Operation, carry_selection, rotation, scale};
use crate::refs::{self, CurveRef, Curves, Fault, Ref, TOL};
use ludwig_plane::curve::Refusal;
use ludwig_plane::guide::Guide;
use ludwig_plane::path::Path;
use ludwig_plane::place::Motion;
use ludwig_plane::snap::On;
use ludwig_sketchbook::edit::Edit;
use ludwig_sketchbook::json::{Error, Fields, FromJson, Value};
use ludwig_sketchbook::model::{self, Body, ItemId};
use ludwig_sketchbook::tool::Cx;

/// Line: `{"refs": [...]}`, a path per segment, each from the point before.
pub fn line(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let refs: Vec<Ref> = Fields::of(args).and_then(|f| f.req("refs")).map_err(|e| e.to_string())?;
    let mut curves = curves(cx);
    let sheet = cx.book.sheet(cx.sheet);
    let made = refs::lines(&mut curves, &refs, || cx.ids.item(sheet), TOL).map_err(why)?;
    Ok(made.into_iter().map(|(id, path)| add(cx, id, path)).collect())
}

/// Polyline: `{"refs": [...], "closed": false, "tangent_ends": []}`, with optional tangent continuations.
pub fn polyline(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = |f: Fields| {
        Ok::<_, Error>((f.req::<Vec<Ref>>("refs")?, f.or("closed", false)?, f.or("tangent_ends", Vec::<u32>::new())?))
    };
    let (refs, closed, tangent_ends) = Fields::of(args).and_then(read).map_err(|e| e.to_string())?;
    let path = refs::polyline_with_tangents(&curves(cx), &refs, closed, &tangent_ends, TOL).map_err(why)?;
    let id = cx.ids.item(cx.book.sheet(cx.sheet));
    Ok(vec![add(cx, id, path)])
}

fn transform(args: &Value, cx: &mut Cx, op: Operation) -> Result<Vec<Edit>, String> {
    let (motion, items, copy) = read_transform(args, cx, op).map_err(|e| e.to_string())?;
    carry_selection(cx, &items, &motion, copy).map_err(why)
}

fn read_transform(args: &Value, cx: &Cx, op: Operation) -> Result<(Motion, Vec<ItemId>, bool), Error> {
    let f = Fields::of(args)?;
    let names: Vec<String> = f.req("items")?;
    let curves = curves(cx);
    let resolve =
        |key| curves.resolve(&f.req(key)?, TOL).ok_or_else(|| Error::new("reference does not resolve").in_field(key));
    let base = resolve("base")?;
    let mut copy = op == Operation::Copy;
    let motion = match op {
        Operation::Move | Operation::Copy => {
            let to = resolve("target")?;
            if base == to {
                return Err(Error::new("base and target coincide"));
            }
            Motion::moved(to - base)
        }
        Operation::Rotate => rotation(base, f.req("degrees")?)
            .ok_or_else(|| Error::new("angle must be finite and differ from a full turn"))?,
        Operation::Mirror => {
            copy = f.or("copy", false)?;
            Motion::mirrored(base, resolve("target")?, TOL)
                .map_err(|_| Error::new("mirror axis needs two distinct points in model space"))?
        }
        Operation::Scale => {
            if let Value::Obj(fields) = args
                && fields.iter().any(|(key, _)| !matches!(key.as_str(), "items" | "base" | "factor"))
            {
                return Err(Error::new("uniform scale accepts items, base and one factor"));
            }
            scale(base, f.req("factor")?)
                .ok_or_else(|| Error::new("scale factor must be finite, positive and different from one"))?
        }
    };
    Ok((motion, names.into_iter().map(ItemId).collect(), copy))
}

pub fn move_items(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    transform(args, cx, Operation::Move)
}

pub fn copy_items(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    transform(args, cx, Operation::Copy)
}

/// Rotate selected items counter-clockwise about a reference point, by degrees.
pub fn rotate_items(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    transform(args, cx, Operation::Rotate)
}

/// Mirror across the line through base and target. Copy keeps the originals.
pub fn mirror_items(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    transform(args, cx, Operation::Mirror)
}

/// Uniformly scale selected items about base.
pub fn scale_items(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    transform(args, cx, Operation::Scale)
}

pub(crate) fn curves(cx: &Cx) -> Curves {
    cx.active().map(|s| Curves::of(s, TOL)).unwrap_or_default()
}

/// The edit the hand's pick makes: the path on the active sheet, in the style's pen at the view's scale.
fn add(cx: &Cx, id: ItemId, path: Path) -> Edit {
    let body = Body::Path(model::Path { path, scale: cx.units_per_px });
    Edit::Add { sheet: cx.sheet.clone(), id, pen: cx.style.pen, body }
}

fn why(fault: Fault) -> String {
    match fault {
        Fault::Unresolved(i) => format!("reference {i} does not resolve on the sheet's curves"),
        Fault::Refused(r) | Fault::Tangent(r) => format!(
            "segment {} is refused: {}",
            r.span,
            match r.why {
                Refusal::OutOfSpace => "it leaves model space",
                Refusal::Degenerate if matches!(fault, Fault::Tangent(_)) =>
                    "its tangent and end do not resolve an arc",
                Refusal::Degenerate => "its ends are the same point",
                Refusal::OffCircle => "its end is off the circle",
            }
        ),
        Fault::TooFew => "too few points".into(),
        Fault::TangentEnds => {
            "tangent_ends must be strictly increasing endpoint indices after the first segment".into()
        }
        Fault::Missing(i) => format!("item {i} is not on the sheet"),
        Fault::Carried(i, r) => format!(
            "item {i} is refused: span {} {}",
            r.span,
            match r.why {
                Refusal::OutOfSpace => "leaves model space",
                Refusal::Degenerate => "shrinks below the resolution",
                Refusal::OffCircle => "falls off its circle",
            }
        ),
        Fault::Mirrored(i) => format!("item {i} is not a drafted path, and a mirror carries only those"),
    }
}

impl FromJson for CurveRef {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(CurveRef { item: ItemId(f.req("item")?), span: f.or("span", 0u32)? as usize })
    }
}

#[derive(Clone, Copy)]
enum ReferenceKind {
    End,
    Intersection,
    Middle,
    Centre,
    Quadrant,
    Perpendicular,
    Tangent,
    Nearest,
    Guides,
    GuideCurve,
    Along,
}

use ReferenceKind::*;
const REFERENCE_KINDS: &[(&str, ReferenceKind)] = &[
    ("end", End),
    ("intersection", Intersection),
    ("middle", Middle),
    ("centre", Centre),
    ("quadrant", Quadrant),
    ("perpendicular", Perpendicular),
    ("tangent", Tangent),
    ("nearest", Nearest),
    ("guides", Guides),
    ("guide_curve", GuideCurve),
    ("along", Along),
];

/// How a model writes a point reference, for an agent's `rows` tool.
pub const REFERENCES: &str = "A point is [x, y] in the sheet's units, or a construction on a curve already on the \
sheet: {\"on\": kind, ...}. A curve is {\"item\": id, \"span\": n}, its n-th curve from 0 (0 when left out); t \
is a place on it, 0 at its start to 1 at its end. Kinds: end (curve, t: 0 or 1); intersection (a, b, and t1, t2 \
near the crossing on each); middle (curve); centre (curve); quadrant (curve, quarter: 0 east, 1 north, 2 west, \
3 south); perpendicular and tangent (curve, from: [x, y], t near the foot); nearest (curve, t); guides (a, b); \
guide_curve (guide, curve, t); along (guide, d: distance from its point). A guide is {\"through\": [x, y], \
\"deg\": angle}.";

/// The tags used by structured point references. A coordinate pair is also accepted as a point value.
pub fn reference_kinds() -> impl Iterator<Item = &'static str> {
    REFERENCE_KINDS.iter().map(|(name, _)| *name)
}

impl FromJson for Ref {
    fn read(v: &Value) -> Result<Self, Error> {
        if v.as_array().is_some() {
            return FromJson::read(v).map(Ref::At);
        }
        let f = Fields::of(v)?;
        let guide = |key: &str| f.need(key).and_then(guide).map_err(|e| e.in_field(key));
        let tag: String = f.req("on")?;
        let kind = REFERENCE_KINDS
            .iter()
            .find_map(|&(name, kind)| (name == tag).then_some(kind))
            .ok_or_else(|| Error::new(format!("no construction `{tag}`")).in_field("on"))?;
        Ok(Ref::On(match kind {
            End => On::End { curve: f.req("curve")?, t: f.req("t")? },
            Intersection => On::Intersection { a: f.req("a")?, b: f.req("b")?, t1: f.req("t1")?, t2: f.req("t2")? },
            Middle => On::Middle { curve: f.req("curve")? },
            Centre => On::Centre { curve: f.req("curve")? },
            Quadrant => On::Quadrant { curve: f.req("curve")?, quarter: quarter(f.req("quarter")?)? },
            Perpendicular => On::Perpendicular { curve: f.req("curve")?, from: f.req("from")?, t: f.req("t")? },
            Tangent => On::Tangent { curve: f.req("curve")?, from: f.req("from")?, t: f.req("t")? },
            Nearest => On::Nearest { curve: f.req("curve")?, t: f.req("t")? },
            Guides => On::Guides { a: guide("a")?, b: guide("b")? },
            GuideCurve => On::GuideCurve { guide: guide("guide")?, curve: f.req("curve")?, t: f.req("t")? },
            Along => On::Along { guide: guide("guide")?, d: f.req("d")? },
        }))
    }
}

fn guide(v: &Value) -> Result<Guide, Error> {
    let f = Fields::of(v)?;
    Ok(Guide { through: f.req("through")?, deg: f.req("deg")? })
}

fn quarter(q: u32) -> Result<u8, Error> {
    u8::try_from(q).ok().filter(|&q| q < 4).ok_or_else(|| Error::new("a quarter is 0 to 3").in_field("quarter"))
}
