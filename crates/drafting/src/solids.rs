//! Solids moved, turned and copied (PLAN OC10a): what Move, Rotate and Copy do with solids in place of items. The motion is one in
//! the plane of the figure in hand, and it takes a solid of any figure along that plane, as high over it as it stood. Only the
//! places of a solid change, never a line, and of a solid that stands in several places one can go alone (OC18). What a solid is made with goes along, so it stays the same solid. A line that is copied has
//! its solid copied too, made from the copied line (OC11d).

use crate::combine::live;
use crate::operator::{Operation, rotation};
use crate::refs::TOL;
use crate::{call, extrude};
use ludwig_book::edit::Edit;
use ludwig_book::extent;
use ludwig_book::frame::Frame;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::model::{Book, ItemId, Part, PartId, SheetId, With};
use ludwig_book::part::{Definition, How, WHOLE_TURN};
use ludwig_book::places::{PartPlace, PlaceId};
use ludwig_book::solids::said;
use ludwig_plane::path::Path;
use ludwig_plane::place::Motion;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::{Point2, Vec2, Vec3};

/// Why solids are not carried.
pub(crate) enum Fault {
    Figure(&'static str),
    Outside,
    /// The first shapes the second too, which stays.
    Shared(String, String),
}

impl Fault {
    /// For the hand, which picks what else it needs.
    pub(crate) fn short(&self) -> &'static str {
        match self {
            Fault::Figure(why) => why,
            Fault::Outside => "the solid cannot stand there",
            Fault::Shared(..) => "what it is made with shapes another solid too: pick that one with it",
        }
    }

    pub(crate) fn words(&self) -> String {
        match self {
            Fault::Shared(tool, other) => {
                format!("{tool} also shapes {other}: name {other} too, or {tool} itself to take it out of both")
            }
            _ => self.short().into(),
        }
    }
}

/// A solid that a command takes, at one of its places or, without one, at all of them.
pub(crate) type Taken<'a> = (&'a Part, Option<PlaceId>);

/// The place picked, where the solid stands in others too.
pub(crate) fn one_of(part: &Part, place: Option<PlaceId>) -> Option<PlaceId> {
    place.filter(|id| part.def.places.len() > 1 && part.def.places.find(*id).is_some())
}

/// The `place` that a call names of the one solid it names.
pub(crate) fn placed(f: &Fields, parts: &[&Part]) -> Result<Option<PlaceId>, String> {
    let Some(place) = f.opt("place").map_err(|e| e.to_string())? else { return Ok(None) };
    let [part] = parts else { return Err("`place` is of one solid: name that one alone".into()) };
    if part.def.places.find(place).is_none() {
        return Err(no_place(part, place));
    }
    Ok(one_of(part, Some(place)))
}

pub(crate) fn no_place(part: &Part, place: PlaceId) -> String {
    let all: Vec<String> = part.def.places.iter().map(|p| p.id.0.to_string()).collect();
    format!("{} has no place {}; its places: {}", part.def.name, place.0, all.join(", "))
}

/// The solids made from these items of the sheet.
pub(crate) fn of<'a>(book: &'a Book, sheet: &SheetId, items: &[ItemId]) -> Vec<&'a Part> {
    let of = |p: &&Part| !p.meta.deleted && p.def.of == *sheet && items.contains(&p.def.outline);
    book.parts.iter().filter(of).collect()
}

/// The places that are taken.
fn places<'a>((part, only): Taken<'a>) -> impl Iterator<Item = &'a PartPlace> {
    part.def.places.iter().filter(move |p| only.is_none_or(|id| id == p.id))
}

/// The outlines of a solid where it stands, as they are seen on the figure in hand: of those places that lie level with it.
pub(crate) fn outlines(cx: &Cx, (part, only): Taken) -> Vec<Path> {
    let seen = || {
        let (_, figure) = extrude::figure(cx).ok()?;
        let path = extrude::closed(cx.book.sheet(&part.def.of)?.item(&part.def.outline)?)?;
        Some(places((part, only)).filter_map(|p| level(&p.frame, &figure)?.path(&path, TOL).ok()).collect())
    };
    seen().unwrap_or_default()
}

/// The motion in `figure`'s plane that lays what is drawn on it where `at` has it; `None` where the two are not level.
fn level(at: &Frame, figure: &Frame) -> Option<Motion> {
    let (Frame::Plane { origin, u, v }, Frame::Plane { origin: zero, u: x, v: y }) = (*at, *figure) else {
        return None;
    };
    if u.cross(v).dot(x.cross(y)) < 1.0 - LEVEL {
        return None;
    }
    let by = origin - zero;
    Motion::similar(u.dot(x), u.dot(y), Vec2::new(by.dot(x), by.dot(y))).ok()
}

/// How far from 1 the cosine between two planes may be that are level with one another.
const LEVEL: f64 = 1e-12;

/// The solids a call names, each once: by its id, or by a name, which is every one called so.
pub(crate) fn named<'a>(cx: &Cx<'a>, names: &[String]) -> Result<Vec<&'a Part>, String> {
    let mut all: Vec<&Part> = Vec::new();
    for name in names {
        let mut found: Vec<&Part> = live(cx).filter(|p| p.meta.id == *name).collect();
        if found.is_empty() {
            found = live(cx).filter(|p| p.def.name == *name).collect();
        }
        if found.is_empty() {
            let there = said(live(cx), true);
            return Err(format!("no solid {name}; there are {}", if there.is_empty() { "none" } else { &*there }));
        }
        for part in found {
            if all.iter().all(|p| p.meta.id != part.meta.id) {
                all.push(part);
            }
        }
    }
    if all.is_empty() { Err("name a solid in `parts`".into()) } else { Ok(all) }
}

/// The solids with all they are made with, each after what it is made with.
fn whole<'a>(cx: &Cx<'a>, parts: &[&'a Part]) -> Vec<&'a Part> {
    fn visit<'a>(cx: &Cx<'a>, part: &'a Part, seen: &mut Vec<&'a str>, all: &mut Vec<&'a Part>) {
        // Seen before it is done: two people's changes may have made a part with itself.
        if seen.contains(&&*part.meta.id) {
            return;
        }
        seen.push(&part.meta.id);
        for with in &part.def.with {
            if let Some(tool) = live(cx).find(|p| p.meta.id == with.part.0) {
                visit(cx, tool, seen, all);
            }
        }
        all.push(part);
    }
    let (mut seen, mut all) = (Vec::new(), Vec::new());
    for part in parts {
        visit(cx, part, &mut seen, &mut all);
    }
    all
}

/// `at` carried by a motion in `figure`'s plane, as high over that plane as it was.
pub(crate) fn carried(at: &Frame, figure: &Frame, by: &Motion) -> Option<Frame> {
    let (Frame::Plane { origin, u, v }, Frame::Plane { origin: zero, u: x, v: y }) = (*at, *figure) else {
        return None;
    };
    let (a, b, to) = by.as_similar()?;
    let step = x * to.x + y * to.y;
    if (a, b) == (1.0, 0.0) {
        return Some(Frame::Plane { origin: origin + step, u, v });
    }
    let turned = |w: Vec3| {
        let (c, s) = (w.dot(x), w.dot(y));
        w + x * (a * c - b * s - c) + y * (b * c + a * s - s)
    };
    Some(Frame::Plane { origin: zero + turned(origin - zero) + step, u: turned(u), v: turned(v) })
}

/// What goes with `parts`, for they are made with it: nothing that shapes a solid that stays.
fn with_tools<'a>(cx: &Cx<'a>, parts: &[&'a Part]) -> Result<Vec<&'a Part>, Fault> {
    let all = whole(cx, parts);
    let among = |all: &[&Part], id: &str| all.iter().any(|p| p.meta.id == id);
    for tool in all.iter().filter(|p| !among(parts, &p.meta.id)) {
        let mut others = live(cx).filter(|p| !among(&all, &p.meta.id));
        if let Some(other) = others.find(|p| p.def.with.iter().any(|w| w.part.0 == tool.meta.id)) {
            return Err(Fault::Shared(tool.def.name.clone(), other.def.name.clone()));
        }
    }
    Ok(all)
}

/// The edits that carry the solids through the motion, or that stand copies of them there. A copy of one place is one more place
/// of the same solid. What a solid is made with shapes it where its first place is, so it goes with that one alone.
pub(crate) fn carry(cx: &mut Cx, taken: &[Taken], by: &Motion, op: Operation) -> Result<Vec<Edit>, Fault> {
    let (_, figure) = extrude::figure(cx).map_err(Fault::Figure)?;
    let copy = op == Operation::Copy;
    let first = |part: &Part, id: PlaceId| !copy && part.def.places.first().is_some_and(|p| p.id == id);
    let parts: Vec<&Part> =
        taken.iter().filter(|(p, place)| place.is_none_or(|id| first(p, id))).map(|(p, _)| *p).collect();
    let mut all = if copy { whole(cx, &parts) } else { with_tools(cx, &parts)? };
    let mut edits = Vec::new();
    for (part, _) in taken.iter().filter(|(_, place)| place.is_some()) {
        if all.iter().any(|p| p.meta.id == part.meta.id) {
            continue;
        }
        if !copy {
            all.push(part);
            continue;
        }
        let mut def = part.def.clone();
        for id in taken.iter().filter(|(p, _)| p.meta.id == part.meta.id).filter_map(|(_, place)| *place) {
            let at = part.def.places.find(id).and_then(|p| carried(&p.frame, &figure, by)).ok_or(Fault::Outside)?;
            def.places.again(id, at);
        }
        if !edits.iter().any(|e| matches!(e, Edit::SetPart { id, .. } if id.0 == part.meta.id)) {
            edits.push(Edit::SetPart { id: part.id(), def });
        }
    }
    // What is taken at some of its places stays at the others.
    let goes = |part: &Part, at: &PartPlace| {
        let mut of = taken.iter().filter(|(p, _)| p.meta.id == part.meta.id).peekable();
        of.peek().is_none() || of.any(|(_, place)| place.is_none_or(|id| id == at.id))
    };
    let called = copy.then(|| copied(cx, &all));
    let mut ids: Vec<(PartId, PartId)> = Vec::new();
    for part in all {
        let mut def = part.def.clone();
        let to = |at: &PartPlace| if goes(part, at) { carried(&at.frame, &figure, by) } else { Some(at.frame) };
        def.places = def.places.carried(to).ok_or(Fault::Outside)?;
        let Some(called) = &called else {
            edits.push(Edit::SetPart { id: part.id(), def });
            continue;
        };
        edits.push(own(cx, part.id(), def, called, &mut ids));
    }
    let does = match op {
        Operation::Copy => "copies",
        Operation::Rotate => "turns",
        _ => "moves",
    };
    cx.notes.push(format!("{does} {}", told(taken)));
    Ok(edits)
}

/// How many solids are taken and what they are called, and of which only some places are.
fn told(taken: &[Taken]) -> String {
    let parts: Vec<&Part> = taken.iter().filter(|(_, place)| place.is_none()).map(|(p, _)| *p).collect();
    let mut all = Vec::new();
    if !parts.is_empty() {
        let many = if parts.len() == 1 { "1 solid".into() } else { format!("{} solids", parts.len()) };
        all.push(format!("{many}: {}", said(parts.into_iter(), false)));
    }
    for (part, _) in taken.iter().filter(|(_, place)| place.is_some()) {
        let n = taken.iter().filter(|(p, _)| p.meta.id == part.meta.id).count();
        let one = format!("{n} of the {} places of {}", part.def.places.len(), part.def.name);
        if !all.contains(&one) {
            all.push(one);
        }
    }
    all.join(", and ")
}

/// The edits that take one place of a solid away; it stands in others. What it is made with goes where the next one stands, if
/// that was the first.
pub(crate) fn take(cx: &mut Cx, part: &Part, place: PlaceId) -> Result<Vec<Edit>, Fault> {
    let mut def = part.def.clone();
    let gone = def.places.take(place).ok_or(Fault::Outside)?;
    let mut edits = Vec::new();
    if let (Some(was), Some(now)) = (part.def.places.first().filter(|p| p.id == place), def.places.first()) {
        let tools = with_tools(cx, &[part])?;
        for tool in tools.into_iter().filter(|p| p.meta.id != part.meta.id) {
            let mut def = tool.def.clone();
            def.places =
                def.places.carried(|at| along_with(&at.frame, &was.frame, &now.frame)).ok_or(Fault::Outside)?;
            edits.push(Edit::SetPart { id: tool.id(), def });
        }
    }
    cx.notes.push(format!("removes {}", told(&[(part, Some(gone.id))])));
    edits.push(Edit::SetPart { id: part.id(), def });
    Ok(edits)
}

/// `at` as it lies to `was`, but to `now`.
fn along_with(at: &Frame, was: &Frame, now: &Frame) -> Option<Frame> {
    let (Frame::Plane { origin, u, v }, Frame::Plane { origin: zero, u: x, v: y }) = (*at, *was) else {
        return None;
    };
    let Frame::Plane { origin: onto, u: to_x, v: to_y } = *now else { return None };
    let turned = |w: Vec3| to_x * w.dot(x) + to_y * w.dot(y) + to_x.cross(to_y) * w.dot(x.cross(y));
    Some(Frame::Plane { origin: onto + turned(origin - zero), u: turned(u), v: turned(v) })
}

/// Adds `def` as a copy of the part `was`: under a name of its own, and made with the copies of what that is made with.
fn own(cx: &mut Cx, was: PartId, mut def: Definition, called: &str, ids: &mut Vec<(PartId, PartId)>) -> Edit {
    let id = cx.ids.part(cx.book);
    let new = |old: &PartId| ids.iter().find(|(was, _)| was == old).map_or(old, |(_, now)| now).clone();
    def.with = def.with.iter().map(|w| With { by: w.by, part: new(&w.part) }).collect();
    def.name.push_str(called);
    def.about = def.about.of_a_copy();
    def.places = def.places.of_a_copy();
    ids.push((was, id.clone()));
    Edit::AddPart { id, def }
}

/// Of the solids made from these items, those that are copied with them, for all they are made from is among these; then the
/// others.
fn come_along<'a>(cx: &Cx<'a>, items: &[ItemId]) -> (Vec<&'a Part>, Vec<&'a Part>) {
    let (mut come, mut stay): (Vec<_>, Vec<_>) =
        of(cx.book, cx.sheet, items).into_iter().partition(|p| p.def.drawn().all(|line| items.contains(line)));
    let among = |all: &[&Part], id: &PartId| all.iter().any(|p| p.meta.id == id.0);
    let lacks = |p: &Part, come: &[&Part]| {
        let mut with = p.def.with.iter().map(|w| &w.part);
        with.any(|id| !among(come, id) && live(cx).any(|p| p.meta.id == id.0))
    };
    while let Some(i) = come.iter().position(|p| lacks(p, &come)) {
        stay.push(come.remove(i));
    }
    (come, stay)
}

/// Copies of the solids that are copied with their lines: each made from the copies of these as it is from its own. `copied` says
/// which line became which. In a mirror what lay left lies right, and a turn goes the other way.
pub(crate) fn along(cx: &mut Cx, copied_as: &[(ItemId, ItemId)], mirrored: bool) -> Vec<Edit> {
    let lines: Vec<ItemId> = copied_as.iter().map(|(was, _)| was.clone()).collect();
    let (come, _) = come_along(cx, &lines);
    if come.is_empty() {
        return Vec::new();
    }
    let all = whole(cx, &come);
    let called = copied(cx, &all);
    let now = |line: &mut ItemId| {
        if let Some((_, new)) = copied_as.iter().find(|(was, _)| was == line) {
            *line = new.clone();
        }
    };
    let mut ids = Vec::new();
    let mut edits = Vec::new();
    for part in all {
        let mut def = part.def.clone();
        now(&mut def.outline);
        def.holes.iter_mut().for_each(now);
        if let How::Turn(turn) = &mut def.how {
            now(&mut turn.about.item);
            if mirrored && turn.degrees != WHOLE_TURN {
                turn.degrees = -turn.degrees;
            }
        }
        for half in &mut def.halves {
            now(&mut half.line);
            half.left ^= mirrored;
        }
        edits.push(own(cx, part.id(), def, &called, &mut ids));
    }
    edits
}

/// Says which solids are copied with these lines and which are not, and `how` one is.
pub(crate) fn tell(cx: &mut Cx, items: &[ItemId], how: &str) {
    let (come, stay) = come_along(cx, items);
    if !come.is_empty() {
        let which = if come.len() == 1 { "its solid is" } else { "their solids are" };
        cx.notes.push(format!("{which} copied too: {}", said(come.into_iter(), true)));
    }
    if !stay.is_empty() {
        let names = said(stay.into_iter(), true);
        cx.notes.push(format!("not copied, for it is made from more than these: {names}; {how}"));
    }
}

/// What the names of the copies end in: ` copy`, or ` copy 2` where one of them is taken, and so on.
fn copied(cx: &Cx, all: &[&Part]) -> String {
    let free = |end: &String| {
        let taken = |p: &Part| all.iter().any(|a| p.def.name.strip_prefix(&*a.def.name) == Some(end));
        !live(cx).any(taken)
    };
    let ends = std::iter::once(" copy".to_owned()).chain((2_u32..).map(|n| format!(" copy {n}")));
    ends.into_iter().find(free).unwrap_or_default()
}

/// The middle of the solids as they are seen on the figure in hand; `None` where the drawing does not give it.
fn middle(cx: &Cx, taken: &[Taken], figure: &Frame) -> Option<Point2> {
    let Frame::Plane { origin, u, v } = *figure else { return None };
    let mid = |way: Vec3| {
        let [mut low, mut high] = [f64::INFINITY, f64::NEG_INFINITY];
        for (part, place) in taken.iter().flat_map(|of| places(*of).map(move |at| (of.0, at))) {
            let [least, most] = extent::along(cx.book, part, &place.frame, way)?;
            [low, high] = [low.min(least), high.max(most)];
        }
        let mid = (low + high) / 2.0 - origin.to_vec().dot(way);
        mid.is_finite().then_some(mid)
    };
    Some(Point2::new(mid(u)?, mid(v)?))
}

/// `{"parts": ids or names, "place": the number of one place of one solid, "base": ref, "target": ref}`, or `"degrees"` for the target; a turn without a base is about the
/// middle of the solids.
pub(crate) fn call(args: &Value, cx: &mut Cx, op: Operation) -> Result<Vec<Edit>, String> {
    let f = Fields::of(args).map_err(|e| e.to_string())?;
    let names: Vec<String> = f.req("parts").map_err(|e| e.to_string())?;
    let parts = named(cx, &names)?;
    let place = placed(&f, &parts)?;
    let taken: Vec<Taken> = parts.into_iter().map(|p| (p, place)).collect();
    let own = op == Operation::Rotate && !matches!(f.get("base"), Ok(Some(_)));
    let motion = if own {
        let (_, figure) = extrude::figure(cx)?;
        let base = middle(cx, &taken, &figure).ok_or("give `base`: the drawing does not tell the middle of these")?;
        f.req("degrees").and_then(|by| rotation(base, by).ok_or_else(|| Error::new(call::TURN)))
    } else {
        call::motion(&f, &call::curves(cx), op).map(|(motion, _)| motion)
    };
    carry(cx, &taken, &motion.map_err(|e| e.to_string())?, op).map_err(|fault| fault.words())
}
