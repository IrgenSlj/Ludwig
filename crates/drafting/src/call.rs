//! Line and polyline as calls (decision D5): their references typed as JSON, built by the batch's
//! functions, as the hand's picks are, so a call makes the hand's items to the bit.
//!
//! A reference is `[x, y]`, a value in sheet units, or a construction on the sheet's curves named the snap's way
//! ([`On`]), as `{"on": "end", "curve": {"item": "wall", "span": 0}, "t": 0}`. Its kinds and fields: `end`
//! (curve, t), `intersection` (a, b, t1, t2), `middle` and `centre` (curve), `quadrant` (curve, quarter),
//! `perpendicular` and `tangent` (curve, from, t), `nearest` (curve, t), `guides` (a, b), `guide_curve`
//! (guide, curve, t), `along` (guide, d). A curve's span is 0 when left out; a guide is `{"through": [x, y], "deg": d}`.

use crate::away::{self, Go};
use crate::refs::{self, ArcTo, Curves, Fault, Ref, TOL, curves};
use crate::selection::carry_row;
use crate::sizes::{By, Carry, FACTOR, Sizes};
use crate::solids;
use crate::transform::{MOST, Operation, rotation};
use ludwig_book::edit::Edit;
use ludwig_book::group;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::model::{self, Body, ItemId};
use ludwig_plane::curve::Refusal;
use ludwig_plane::path::Path;
use ludwig_plane::place::Motion;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::{Point2, Vec2};

/// Line: `{"refs": [...]}`, a path per segment, each from the point before.
pub fn line(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let refs: Vec<Ref> = Fields::of(args).and_then(|f| f.req("refs")).map_err(|e| e.to_string())?;
    let mut curves = curves(cx);
    begins(cx, &curves, &refs);
    let sheet = cx.book.sheet(cx.sheet);
    let made = refs::lines(&mut curves, &refs, || cx.ids.item(sheet), TOL).map_err(why)?;
    Ok(made.into_iter().map(|(id, path)| add(cx, id, path)).collect())
}

/// Polyline: `{"refs": [...], "closed": false, "tangent_ends": [], "arc_ends": []}`, its edges straight, arcs that go on from the one
/// before, or arcs through a point.
pub fn polyline(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = |f: Fields| {
        let arcs = (f.or("tangent_ends", Vec::<u32>::new())?, f.or("arc_ends", Vec::<ArcTo>::new())?);
        Ok::<_, Error>((f.req::<Vec<Ref>>("refs")?, f.or("closed", false)?, arcs))
    };
    let (refs, closed, (tangent_ends, arcs)) = Fields::of(args).and_then(read).map_err(|e| e.to_string())?;
    let curves = curves(cx);
    begins(cx, &curves, &refs);
    let path = refs::polyline_with_arcs(&curves, &refs, closed, &tangent_ends, &arcs, TOL).map_err(why)?;
    let id = cx.ids.item(cx.book.sheet(cx.sheet));
    Ok(vec![add(cx, id, path)])
}

/// Smooth curve: `{"refs": [...], "closed": false}`, through every point in order.
pub(crate) fn smooth_curve(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = |f: Fields| Ok::<_, Error>((f.req::<Vec<Ref>>("refs")?, f.or("closed", false)?));
    let (refs, closed) = Fields::of(args).and_then(read).map_err(|e| e.to_string())?;
    let curves = curves(cx);
    begins(cx, &curves, &refs);
    let path = refs::smooth(&curves, &refs, closed, TOL).map_err(why)?;
    let id = cx.ids.item(cx.book.sheet(cx.sheet));
    Ok(vec![add(cx, id, path)])
}

/// Says where what is drawn through these begins.
fn begins(cx: &Cx, curves: &Curves, refs: &[Ref]) {
    refs.first().and_then(|first| refs::place(cx, curves, first));
}

fn transform(args: &Value, cx: &mut Cx, op: Operation) -> Result<Vec<Edit>, String> {
    if op == Operation::Scale {
        scale_fields(args)?;
    }
    let given = |key| Fields::of(args).is_ok_and(|f| matches!(f.get(key), Ok(Some(_))));
    match (given("items"), given("parts")) {
        (true, parts) if op == Operation::Rotate && given("axis_points") => return turn_about(args, cx, parts),
        (true, false) if given("place") => return Err("`place` is of a solid: give `parts`".into()),
        (true, false) if op == Operation::Scale && given("alone") => {
            return Err("`alone` is of a solid: give `parts`".into());
        }
        (true, false) => {}
        (false, true) if op == Operation::Scale => return scale_parts(args, cx),
        (false, true) => return transform_parts(args, cx, op),
        (true, true) => return transform_both(args, cx, op),
        (false, false) => return Err("give `items`, or `parts` for solids".into()),
    }
    let (by, items, copy) = read_transform(args, cx, op).map_err(|e| e.to_string())?;
    let by = by.ok_or(FACTOR)?;
    let edits = carry_items(args, cx, op, (&items, by, copy))?;
    if copy {
        solids::tell(cx, &items, "copy takes `parts` for solids");
    } else {
        tell_group(cx, &items);
    }
    Ok(edits)
}

/// The hand picks a whole group; a call carries what it names.
fn tell_group(cx: &mut Cx, items: &[ItemId]) {
    let stay = cx.active().map_or(0, |s| group::whole(s, items).len().saturating_sub(items.len()));
    if stay > 0 {
        cx.notes.push(format!(
            "{stay} more in the same group left where it is: name every item of a group to keep it together"
        ));
    }
}

/// `items`, and `parts` with them, turned about an axis in space: a line that leaves the plane of its drawing goes to one that lies where
/// it then is.
fn turn_about(args: &Value, cx: &mut Cx, parts: bool) -> Result<Vec<Edit>, String> {
    let f = Fields::of(args).map_err(|e| e.to_string())?;
    if matches!(f.get("base"), Ok(Some(_))) {
        return Err("Give base or axis_points".into());
    }
    let read = || {
        let items: Vec<String> = f.req("items")?;
        Ok::<_, Error>((items, f.req("axis_points")?, f.req("degrees")?, f.or("copy", false)?))
    };
    let (items, axis, degrees, copy) = read().map_err(|e| e.to_string())?;
    let mut items: Vec<ItemId> = items.into_iter().map(ItemId).collect();
    let there = |id: &ItemId| cx.active().is_some_and(|s| s.live().any(|i| i.meta.id == id.0));
    if let Some(gone) = items.iter().find(|id| !there(id)) {
        return Err(format!("`{}` is not on this sheet", gone.0));
    }
    let made = if parts {
        let names: Vec<String> = f.req("parts").map_err(|e| e.to_string())?;
        let parts = solids::named(cx, &names)?;
        solids::own_lines(&parts, &mut items, cx.sheet);
        transform_parts(args, cx, Operation::Rotate)?
    } else {
        Vec::new()
    };
    let (figure, by) = solids::turn(axis, degrees).map_err(|fault| fault.words())?;
    let lines = [(cx.sheet.clone(), items)];
    let lines = if lines[0].1.is_empty() { &[][..] } else { &lines };
    let gone = away::carry(cx, lines, &Go::Carried(by), &figure, copy, 1)?;
    cx.notes.extend(gone.said);
    if let ([(_, items)], false) = (lines, copy) {
        tell_group(cx, items);
    }
    Ok(solids::beside(made, gone.edits))
}

fn carry_items(args: &Value, cx: &mut Cx, op: Operation, what: (&[ItemId], By, bool)) -> Result<Vec<Edit>, String> {
    let (items, by, copy) = what;
    let count = Fields::of(args).map_err(|e| e.to_string()).and_then(|f| count(&f, op))?;
    carry_row(cx, items, by, copy, count).map_err(|fault| match fault {
        Fault::Missing(i) if i < items.len() => format!("`{}` is not on this sheet", items[i].0),
        Fault::Uneven(i) if i < items.len() => format!("`{}` {UNEVEN}", items[i].0),
        fault => why(fault),
    })
}

/// `items` and `parts` together: one step carries the lines and the solids, by the same points and numbers. A line that one of
/// the solids is drawn by goes as that does.
fn transform_both(args: &Value, cx: &mut Cx, op: Operation) -> Result<Vec<Edit>, String> {
    let f = Fields::of(args).map_err(|e| e.to_string())?;
    let (by, mut items, copy) = read_transform(args, cx, op).map_err(|e| e.to_string())?;
    let names: Vec<String> = f.req("parts").map_err(|e| e.to_string())?;
    let parts = solids::named(cx, &names)?;
    solids::own_lines(&parts, &mut items, cx.sheet);
    let made = if op == Operation::Scale { scale_parts(args, cx)? } else { transform_parts(args, cx, op)? };
    match by {
        Some(by) if !items.is_empty() => Ok(solids::beside(made, carry_items(args, cx, op, (&items, by, copy))?)),
        _ => Ok(made),
    }
}

/// The two points a field names.
pub(crate) fn two(f: &Fields, curves: &Curves, key: &str) -> Result<[Point2; 2], Error> {
    let refs: Vec<Ref> = f.req(key)?;
    let [a, b] = &refs[..] else { return Err(Error::new("expected two points").in_field(key)) };
    let at = |r| curves.resolve(r, TOL).ok_or_else(|| Error::new("reference does not resolve").in_field(key));
    Ok([at(a)?, at(b)?])
}

/// What carries the items, which these are, and whether they are copied. No motion is a size that lines have not.
fn read_transform(args: &Value, cx: &Cx, op: Operation) -> Result<(Option<By>, Vec<ItemId>, bool), Error> {
    let f = Fields::of(args)?;
    let items = f.req::<Vec<String>>("items")?.into_iter().map(ItemId).collect();
    if op != Operation::Scale {
        let (by, copy) = carries(&f, &curves(cx), op)?;
        if by.rise != 0.0 {
            crate::extrude::figure(cx).map_err(Error::new)?;
        }
        return Ok((Some(by.into()), items, copy));
    }
    let base = curves(cx).resolve(&f.req("base")?, TOL);
    let base = base.ok_or_else(|| Error::new("reference does not resolve").in_field("base"))?;
    let solids = matches!(f.get("parts"), Ok(Some(_)));
    let by = Sizes::new(base, 0.0, Sizes::read(&f, solids)?).and_then(|s| s.lines());
    Ok((by, items, f.or("copy", false)?))
}

/// A size in a field that does not count would be passed over in silence.
fn scale_fields(args: &Value) -> Result<(), String> {
    const TAKES: [&str; 7] = ["items", "parts", "place", "base", "factor", "copy", "alone"];
    match args {
        Value::Obj(fields) if fields.iter().any(|(key, _)| !TAKES.contains(&&**key)) => {
            Err("scale takes items or parts, place, base, copy, alone and factor: one number is a uniform scale, \
                 [x, y] or [x, y, z] one for each axis"
                .into())
        }
        _ => Ok(()),
    }
}

/// `{"parts": ids or names, "place": number, "base": ref, "factor": number or one for each axis, "alone": true, "copy": true}`:
/// from a point of the figure in hand; without one, from the middle of the solids at their foot.
fn scale_parts(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    use crate::solids::change::Which;
    use crate::solids::scale::{foot, scaled};
    let f = Fields::of(args).map_err(|e| e.to_string())?;
    let parts = solids::named(cx, &f.req::<Vec<String>>("parts").map_err(|e| e.to_string())?)?;
    let place = solids::placed(&f, &parts)?;
    let taken: Vec<solids::Taken> = parts.into_iter().map(|p| (p, place)).collect();
    let flag = |key| f.or(key, false).map_err(|e| e.to_string());
    let which = match (flag("alone")?, flag("copy")?) {
        (true, true) => return Err("give `alone` or `copy`: a copy is a solid of its own".into()),
        (true, _) if place.is_none() => return Err("`alone` is of one place: give its number in `place`".into()),
        (true, _) => Which::Alone,
        (_, true) => Which::Copy,
        _ => Which::Linked,
    };
    let (base, high) = match f.opt::<Ref>("base").map_err(|e| e.to_string())? {
        Some(at) => (curves(cx).resolve(&at, TOL).ok_or("base: reference does not resolve")?, 0.0),
        None => foot(cx, &taken).ok_or("give `base`: the drawing does not tell the middle of these")?,
    };
    let by = Sizes::read(&f, true).map_err(|e| e.to_string())?;
    let sizes = Sizes::new(base, high, by).ok_or(FACTOR)?;
    scaled(cx, &taken, &sizes, which).map_err(|fault| fault.words())
}

/// What refuses a scale along one axis for a thing with a shape of its own.
pub(crate) const UNEVEN: &str = "keeps its shape: it takes one size all ways";

/// How many copies stand in a row, for Copy alone.
pub(crate) fn count(f: &Fields, op: Operation) -> Result<u32, String> {
    if op != Operation::Copy {
        return Ok(1);
    }
    let count = f.or("copies", 1).map_err(|e| e.to_string())?;
    if (1..=MOST).contains(&count) { Ok(count) } else { Err(format!("copies: from 1 to {MOST}")) }
}

/// What refuses a turn that is none.
pub(crate) const TURN: &str = "angle must be finite and differ from a full turn";

/// What the call's points and numbers tell to go through, and whether what goes is a copy.
fn carries(f: &Fields, curves: &Curves, op: Operation) -> Result<(Carry, bool), Error> {
    let resolve =
        |key| curves.resolve(&f.req(key)?, TOL).ok_or_else(|| Error::new("reference does not resolve").in_field(key));
    if op == Operation::Align {
        let motion = Motion::aligned(two(f, curves, "points")?, two(f, curves, "onto")?, f.or("fit", false)?, TOL)
            .map_err(|_| Error::new("two distinct points go onto two distinct points"))?;
        return Ok((motion.into(), false));
    }
    let copy = op == Operation::Copy || op != Operation::Move && f.or("copy", false)?;
    let mut rise = 0.0;
    if matches!(op, Operation::Move | Operation::Copy) {
        rise = f.or("rise", 0.0)?;
        // Straight up takes no points.
        if rise != 0.0 && ["base", "target"].iter().all(|key| matches!(f.get(key), Ok(None))) {
            return Ok((Carry { motion: Motion::moved(Vec2::ZERO), rise }, copy));
        }
    }
    let base = resolve("base")?;
    let motion = match op {
        Operation::Align | Operation::Scale => unreachable!("read before"),
        Operation::Move | Operation::Copy => {
            let to = resolve("target")?;
            if base == to && rise == 0.0 {
                return Err(Error::new("base and target coincide"));
            }
            Motion::moved(to - base)
        }
        Operation::Rotate => rotation(base, f.req("degrees")?).ok_or_else(|| Error::new(TURN))?,
        Operation::Mirror => Motion::mirrored(base, resolve("target")?, TOL)
            .map_err(|_| Error::new("mirror axis needs two distinct points in model space"))?,
    };
    Ok((Carry { motion, rise }, copy))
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

/// Items or solids so many times their size, from the base.
pub fn scale_items(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    transform(args, cx, Operation::Scale)
}

/// `{"parts": ids or names, "place": the number of one place of one solid, "base": ref, "target": ref}`, or `"degrees"` for the
/// target; a turn without a base is about the middle of the solids.
fn transform_parts(args: &Value, cx: &mut Cx, op: Operation) -> Result<Vec<Edit>, String> {
    use crate::solids::{Taken, carry, middle, named, placed, row};
    let f = Fields::of(args).map_err(|e| e.to_string())?;
    let names: Vec<String> = f.req("parts").map_err(|e| e.to_string())?;
    let parts = named(cx, &names)?;
    let place = placed(&f, &parts)?;
    let taken: Vec<Taken> = parts.into_iter().map(|p| (p, place)).collect();
    if op == Operation::Align && f.or("fit", false).map_err(|e| e.to_string())? {
        return Err("A solid keeps its size. Omit fit.".into());
    }
    if op == Operation::Rotate
        && let Some(axis) = f.opt("axis_points").map_err(|e| e.to_string())?
    {
        if matches!(f.get("base"), Ok(Some(_))) {
            return Err("Give base or axis_points".into());
        }
        let degrees = f.req("degrees").map_err(|e| e.to_string())?;
        let copy = f.or("copy", false).map_err(|e| e.to_string())?;
        return solids::around(cx, &taken, axis, degrees, copy).map_err(|fault| fault.words());
    }
    let own = op == Operation::Rotate && !matches!(f.get("base"), Ok(Some(_)));
    let by = if own {
        let (_, figure) = crate::extrude::figure(cx)?;
        let base = middle(cx, &taken, &figure).ok_or("give `base`: the drawing does not tell the middle of these")?;
        f.req("degrees").and_then(|by| rotation(base, by).map(Carry::from).ok_or_else(|| Error::new(TURN)))
    } else {
        carries(&f, &curves(cx), op).map(|(by, _)| by)
    };
    let copy = op == Operation::Copy || f.or("copy", false).map_err(|e| e.to_string())?;
    let by = row(by.map_err(|e| e.to_string())?, count(&f, op)?);
    carry(cx, &taken, &by, op, copy).map_err(|fault| fault.words())
}

/// The edit the hand's pick makes: the path on the active sheet, in the style's pen at the view's scale.
pub(crate) fn add(cx: &Cx, id: ItemId, path: Path) -> Edit {
    let body = Body::Path(model::Path::new(path, cx.nib()));
    Edit::Add { sheet: cx.sheet.clone(), id, pen: cx.style.pen, layer: cx.layer.clone(), body }
}

pub(crate) fn why(fault: Fault) -> String {
    match fault {
        Fault::Unresolved(i) => format!("reference {i} does not resolve on the sheet's curves"),
        Fault::Refused(r) | Fault::Tangent(r) | Fault::Through(r) => format!(
            "segment {} is refused: {}",
            r.span,
            match r.why {
                Refusal::OutOfSpace => "it leaves model space",
                Refusal::Degenerate if matches!(fault, Fault::Tangent(_)) =>
                    "its tangent and end do not resolve an arc",
                Refusal::Degenerate if matches!(fault, Fault::Through(_)) =>
                    "its two ends and the point it goes through lie on one straight line, or two of them are one",
                Refusal::Degenerate => "its ends are the same point",
                Refusal::OffCircle => "its end is off the circle",
            }
        ),
        Fault::TooFew => "too few points".into(),
        Fault::TangentEnds => {
            "tangent_ends must be strictly increasing endpoint indices after the first segment".into()
        }
        Fault::Arcs => {
            "`arc_ends`: `end` is the index of the point where an edge ends, from 1, and no edge bends twice".into()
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
        Fault::Uneven(i) => format!("item {i} {UNEVEN}"),
        Fault::Mirrored(i) => {
            format!("item {i} has a side to be read from: a mirror carries lines, strokes and copies of a block")
        }
    }
}

/// How a model writes a point reference, for an agent's `rows` tool.
pub const REFERENCES: &str = "A point is [x, y], or a construction on a curve of the sheet: {\"on\": kind, ...}. A \
curve is {\"item\": id, \"span\": n}, its n-th curve from 0 (0 when left out); t is a place on it, from 0 at its start \
to 1 at its end. Kinds: end (curve, t: 0 or 1); intersection (a, b, and t1, t2 near the crossing on each); middle \
(curve); centre (curve); quadrant (curve, quarter: 0 east, 1 north, 2 west, 3 south); perpendicular and tangent \
(curve, from: [x, y], t near the foot); nearest (curve, t); guides (a, b); guide_curve (guide, curve, t); along \
(guide, d: distance from its point). A guide is {\"through\": [x, y], \"deg\": angle}.";

/// The tags used by structured point references. A coordinate pair is also accepted as a point value.
pub fn reference_kinds() -> impl Iterator<Item = &'static str> {
    ludwig_book::refs::KINDS.into_iter()
}
