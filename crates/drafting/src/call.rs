//! Line and polyline as calls (docs/PLANE.md 3.2, D5): their references typed as JSON, built by the batch's
//! functions, as the hand's picks are, so a call makes the hand's items to the bit.
//!
//! A reference is `[x, y]`, a value in sheet units, or a construction on the sheet's curves named the snap's way
//! ([`On`]), as `{"on": "end", "curve": {"item": "wall", "span": 0}, "t": 0}`. Its kinds and fields: `end`
//! (curve, t), `intersection` (a, b, t1, t2), `middle` and `centre` (curve), `quadrant` (curve, quarter),
//! `perpendicular` and `tangent` (curve, from, t), `nearest` (curve, t), `guides` (a, b), `guide_curve`
//! (guide, curve, t), `along` (guide, d). A curve's span is 0 when left out; a guide is `{"through": [x, y], "deg": d}`.

use crate::fields;
use crate::operator::{Operation, carry_selection, rotation, scale};
use crate::refs::{self, Curves, Fault, Ref, TOL};
use ludwig_book::edit::Edit;
use ludwig_book::group;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::model::{self, Body, ItemId};
use ludwig_plane::curve::Refusal;
use ludwig_plane::path::Path;
use ludwig_plane::place::Motion;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::Takes;

/// What a program writes to call `line`.
pub(crate) const LINE_TAKES: Takes = Takes { id: "line", fields: &[fields::REFS] };

/// What a program writes to call `polyline`.
pub(crate) const POLYLINE_TAKES: Takes = Takes {
    id: "polyline",
    fields: &[
        fields::REFS,
        fields::CLOSED,
        (
            "tangent_ends",
            r#"{"type":"array","items":{"type":"integer","minimum":2},"description":"Ascending indices of the points reached by an arc tangent to the segment before; the closing point is refs' length."}"#,
        ),
    ],
};

/// What a program writes to call `smooth_curve`.
pub(crate) const SMOOTH_CURVE_TAKES: Takes = Takes { id: "smooth_curve", fields: &[fields::REFS, fields::CLOSED] };

/// What a program writes to call `move`.
pub(crate) const MOVE_TAKES: Takes = Takes { id: "move", fields: &[fields::ITEMS, fields::BASE, fields::TARGET] };

/// What a program writes to call `copy`.
pub(crate) const COPY_TAKES: Takes = Takes { id: "copy", fields: &[fields::ITEMS, fields::BASE, fields::TARGET] };

/// What a program writes to call `rotate`.
pub(crate) const ROTATE_TAKES: Takes = Takes { id: "rotate", fields: &[fields::ITEMS, fields::BASE, fields::DEGREES] };

/// What a program writes to call `mirror`.
pub(crate) const MIRROR_TAKES: Takes = Takes {
    id: "mirror",
    fields: &[
        fields::ITEMS,
        fields::BASE,
        fields::TARGET,
        ("copy", r#"{"type":"boolean","description":"Keep the originals."}"#),
    ],
};

/// What a program writes to call `scale`.
pub(crate) const SCALE_TAKES: Takes =
    Takes { id: "scale", fields: &[fields::ITEMS, fields::BASE, ("factor", r#"{"type":"number"}"#)] };

/// What a program writes to call `align`.
pub(crate) const ALIGN_TAKES: Takes = Takes {
    id: "align",
    fields: &[
        fields::ITEMS,
        (
            "points",
            r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":2,"maxItems":2,"description":"Two points of the items: the first goes onto the first of onto, the second sets the turn."}"##,
        ),
        ("onto", r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":2,"maxItems":2}"##),
        (
            "fit",
            r#"{"type":"boolean","description":"Scale too, so that the second point lands on the second of onto."}"#,
        ),
    ],
};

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

/// Smooth curve: `{"refs": [...], "closed": false}`, through every point in order.
pub(crate) fn smooth_curve(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = |f: Fields| Ok::<_, Error>((f.req::<Vec<Ref>>("refs")?, f.or("closed", false)?));
    let (refs, closed) = Fields::of(args).and_then(read).map_err(|e| e.to_string())?;
    let path = refs::smooth(&curves(cx), &refs, closed, TOL).map_err(why)?;
    let id = cx.ids.item(cx.book.sheet(cx.sheet));
    Ok(vec![add(cx, id, path)])
}

fn transform(args: &Value, cx: &mut Cx, op: Operation) -> Result<Vec<Edit>, String> {
    let (motion, items, copy) = read_transform(args, cx, op).map_err(|e| e.to_string())?;
    let edits = carry_selection(cx, &items, &motion, copy).map_err(why)?;
    // The hand picks a whole group; a call carries what it names.
    let stay = cx.active().map_or(0, |s| group::whole(s, &items).len().saturating_sub(items.len()));
    if stay > 0 && !copy {
        cx.notes.push(format!(
            "{stay} more in the same group left where it is: name every item of a group to keep it together"
        ));
    }
    Ok(edits)
}

/// The two points a field names.
pub(crate) fn two(f: &Fields, curves: &Curves, key: &str) -> Result<[Point2; 2], Error> {
    let refs: Vec<Ref> = f.req(key)?;
    let [a, b] = &refs[..] else { return Err(Error::new("expected two points").in_field(key)) };
    let at = |r| curves.resolve(r, TOL).ok_or_else(|| Error::new("reference does not resolve").in_field(key));
    Ok([at(a)?, at(b)?])
}

fn read_transform(args: &Value, cx: &Cx, op: Operation) -> Result<(Motion, Vec<ItemId>, bool), Error> {
    let f = Fields::of(args)?;
    let names: Vec<String> = f.req("items")?;
    let curves = curves(cx);
    let resolve =
        |key| curves.resolve(&f.req(key)?, TOL).ok_or_else(|| Error::new("reference does not resolve").in_field(key));
    if op == Operation::Align {
        let motion = Motion::aligned(two(&f, &curves, "points")?, two(&f, &curves, "onto")?, f.or("fit", false)?, TOL)
            .map_err(|_| Error::new("two distinct points go onto two distinct points"))?;
        return Ok((motion, names.into_iter().map(ItemId).collect(), false));
    }
    let base = resolve("base")?;
    let mut copy = op == Operation::Copy;
    let motion = match op {
        Operation::Align => unreachable!("read above"),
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

/// Two points of the items onto two others: moved and turned, and with `fit` scaled.
pub fn align_items(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    transform(args, cx, Operation::Align)
}

/// Uniformly scale selected items about base.
pub fn scale_items(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    transform(args, cx, Operation::Scale)
}

pub(crate) fn curves(cx: &Cx) -> Curves {
    cx.active().map(|s| Curves::shown(cx.book, s, TOL)).unwrap_or_default()
}

/// The edit the hand's pick makes: the path on the active sheet, in the style's pen at the view's scale.
fn add(cx: &Cx, id: ItemId, path: Path) -> Edit {
    let body = Body::Path(model::Path::new(path, cx.nib()));
    Edit::Add { sheet: cx.sheet.clone(), id, pen: cx.style.pen, layer: cx.layer.clone(), body }
}

pub(crate) fn why(fault: Fault) -> String {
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
    ludwig_book::refs::KINDS.into_iter()
}
