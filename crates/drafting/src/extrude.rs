//! Extrude by pick and by call: a closed path of a figure becomes a part, a solid that goes a depth from the figure's
//! plane (L4). The closed paths that lie in the outline are its holes. The part only names the paths, so the solid
//! follows every change of the drawing, and one undo takes both back.

use crate::Command;
use crate::cut::placed_path;
use crate::family::given;
use crate::fields;
use crate::height::{Upright, foot, risen, up};
use crate::layers;
use crate::loft;
use crate::refs::TOL;
use crate::roof;
use crate::solids::{self, places::framed};
use crate::steps::{Found, Heard, Steps, Takes, drawn, hand, shown, unused};
use crate::tool::add_in;
use ludwig_book::about::{About, Role};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::hit::innermost;
use ludwig_book::json::{self, Fields, FromJson, Value};
use ludwig_book::layer::{Ink, Kind};
use ludwig_book::loft::Top;
use ludwig_book::model::{Body, Book, Definition, How, Item, ItemId, Part, Path, Sheet, SheetId};
use ludwig_book::paint::{Geom, Part as Drawn};
use ludwig_book::placed;
use ludwig_book::places::{Places, Pose};
use ludwig_book::refs::CurveRef;
use ludwig_book::section;
use ludwig_book::{Point3, Vec3};
use ludwig_ops::table::ludwig;
use ludwig_plane::nest::{Lies, Outline, outermost};
use ludwig_plane::path::Path as Laid;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Field};
use ludwig_sketchbook::tool::talk::{Number, Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Edge, GUIDE, InSpace, Outcome, Tool};
use std::borrow::Cow;
use std::mem::discriminant;

pub(crate) const DEPTH: Field = (
    "depth",
    r#"{"type":"number","exclusiveMinimum":0,"description":"In mm.","for":{"extrude":"How far the solid goes from the figure's plane.","site":"How far down it goes: ground under its lowest place, water under its level."}}"#,
);

pub(crate) const COMMAND: Command = Command::new(
    "Makes a solid of a closed path, by a height.",
    Entry::tool(&ludwig::EXTRUDE, tool, Call::new(call, r#"{"outline":"room","depth":90}"#)),
    &[
        fields::OUTLINE,
        DEPTH,
        fields::HOLES,
        fields::NAME,
        fields::ORIGINS,
        fields::SHIFTS,
        fields::PART,
        fields::LAYER,
    ],
);

const NOT_A_FIGURE: &str = "a part is made from a figure, a sheet drawn in model mm, and this sheet is none: name a figure's, or make one first with `new_figure`";
const NO_DEPTH: &str = "that is no depth: type a number above zero";
pub(crate) const NONE_CLOSED: &str = "nothing that was selected is a closed path: pick one";
pub(crate) const NOT_CLOSED: &str = "pick a closed path, the outline of the part";

/// The active sheet, when it is a figure, and the plane that heights over it are measured from: what is new lies on it.
pub(crate) fn figure<'a>(cx: &Cx<'a>) -> Result<(&'a Sheet, Frame), &'static str> {
    let sheet = cx.book.sheet(cx.sheet).filter(|s| placed::is_figure(s)).ok_or(NOT_A_FIGURE)?;
    Ok((sheet, section::zero(sheet).ok_or(NOT_A_FIGURE)?))
}

/// A drafted path, where it lies.
pub(crate) fn laid(item: &Item) -> Option<Laid> {
    let Body::Path(Path { path, .. }) = &item.body else { return None };
    if item.place.is_identity() { Some(path.clone()) } else { placed_path(item, path).ok() }
}

/// The same of a closed one that is there.
pub(crate) fn closed(item: &Item) -> Option<Laid> {
    laid(item).filter(|path| !item.meta.deleted && path.closed())
}

/// What else lies on the plane of an outline.
fn beside<'a>(figure: &'a Sheet, outline: &str) -> impl Iterator<Item = &'a Item> {
    let plane = |item: &Item| section::plane_of(figure, item);
    let of = figure.item(&ItemId(outline.into())).and_then(plane);
    figure.own().filter(move |i| i.meta.id != outline && plane(i) == of)
}

/// The closed paths that lie wholly in the outline, clear of it and on its plane, and in no other of them, in the order of the sheet.
pub(crate) fn holes(figure: &Sheet, outline: &str, around: &Laid) -> Vec<ItemId> {
    let of = |path: &Laid| Outline::of(path.curves(), TOL);
    let Some(around) = of(around) else { return Vec::new() };
    let inside: Vec<(&Item, Outline)> = beside(figure, outline)
        .filter_map(|i| Some((i, of(&closed(i)?)?)))
        .filter(|(_, o)| o.lies(&around, TOL) == Lies::In { touching: false })
        .collect();
    let outlines: Vec<&Outline> = inside.iter().map(|(_, o)| o).collect();
    let clear = |i: &usize| outermost(&outlines, *i, TOL);
    (0..inside.len()).filter(clear).map(|i| ItemId(inside[i].0.meta.id.clone())).collect()
}

/// The closed paths in an outline that a solid of it has as holes, and the solids whose outlines are none of them: what stands in many
/// places would be cut out where it stands first and nowhere else. `remade` is the solid that gets this outline itself.
fn parted<'a>(
    book: &'a Book,
    figure: &Sheet,
    outline: &ItemId,
    around: &Laid,
    remade: Option<&Part>,
) -> (Vec<ItemId>, Vec<&'a Part>) {
    let many = |p: &&Part| p.def.places.len() > 1 && remade.is_none_or(|own| own.meta.id != p.meta.id);
    let (mut hollows, mut left) = (Vec::new(), Vec::new());
    for id in holes(figure, &outline.0, around) {
        match standing(book, &figure.id(), &id).into_iter().find(many) {
            Some(part) => left.push(part),
            None => hollows.push(id),
        }
    }
    (hollows, left)
}

/// The same paths, of a new solid.
pub(crate) fn hollows(book: &Book, figure: &Sheet, outline: &ItemId, around: &Laid) -> Vec<ItemId> {
    parted(book, figure, outline, around, None).0
}

/// The closed paths in the outline that touch it: they look like holes, and are none.
fn touching(figure: &Sheet, outline: &str, around: &Laid) -> Vec<String> {
    let of = |path: &Laid| Outline::of(path.curves(), TOL);
    let Some(around) = of(around) else { return Vec::new() };
    let on = |i: &&Item| {
        let lies = || Some(of(&closed(i)?)?.lies(&around, TOL));
        matches!(lies(), Some(Lies::In { touching: true }))
    };
    beside(figure, outline).filter(on).map(|i| i.meta.id.clone()).collect()
}

/// The closed paths among these that make something: one that is a hole of another is not one more, and one in that hole is.
pub(crate) fn outlines(cx: &Cx, items: &[ItemId]) -> Vec<ItemId> {
    let Some(sheet) = cx.active() else { return Vec::new() };
    let all: Vec<(&ItemId, Vec<ItemId>)> =
        items.iter().filter_map(|id| Some((id, holes(sheet, &id.0, &closed(sheet.item(id)?)?)))).collect();
    let deep = |id: &ItemId| {
        let up = |id: &ItemId| all.iter().find(|(_, holes)| holes.contains(id)).map(|(around, _)| *around);
        std::iter::successors(up(id), |id| up(id)).count()
    };
    all.iter().filter(|(id, _)| deep(id) % 2 == 0).map(|(id, _)| (*id).clone()).collect()
}

/// The plane that a solid of this outline stands on. What is not drawn yet is on the figure's.
pub(crate) fn under((sheet, frame): (&Sheet, Frame), outline: &ItemId, how: &How) -> Frame {
    sheet.item(how.stands_on(outline)).and_then(|item| section::plane_of(sheet, item)).unwrap_or(frame)
}

/// The part a region of the figure makes, standing where that lies, under the next name.
pub(crate) fn part(
    cx: &Cx,
    (sheet, frame): (&Sheet, Frame),
    outline: ItemId,
    holes: Vec<ItemId>,
    how: How,
) -> Definition {
    Definition {
        name: format!("Part {}", cx.book.parts.len() + 1),
        places: vec![under((sheet, frame), &outline, &how)].into(),
        of: sheet.id(),
        about: sheet.item(&outline).map(|i| about(cx, i, &how)).unwrap_or_default(),
        outline,
        holes,
        how,
        with: Vec::new(),
        finish: Default::default(),
        halves: Vec::new(),
    }
}

/// Where a place of the figure is in the model, so high over it; and where the drawing shows one of the model.
pub(crate) fn stood(figure: Frame, at: Point2, high: f64) -> Point3 {
    let Frame::Plane { origin, u, v } = figure else { return Point3::ORIGIN };
    origin + u * at.x + v * at.y + u.cross(v) * high
}

pub(crate) fn seen_on(figure: Frame, at: Point3) -> Option<Point2> {
    let Frame::Plane { origin, u, v } = figure else { return None };
    Some(Point2::new((at - origin).dot(u), (at - origin).dot(v)))
}

/// A new line of the figure and the solid of it, so deep: how high over the figure's plane the line lies, and where the solid goes up
/// from. The last edit lays the line there ([`lifted`]).
pub(crate) fn raised(
    cx: &mut Cx,
    ink: Ink,
    path: Laid,
    [lies, foot]: [f64; 2],
    depth: f64,
) -> Result<(Edit, Definition, Option<Edit>), &'static str> {
    let (sheet, frame) = figure(cx)?;
    let Frame::Plane { origin, u, v } = frame else { return Err(NO_FIGURE) };
    let stands = Frame::Plane { origin: origin + u.cross(v) * foot, u, v };
    stands.check()?;
    let nib = cx.nib();
    let line = add_in(cx, ink, nib, path);
    let Edit::Add { id, .. } = &line else { return Err(NOT_CLOSED) };
    let lift = lifted(sheet, id, lies);
    let def =
        Definition { places: vec![stands].into(), ..part(cx, (sheet, frame), id.clone(), vec![], How::Depth(depth)) };
    Ok((line, def, lift))
}

/// Lays a new line of a solid so high over the drawing. It comes after the solid, for a line that was changed is not known as the solid's own.
pub(crate) fn lifted(sheet: &Sheet, line: &ItemId, high: f64) -> Option<Edit> {
    (high != 0.0).then(|| Edit::Lift { sheet: sheet.id(), id: line.clone(), high: Some(high) })
}

/// `a hole where Column stands`: a hole is called by the part that stands on the same path. None for holes without a name.
fn pierced(cx: &Cx, def: &Definition) -> Option<String> {
    let stands = |hole: &ItemId| Some(standing(cx.book, &def.of, hole).first()?.def.name.as_str());
    let (one, at) = stood_on(&def.holes.iter().filter_map(stands).collect::<Vec<_>>())?;
    Some(if one { format!("a hole {at}") } else { format!("holes {at}") })
}

/// `no hole where Column stands, for it has 3 places and one outline`: what [`parted`] left out.
fn spared(left: &[&Part]) -> Option<String> {
    let (_, at) = stood_on(&left.iter().map(|p| p.def.name.as_str()).collect::<Vec<_>>())?;
    Some(match left {
        [one] => format!("no hole {at}, for it has {} places and one outline", one.def.places.len()),
        _ => format!("no holes {at}, for each has many places and one outline"),
    })
}

/// `where Column stands`, and whether it is one.
fn stood_on(names: &[&str]) -> Option<(bool, String)> {
    match names {
        [] => None,
        [one] => Some((true, format!("where {one} stands"))),
        [more @ .., last] => Some((false, format!("where {} and {last} stand", more.join(", ")))),
    }
}

/// The part made by hand, and the words for it: it shows in 3D and not on the drawing in hand.
pub(crate) fn made(cx: &mut Cx, def: Definition) -> Outcome {
    let left = || {
        let figure = cx.book.sheet(&def.of).filter(|_| holed(&def.how))?;
        spared(&parted(cx.book, figure, &def.outline, &closed(figure.item(&def.outline)?)?, None).1)
    };
    let with: String = pierced(cx, &def).into_iter().chain(left()).map(|holes| format!(", with {holes}")).collect();
    let said = format!("{} is made{with}: {IN_3D}", def.name);
    Outcome::commit(edit(cx, def)).saying(said)
}

/// The solids made of an outline.
fn standing<'a>(book: &'a Book, sheet: &SheetId, outline: &ItemId) -> Vec<&'a Part> {
    let of = |p: &&Part| !p.meta.deleted && p.def.of == *sheet && p.def.outline == *outline;
    book.parts.iter().filter(of).collect()
}

/// The one solid made of an outline that a depth, another angle or another path changes, as it was made so before; none where
/// several are, for the hand names none.
fn changes<'a>(book: &'a Book, sheet: &SheetId, outline: &ItemId, how: &How) -> Option<&'a Part> {
    let all = standing(book, sheet, outline);
    let [part] = all[..] else { return None };
    (discriminant(&part.def.how) == discriminant(how)).then_some(part)
}

/// How high over the figure in hand the solid of this outline stands that a command which makes one so would change; a new one
/// stands on what it is made of.
pub(crate) fn level(cx: &Cx, outline: &ItemId, how: &How) -> f64 {
    let stands = || {
        let (sheet, frame) = figure(cx).ok()?;
        let new = || Pose::from(&under((sheet, frame), outline, how));
        let pose = match changes(cx.book, cx.sheet, outline, how) {
            Some(part) => part.def.places.iter().next()?.pose,
            None => new(),
        };
        frame.over(pose.axes()?.0)
    };
    stands().unwrap_or_default()
}

/// The upright on the first corner of the first of these outlines, from where the solid made of it stands.
pub(crate) fn corner(cx: &Cx, outlines: &[ItemId], how: &How) -> Option<Upright> {
    let outline = outlines.first()?;
    Some((closed(cx.active()?.item(outline)?)?.start(), level(cx, outline, how)))
}

/// How the one solid of an outline is made that a command which makes one so would change.
pub(crate) fn made_so<'a>(cx: &Cx<'a>, outline: &ItemId, how: &How) -> Option<&'a How> {
    changes(cx.book, cx.sheet, outline, how).map(|part| &part.def.how)
}

/// The closed paths in this one that would be its holes.
pub(crate) fn holes_in(book: &Book, sheet: &Sheet, outline: &ItemId) -> Option<Vec<ItemId>> {
    Some(hollows(book, sheet, outline, &closed(sheet.item(outline)?)?))
}

/// Which command changes a solid made so.
pub(crate) fn changed_by(how: &How) -> &'static str {
    match how {
        How::Depth(_) => "it goes by a depth: `extrude` changes it",
        How::Turn(_) => "it is turned about a line: `revolve` changes it",
        How::Along(_) => "it is carried along a path: `sweep` changes it",
        How::Loft(_) => "it goes up to another shape: `loft` changes it",
        How::Pipe(pipe) if pipe.coiled().is_some() => "it winds round a line: `helix` changes it",
        How::Pipe(_) => "it goes from point to point in space: `bar` makes it anew",
        How::Roof(_) => "it is a roof: `roof` changes it",
        How::Ground(_) => "it is ground between heights: `site` changes it",
    }
}

/// Whether a solid made so can have holes: what ends in another outline or a point has none.
fn holed(how: &How) -> bool {
    !matches!(how, How::Ground(_)) && !matches!(how, How::Loft(loft) if !matches!(loft.top, Top::Lean(_)))
}

/// One part of each of these outlines, as `how` says for it. The one solid that an outline has already is changed.
pub(crate) fn made_of(
    cx: &mut Cx,
    outlines: &[ItemId],
    how: impl Fn(&Laid) -> Result<How, &'static str>,
) -> Result<Outcome, Cow<'static, str>> {
    let (sheet, frame) = figure(cx)?;
    let (mut defs, mut changed) = (Vec::with_capacity(outlines.len()), Vec::new());
    for outline in outlines {
        let around = sheet.item(outline).and_then(closed).ok_or(NOT_CLOSED)?;
        let mut how = how(&around)?;
        if let Some(part) = changes(cx.book, cx.sheet, outline, &how) {
            let holes = match (holed(&how), holed(&part.def.how)) {
                (false, _) => Vec::new(),
                (true, true) => part.def.holes.clone(),
                (true, false) => hollows(cx.book, sheet, outline, &around),
            };
            loft::fits(sheet, &around, &holes, &how)?;
            roof::fits(sheet, outline, &holes, &mut how)?;
            changed.push(Edit::SetPart { id: part.id(), def: Definition { how, holes, ..part.def.clone() } });
            continue;
        }
        let holes = if holed(&how) { hollows(cx.book, sheet, outline, &around) } else { Vec::new() };
        loft::fits(sheet, &around, &holes, &how)?;
        roof::fits(sheet, outline, &holes, &mut how)?;
        let mut def = part(cx, (sheet, frame), outline.clone(), holes, how);
        def.name = format!("Part {}", cx.book.parts.len() + defs.len() + 1);
        defs.push(def);
    }
    let said = match (&defs[..], &changed[..]) {
        ([_], []) => return Ok(defs.pop().map_or_else(Outcome::default, |def| made(cx, def))),
        ([], []) => return Ok(Outcome::default()),
        ([], [Edit::SetPart { def, .. }]) => format!("{} is changed: {IN_3D}", def.name),
        ([], _) => format!("{} parts are changed: they show in 3D", changed.len()),
        (_, []) => format!("{} parts are made: they show in 3D", defs.len()),
        _ => format!("{} parts are made and {} changed: they show in 3D", defs.len(), changed.len()),
    };
    changed.extend(defs.into_iter().flat_map(|def| edit(cx, def)));
    Ok(Outcome::commit(changed).saying(said))
}

pub(crate) const IN_3D: &str = "it shows in 3D";

pub(crate) fn edit(cx: &mut Cx, def: Definition) -> Vec<Edit> {
    vec![Edit::AddPart { id: cx.ids.part(cx.book), def }]
}

/// What the layer of its outline says a part is; a roof says it itself.
fn about(cx: &Cx, outline: &Item, how: &How) -> About {
    let role = cx.book.layer_of(outline).and_then(|l| l.def.kind).and_then(|kind| match kind {
        Kind::Wall => Some(Role::Wall),
        Kind::Door => Some(Role::Door),
        Kind::Window => Some(Role::Window),
        Kind::Stair => Some(Role::Stair),
        Kind::Furniture => Some(Role::Furniture),
        _ => None,
    });
    let role = role.or(match how {
        How::Roof(_) => Some(Role::Roof),
        How::Ground(_) => Some(Role::Ground),
        _ => None,
    });
    About { role, ..About::default() }
}

/// `{"outline": item id, "depth": mm}` on a figure: the part, its holes the closed paths in the outline, standing where
/// the figure lies. `"holes": [item id, ...]` names them instead, `"name"` is its name, and `"origins": [[x, y, z], ...]`
/// stands one occurrence for each point, the figure's origin there and its plane parallel, or for each place as `inspect` tells it,
/// `{"origin", "u", "v", "mirrored"}`, turned as that is; `"shifts": [[x, y], [x, y, out], ...]`
/// says the same from where the outline is drawn, in the drawing's own directions. With `"part": id` that solid is
/// changed: what is named is new, all else of it stays. Its `origins` are then all its places ([`Places::stood`]).
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    called(args, cx, |fields, _, _, was| {
        let was = match was {
            Some(How::Depth(depth)) => Some(*depth),
            Some(how) => return Err(changed_by(how).into()),
            None => None,
        };
        let depth = match (fields.opt::<f64>("depth").map_err(|e| e.to_string())?, was) {
            (None, Some(was)) => return Ok(How::Depth(was)),
            (said, _) => said.ok_or("say how deep it is: `depth`")?,
        };
        if depth.is_finite() && depth > 0.0 {
            Ok(How::Depth(depth))
        } else {
            Err("`depth` is a number above zero".into())
        }
    })
}

/// Where a call stands a solid.
enum Stands {
    /// Each figure's origin in the model; it is turned as it was.
    At(Vec<Point3>),
    /// How each is turned too.
    As(Vec<Pose>),
}

/// One of `shifts`, along the directions of the drawing on `frame`: `[x, y]`, `[x, y, out]`, or `{"at", "u", "v", "mirrored"}`.
fn shifted(frame: Frame, by: &Value) -> Result<Pose, String> {
    const SHIFTS: &str = "one of `shifts` is [x, y], [x, y, out] or {at, u, v}";
    let read = |v: &Value| match Vec::<f64>::read(v).ok().as_deref() {
        Some([x, y]) => Ok([*x, *y, 0.0]),
        Some([x, y, out]) => Ok([*x, *y, *out]),
        _ => Err(SHIFTS.to_owned()),
    };
    if by.as_array().is_some() {
        let [x, y, out] = read(by)?;
        return Ok(Pose::from(&moved(frame, stood(frame, Point2::new(x, y), out))));
    }
    let f = Fields::of(by).map_err(|_| SHIFTS)?;
    let place = |key: &str| read(f.need(key).map_err(|e| e.to_string())?);
    let along = |key: &str| {
        place(key).map(|[x, y, out]| stood(frame, Point2::new(x, y), out) - stood(frame, Point2::ORIGIN, 0.0))
    };
    let [x, y, out] = place("at")?;
    let frame = Frame::Plane { origin: stood(frame, Point2::new(x, y), out), u: along("u")?, v: along("v")? };
    frame.check()?;
    Ok(Pose { frame, mirrored: f.or("mirrored", false).map_err(|e| e.to_string())? })
}

/// One of `origins`: a place as `inspect` tells it, or its origin alone, parallel to the drawing.
fn told(frame: Frame, place: &Value) -> Result<Pose, String> {
    let read = |e: ludwig_book::json::Error| e.to_string();
    if place.as_array().is_some() {
        return Ok(Pose::from(&moved(frame, Point3::read(place).map_err(read)?)));
    }
    let f = Fields::of(place).map_err(read)?;
    // One that lies level is told by its origin alone.
    let (u, v) =
        (f.or("u", Vec3::new(1.0, 0.0, 0.0)).map_err(read)?, f.or("v", Vec3::new(0.0, 1.0, 0.0)).map_err(read)?);
    let frame = Frame::Plane { origin: f.req("origin").map_err(read)?, u, v };
    frame.check()?;
    Ok(Pose { frame, mirrored: f.or("mirrored", false).map_err(read)? })
}

/// Where a call stands the solid: each figure's origin in the model, as it is said or as far from the one of `sheet`.
fn places(fields: &Fields, sheet: &Sheet) -> Result<Option<Stands>, String> {
    let origins = fields.opt::<Vec<Value>>("origins").map_err(|e| e.to_string())?;
    let all = match (origins, fields.opt::<Vec<Value>>("shifts").map_err(|e| e.to_string())?) {
        (Some(_), Some(_)) => return Err("`origins` and `shifts` both say where it stands: give one of them".into()),
        (None, None) => return Ok(None),
        (origins, shifts) => {
            let frame = section::zero(sheet).ok_or(NOT_A_FIGURE)?;
            let one = if origins.is_some() { told } else { shifted };
            let said = origins.or(shifts).unwrap_or_default();
            let poses = said.iter().map(|place| one(frame, place)).collect::<Result<Vec<_>, _>>()?;
            let at = |pose: &Pose| pose.axes().map(|(at, ..)| at);
            match poses.iter().map(at).collect() {
                Some(all) if said.iter().all(|place| place.as_array().is_some()) => Stands::At(all),
                _ => Stands::As(poses),
            }
        }
    };
    if matches!(&all, Stands::At(all) if all.is_empty()) {
        return Err("a solid stands in one place at least; `delete_solid` takes it away".into());
    }
    Ok(Some(all))
}

/// The part a call names, made or changed as `how` reads from its fields, the figure, the outline and how it was made.
pub(crate) fn called(
    args: &Value,
    cx: &mut Cx,
    how: impl FnOnce(&Fields, &Sheet, &Laid, Option<&How>) -> Result<How, String>,
) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let read = |e: ludwig_book::json::Error| e.to_string();
    let named = fields.opt::<Vec<String>>("holes").map_err(read)?;
    let named = named.map(|ids| ids.into_iter().map(ItemId).collect::<Vec<_>>());
    let name = fields.opt::<String>("name").map_err(read)?;
    let layer = given::<String>(&fields, "layer").map_err(read)?;
    let was = match fields.opt::<String>("part").map_err(read)? {
        Some(id) => Some(crate::combine::part(cx, &id)?),
        None => None,
    };
    if was.is_some() && name.is_some() {
        return Err("with `part` a solid is changed, and `describe` names it".into());
    }
    let (sheet, frame) = match was {
        Some(part) => (cx.book.sheet(&part.def.of).ok_or(NOT_A_FIGURE)?, None),
        None => figure(cx).map(|(sheet, frame)| (sheet, Some(frame)))?,
    };
    let stands = places(&fields, sheet)?;
    let outline = fields.opt::<String>("outline").map_err(read)?.map(ItemId);
    let outline = outline.or_else(|| was.map(|part| part.def.outline.clone())).ok_or("name the `outline`")?;
    let around = sheet.item(&outline).and_then(closed).ok_or_else(|| {
        let on = if sheet.id() == *cx.sheet { "here" } else { "of the solid's own drawing, " };
        format!("{} is no closed path {on}{}", outline.0, if on == "here" { "" } else { &sheet.head.name })
    })?;
    let mut how = how(&fields, sheet, &around, was.map(|part| &part.def.how))?;
    let holes = match (named, was) {
        (Some(holes), _) => holes,
        _ if !holed(&how) => Vec::new(),
        (None, Some(part)) if part.def.outline == outline && holed(&part.def.how) => part.def.holes.clone(),
        _ => {
            let touching = touching(sheet, &outline.0, &around);
            if !touching.is_empty() {
                let ids = touching.join(", ");
                cx.notes.push(format!("no hole is made of {ids}: a closed line that touches the outline is none"));
            }
            let (hollows, left) = parted(cx.book, sheet, &outline, &around, was);
            cx.notes.extend(spared(&left));
            hollows
        }
    };
    loft::fits(sheet, &around, &holes, &how)?;
    if roof::fits(sheet, &outline, &holes, &mut how)? && args.get("slopes").is_some() {
        return Err(roof::GONE.into());
    }
    let mut def = match (was, frame) {
        (Some(part), _) => {
            let places = match stands {
                None => part.def.places.clone(),
                Some(Stands::At(all)) => part.def.places.stood(&all).ok_or(NOT_A_FIGURE)?,
                Some(Stands::As(all)) => part.def.places.posed(&all).ok_or(NOT_A_FIGURE)?,
            };
            Definition { outline, holes, how, places, ..part.def.clone() }
        }
        (None, Some(frame)) => {
            for other in standing(cx.book, cx.sheet, &outline) {
                let (name, id) = (&other.def.name, &other.meta.id);
                cx.notes.push(format!("{name} is made of that outline too: `part` {id} changes it"));
            }
            let mut def = part(cx, (sheet, frame), outline, holes, how);
            def.name = name.unwrap_or(def.name);
            match stands {
                None => {}
                Some(Stands::At(all)) => def.places = all.into_iter().map(|p| moved(frame, p)).collect(),
                Some(Stands::As(all)) => {
                    def.places = Places::default();
                    all.into_iter().for_each(|pose| _ = def.places.put(pose));
                }
            }
            def
        }
        (None, None) => return Err(NOT_A_FIGURE.into()),
    };
    let mut edits = Vec::new();
    if let Some(name) = layer {
        let role = def.role();
        def.about.lay(name.map(|name| layers::to_draw_on(cx, &name, role, &mut edits)).transpose()?);
    }
    if let Some(holes) = pierced(cx, &def) {
        cx.notes.push(holes);
    }
    match was {
        Some(part) if part.def == def => {
            Err("nothing of it changes: say its new `depth`, `outline`, `holes`, `origins` or `layer`".into())
        }
        Some(part) => {
            // As the call says it: with the lines taken along, the same call once more would move it again.
            edits.extend(solids::tools_along(cx, part, &def).map_err(|fault| fault.words())?);
            edits.push(Edit::SetPart { id: part.id(), def });
            Ok(edits)
        }
        None => {
            edits.extend(edit(cx, def));
            Ok(edits)
        }
    }
}

/// The plane parallel to the figure's, its origin at `origin`.
fn moved(frame: Frame, origin: Point3) -> Frame {
    match frame {
        Frame::Plane { u, v, .. } => Frame::Plane { origin, u, v },
        camera => camera,
    }
}

/// What a tool that makes a part says on a sheet that is no figure.
pub(crate) const NO_FIGURE: &str =
    "A part is made from a figure: open one in the sheets, or make one there with New figure";

pub(crate) fn on_figure(at: &Where) -> bool {
    at.book.sheet(at.sheet).is_some_and(ludwig_book::placed::is_figure)
}

pub(crate) fn tool() -> Box<dyn Tool> {
    hand(Extrude { of: Vec::new(), from: None, corner: None, depth: None, pulled: None })
}

/// The outline and its depth, in either order: a pick makes the part at once when the depth is typed before it. Else the
/// outline is held, and the depth is typed, or is how far the pointer is from where the outline was picked. Of outlines that
/// were selected before, that is first a place and then another; in 3D it goes up from their corner at once.
struct Extrude {
    of: Vec<ItemId>,
    from: Option<Upright>,
    corner: Option<Upright>,
    depth: Option<f64>,
    pulled: Option<f64>,
}

/// The outline and the holes it would have, or why it is none.
pub(crate) fn rings(outline: &ItemId, cx: &Cx) -> Result<Vec<Drawn>, &'static str> {
    let (sheet, _) = figure(cx)?;
    let around = sheet.item(outline).and_then(closed).ok_or(NOT_CLOSED)?;
    let holes = hollows(cx.book, sheet, outline, &around);
    Ok(holes.iter().filter_map(|id| closed(sheet.item(id)?)).chain([around]).map(|path| drawn(cx, path)).collect())
}

/// The step that picks the outline a solid is made of: it shows its rings, and `taken` keeps it, or makes the solid at once.
pub(crate) fn first_outline(
    cx: &mut Cx,
    (curve, at): (Result<CurveRef, &'static str>, Point2),
    take: bool,
    taken: impl FnOnce(ItemId, &mut Cx) -> Option<Outcome>,
) -> Outcome {
    match outline_at(cx, curve, at).and_then(|id| Ok((rings(&id, cx)?, id))) {
        Err(why) if take => Outcome::refusal(why),
        Err(_) => Outcome::clear(),
        Ok((rings, outline)) => {
            let made = if take { taken(outline, cx) } else { None };
            made.unwrap_or_else(|| shown(None, rings))
        }
    }
}

/// The outline that a place says: the closed path it is on, else the innermost one round it. At a corner two spans of one path
/// are as near, and it is that path; where two paths run together, the one that `at` lies in.
pub(crate) fn outline_at(cx: &Cx, on: Result<CurveRef, &'static str>, at: Point2) -> Result<ItemId, &'static str> {
    let (sheet, _) = figure(cx)?;
    let is_closed = |id: &ItemId| sheet.item(id).and_then(closed).is_some();
    let why = match on {
        Ok(key) if is_closed(&key.item) => return Ok(key.item),
        Ok(_) => NOT_CLOSED,
        Err(why) => why,
    };
    let curves = crate::refs::curves(cx);
    let (mut least, mut near) = (cx.aperture(), None);
    for (i, curve) in curves.iter() {
        let far = curve.nearest(at).map_or(f64::INFINITY, |(_, on)| on.distance(at));
        let Some(key) = curves.key(i).filter(|key| far <= least + TOL.mm() && is_closed(&key.item)) else { continue };
        near = match near {
            Some(Some(was)) if far >= least - TOL.mm() && was != &key.item => Some(None),
            Some(None) if far >= least - TOL.mm() => Some(None),
            _ => Some(Some(&key.item)),
        };
        least = least.min(far);
    }
    if let Some(Some(id)) = near {
        return Ok(id.clone());
    }
    around(cx, sheet, at).ok_or(why)
}

/// The innermost closed path round a place; of one in 3D only what lies as high.
pub(crate) fn around(cx: &Cx, sheet: &Sheet, at: Point2) -> Option<ItemId> {
    let reached =
        sheet.live().filter(|item| !cx.book.passes(sheet.head.left_out(), item) && section::lies(sheet, item, cx.high));
    innermost(reached, at).filter(|item| closed(item).is_some()).map(|item| ItemId(item.meta.id.clone()))
}

impl Extrude {
    /// A part of each outline held.
    fn make(&mut self, depth: f64, cx: &mut Cx) -> Outcome {
        let of = std::mem::take(&mut self.of);
        (self.from, self.corner, self.pulled) = (None, None, None);
        made_of(cx, &of, |_| Ok(How::Depth(depth))).unwrap_or_else(Outcome::refusal)
    }

    fn show(&self, way: Option<Drawn>, cx: &Cx) -> Outcome {
        let rings: Result<Vec<_>, _> = self.of.iter().map(|outline| rings(outline, cx)).collect();
        let Ok(rings) = rings else { return Outcome::clear() };
        let depth = self.depth.or(self.pulled);
        let edges = self.of.iter().flat_map(|outline| self.edges(outline, depth.unwrap_or_default(), cx)).collect();
        shown(way, rings.into_iter().flatten()).in_space(InSpace { edges, ..up(self.upright(), depth, cx) })
    }

    /// The edges in the model of what [`made_of`] makes of this outline, in each place where that stands.
    fn edges(&self, outline: &ItemId, depth: f64, cx: &Cx) -> Vec<Edge> {
        let how = How::Depth(depth);
        let all = || {
            let (sheet, frame) = figure(cx).ok()?;
            let ring = |id: &ItemId| closed(sheet.item(id)?);
            let around = ring(outline)?;
            let (holes, poses) = match changes(cx.book, cx.sheet, outline, &how) {
                Some(part) => (part.def.holes.clone(), part.def.places.iter().map(|at| at.pose).collect()),
                None => {
                    (hollows(cx.book, sheet, outline, &around), vec![Pose::from(&under((sheet, frame), outline, &how))])
                }
            };
            let rings: Vec<Laid> = holes.iter().filter_map(ring).chain([around]).collect();
            let axes = poses.into_iter().filter_map(Pose::axes);
            let mut all = Vec::new();
            for axes in axes {
                rings.iter().for_each(|ring| all.extend(framed(ring, &how, axes)));
            }
            all.retain(|[a, b]| a != b);
            Some(all)
        };
        all().unwrap_or_default()
    }
}

impl Steps for Extrude {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        if self.of.is_empty() { Takes::Outline } else { Takes::Side }
    }

    fn step(&mut self, Found { at, curve, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        if !self.of.is_empty() {
            let from = foot(self.from, self.corner, at, cx);
            self.pulled = from.and_then(|from| risen(from, at, cx));
            if take && let Some(depth) = self.depth.or(self.pulled) {
                return self.make(depth, cx);
            }
            if take {
                self.from.get_or_insert((at, self.corner.map_or(0.0, |corner| corner.1)));
            }
            // In 3D the line goes up, and is shown there.
            let way = self.from.filter(|(from, _)| *from != at).map(|(from, _)| {
                let geom = Geom::Lines { segs: vec![[from, at]], width: 1.5 * cx.units_per_px };
                Drawn { geom, colour: GUIDE }
            });
            return self.show(way, cx);
        }
        first_outline(cx, (curve, at), take, |outline, cx| {
            let level = level(cx, &outline, &How::Depth(0.0));
            (self.of, self.from) = (vec![outline], Some((at, level)));
            self.depth.map(|depth| self.make(depth, cx))
        })
    }

    fn given(&mut self, items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        self.of = if figure(cx).is_ok() { outlines(cx, &items) } else { Vec::new() };
        self.corner = corner(cx, &self.of, &How::Depth(0.0));
        if self.of.is_empty() { unused(&items, NONE_CLOSED) } else { self.show(None, cx) }
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        let depth = match act {
            Act::Text { text, .. } => json::from_str::<f64>(text).ok(),
            Act::Measure(n) => Some(*n),
            _ => return Heard::Not,
        };
        self.depth = depth.filter(|n| n.is_finite() && *n > 0.0);
        match (act, self.depth) {
            (Act::Measure(_), None) => Heard::Done(Outcome::refusal(NO_DEPTH)),
            (Act::Measure(_), Some(depth)) if !self.of.is_empty() => Heard::Done(self.make(depth, cx)),
            _ => Heard::Again,
        }
    }

    fn enter(&mut self, cx: &mut Cx) -> Option<Outcome> {
        self.depth.filter(|_| !self.of.is_empty()).map(|depth| self.make(depth, cx))
    }

    fn forget(&mut self) {
        (self.of, self.from, self.corner, self.pulled) = (Vec::new(), None, None, None);
    }

    fn begun(&self) -> bool {
        !self.of.is_empty()
    }

    fn upright(&self) -> Option<Upright> {
        self.from.or(self.corner).filter(|_| self.begun())
    }

    /// The outline is pulled from where it is pressed.
    fn pressed(&self) -> bool {
        self.depth.is_none()
    }

    fn talk(&self, at: &Where) -> Talk {
        let wants = match (self.of.is_empty(), self.depth) {
            _ if !on_figure(at) => NO_FIGURE,
            (false, None) if self.of.iter().any(|o| changes(at.book, at.sheet, o, &How::Depth(0.0)).is_some()) => {
                if at.solids {
                    "It has a solid: type its new depth, or click how high · Enter changes it · Esc cancels"
                } else {
                    "It has a solid: type its new depth, or click from where and how far · Enter changes it · Esc cancels"
                }
            }
            (false, None) if at.solids => "Type the depth, or click how high · Enter makes it · Esc cancels",
            (false, None) if self.from.is_none() => {
                "Type the depth, or click from where and how far · Enter makes it · Esc cancels"
            }
            (false, _) => "Type its depth, or point how far and click · Enter makes it · Esc cancels",
            (true, Some(_)) => "Pick the outline",
            (true, None) => "Pick the outline, then its depth, or pull it from there",
        };
        let depth = Number::length(self.depth.or(self.pulled)).or_pointer();
        Talk::new(wants).step(Step::Own("Depth")).number(&["depth"], "Depth", depth)
    }
}
