//! Solids moved, turned and copied (OC10a): what Move, Rotate and Copy do with solids in place of items. The motion is one in
//! the plane of the figure in hand, and it takes a solid of any figure along that plane, as high over it as it stood. The
//! places of a solid change, and its lines go along where it leaves them (V224); of a solid that stands in several places one
//! can go alone (OC18). What a solid is
//! made with goes along, so it stays the same solid. A line that is copied has its solid copied too, made from the copied line
//! (OC11d). Where solids stand is in [`places`].

pub(crate) mod change;
pub(crate) mod places;
pub(crate) mod pull;
pub(crate) mod scale;
pub(crate) mod shift;
mod sized;
pub(crate) mod window;

use crate::combine::live;
use crate::extrude;
use crate::sizes::{By, Carry, Flat, Up};
use crate::stair::well::stair_of;
use crate::transform::Operation;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::loft::Top;
use ludwig_book::model::{Book, ItemId, Part, PartId, SheetId, With};
use ludwig_book::part::{Definition, How, WHOLE_TURN};
use ludwig_book::places::{PartPlace, PlaceId};
use ludwig_book::section;
use ludwig_book::solids::said;
use ludwig_plane::place::Motion;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::{Point2, Vec2};
use places::settled;
pub(crate) use places::{Taken, all_placed, edges, gone, line, middle, no_place, one_of, outlines, placed, places};

/// The solids in hand that are still there.
pub(crate) fn picked<'a>(parts: &[(PartId, Option<PlaceId>)], book: &'a Book) -> Vec<Taken<'a>> {
    let there = |(id, place): &(PartId, Option<PlaceId>)| {
        let part = book.part(id).filter(|p| !p.meta.deleted)?;
        place.is_none_or(|id| part.def.places.find(id).is_some()).then_some((part, *place))
    };
    parts.iter().filter_map(there).collect()
}

/// A solid picked in 3D goes too, and stays when it is picked again. The last one is let go by Esc. One that was in hand
/// whole narrows to the place that is picked.
pub(crate) fn pick(
    parts: &mut Vec<(PartId, Option<PlaceId>)>,
    part: &Part,
    place: Option<PlaceId>,
    book: &Book,
) -> Vec<ItemId> {
    let id = (part.id(), one_of(part, place));
    if id.1.is_some() {
        parts.retain(|p| *p != (part.id(), None));
    }
    match parts.iter().position(|p| *p == id) {
        Some(at) if parts.len() > 1 => drop(parts.remove(at)),
        Some(_) => {}
        None => parts.push(id),
    }
    let mut items: Vec<_> = picked(parts, book).into_iter().map(|(p, _)| p.def.outline.clone()).collect();
    items.dedup();
    items
}

/// The solids that were picked before the command go too. The lines they are drawn by go as they do: they come out of `items` and
/// are returned.
pub(crate) fn join(
    parts: &mut Vec<(PartId, Option<PlaceId>)>,
    more: &[(PartId, Option<PlaceId>)],
    items: &mut Vec<ItemId>,
    cx: &Cx,
) -> Vec<ItemId> {
    for (id, place) in more {
        let Some(part) = cx.book.part(id).filter(|p| !p.meta.deleted) else { continue };
        let one = (id.clone(), one_of(part, *place));
        if !parts.contains(&one) {
            parts.push(one);
        }
    }
    own_lines(&picked(parts, cx.book).iter().map(|(p, _)| *p).collect::<Vec<_>>(), items, cx.sheet)
}

/// Takes the lines that these solids are drawn by out of `items`, and returns them.
pub(crate) fn own_lines(parts: &[&Part], items: &mut Vec<ItemId>, sheet: &SheetId) -> Vec<ItemId> {
    let own = |id: &mut ItemId| parts.iter().any(|p| p.def.of == *sheet && p.def.drawn().any(|line| line == id));
    items.extract_if(.., own).collect()
}

/// What carries lines, beside `made`, what carries the solids that were picked with them: no thing goes twice.
pub(crate) fn beside(mut made: Vec<Edit>, lines: Vec<Edit>) -> Vec<Edit> {
    let own: Vec<_> = made.iter().filter_map(of_edit).collect();
    let more: Vec<Edit> = lines.into_iter().filter(|e| of_edit(e).is_none_or(|of| !own.contains(&of))).collect();
    made.extend(more);
    made
}

/// The thing that an edit carries.
fn of_edit(edit: &Edit) -> Option<(Option<SheetId>, String)> {
    match edit {
        Edit::Reshape { sheet, id, .. } | Edit::Place { sheet, id, .. } | Edit::TurnOver { sheet, id, .. } => {
            Some((Some(sheet.clone()), id.0.clone()))
        }
        Edit::SetPart { id, .. } => Some((None, id.0.clone())),
        _ => None,
    }
}

/// How lines are told of that do not do all that the solids do.
pub(crate) fn lines_stay(n: usize) -> &'static str {
    if n == 1 { "the line stays on its drawing" } else { "the lines stay on their drawing" }
}

/// Why solids are not carried.
pub(crate) enum Fault {
    Figure(&'static str),
    Outside,
    /// The first shapes the second too, which stays.
    Shared(String, String),
    /// Why the solid of this name is not.
    Of(String, &'static str),
}

impl Fault {
    /// For the hand, which picks what else it needs.
    pub(crate) fn short(&self) -> &'static str {
        match self {
            Fault::Figure(why) => why,
            Fault::Outside => "the solid cannot stand there",
            Fault::Of(_, why) => why,
            Fault::Shared(..) => "what it is made with shapes another solid too: pick that one with it",
        }
    }

    pub(crate) fn words(&self) -> String {
        match self {
            Fault::Shared(tool, other) => {
                format!("{tool} also shapes {other}: name {other} too, or {tool} itself to take it out of both")
            }
            Fault::Of(name, why) => format!("{name}: {why}"),
            _ => self.short().into(),
        }
    }
}

/// The solids made from these items of the sheet.
pub(crate) fn of<'a>(book: &'a Book, sheet: &SheetId, items: &[ItemId]) -> Vec<&'a Part> {
    let of = |p: &&Part| !p.meta.deleted && p.def.of == *sheet && items.contains(&p.def.outline);
    book.parts.iter().filter(of).collect()
}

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
pub(crate) fn whole<'a>(cx: &Cx<'a>, parts: &[&'a Part]) -> Vec<&'a Part> {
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

/// What goes with `parts`, for they are made with it: nothing that shapes a solid that stays.
fn with_tools<'a>(cx: &Cx<'a>, parts: &[&'a Part]) -> Result<Vec<&'a Part>, Fault> {
    let mut all = whole(cx, parts);
    // The opening of a stair stays with that, whatever becomes of the floor.
    let own = |p: &Part| parts.iter().any(|q| q.meta.id == p.meta.id);
    all.retain(|p| own(p) || stair_of(cx, p).is_none_or(own));
    let tools: Vec<&Part> = all.iter().filter(|p| parts.iter().all(|q| q.meta.id != p.meta.id)).copied().collect();
    free(cx, &tools, &all)?;
    Ok(all)
}

/// Whether these shape nothing but solids that are among all that go.
fn free(cx: &Cx, tools: &[&Part], all: &[&Part]) -> Result<(), Fault> {
    let among = |p: &Part| all.iter().any(|a| a.meta.id == p.meta.id);
    for tool in tools {
        let mut others = live(cx).filter(|p| !among(p));
        if let Some(other) = others.find(|p| p.def.with.iter().any(|w| w.part.0 == tool.meta.id)) {
            return Err(Fault::Shared(tool.def.name.clone(), other.def.name.clone()));
        }
    }
    Ok(())
}

/// The edits that carry the solids through the motion, or that stand copies of them there. A copy of one place is one more place
/// of the same solid, and with several motions there is a copy at each. What a solid is made with shapes it where its first place is, so it goes with that one alone.
pub(crate) fn carry(
    cx: &mut Cx,
    taken: &[Taken],
    all_by: &[Carry],
    op: Operation,
    copy: bool,
) -> Result<Vec<Edit>, Fault> {
    let (_, figure) = extrude::figure(cx).map_err(Fault::Figure)?;
    carry_on(cx, taken, all_by, op, copy, figure)
}

/// A plane square to a directed axis, and the turn in it about that. Positive angles follow the right hand.
pub(crate) fn turn([a, b]: [ludwig_book::Point3; 2], degrees: f64) -> Result<(Frame, Carry), Fault> {
    use ludwig_math::{curve::Plane, tol::RESOLUTION, vec::Dir3};
    let axis = Dir3::new(b - a)
        .filter(|_| a.distance(b) >= RESOLUTION)
        .ok_or(Fault::Figure("Pick two distinct points of the axis"))?;
    let f = Plane::new(a, axis).frame;
    let figure = Frame::Plane { origin: a, u: f.x().vec(), v: f.y().vec() };
    let motion = crate::transform::rotation(Point2::ORIGIN, degrees)
        .ok_or(Fault::Figure("Give an angle other than a full turn"))?;
    Ok((figure, motion.into()))
}

/// The edits of that turn.
pub(crate) fn around(
    cx: &mut Cx,
    taken: &[Taken],
    axis: [ludwig_book::Point3; 2],
    degrees: f64,
    copy: bool,
) -> Result<Vec<Edit>, Fault> {
    let (figure, by) = turn(axis, degrees)?;
    carry_on(cx, taken, &[by], Operation::Rotate, copy, figure)
}

fn carry_on(
    cx: &mut Cx,
    taken: &[Taken],
    all_by: &[Carry],
    op: Operation,
    copy: bool,
    figure: ludwig_book::frame::Frame,
) -> Result<Vec<Edit>, Fault> {
    if copy && op == Operation::Mirror {
        cx.notes.push(format!("mirrors {} as linked places", told(taken)));
        return linked(taken, all_by, &figure);
    }
    let first = |part: &Part, id: PlaceId| !copy && part.def.places.first().is_some_and(|p| p.id == id);
    let parts: Vec<&Part> =
        taken.iter().filter(|(p, place)| place.is_none_or(|id| first(p, id))).map(|(p, _)| *p).collect();
    let mut all = if copy { whole(cx, &parts) } else { with_tools(cx, &parts)? };
    let mut some = Vec::new();
    for &(part, place) in taken {
        if place.is_some() && !all.iter().any(|p| p.meta.id == part.meta.id) {
            if copy {
                some.push((part, place));
            } else {
                all.push(part);
            }
        }
    }
    let mut edits = linked(&some, all_by, &figure)?;
    // What is taken at some of its places stays at the others.
    let goes = |part: &Part, at: &PartPlace| {
        let mut of = taken.iter().filter(|(p, _)| p.meta.id == part.meta.id).peekable();
        of.peek().is_none() || of.any(|(_, place)| place.is_none_or(|id| id == at.id))
    };
    let mut moved = Vec::new();
    for (n, by) in all_by.iter().enumerate() {
        let called = copy.then(|| copied(cx, &all, n));
        let mut ids: Vec<(PartId, PartId)> = Vec::new();
        for part in &all {
            let mut def = part.def.clone();
            let to = |at: &PartPlace| if goes(part, at) { by.pose(at.pose, &figure) } else { Some(at.pose) };
            def.places = def.places.mapped(to).ok_or(Fault::Outside)?;
            match &called {
                Some(called) => edits.push(own(cx, part.id(), def, called, &mut ids)),
                None => moved.push((part.id(), def)),
            }
        }
    }
    edits.extend(settled(cx, moved));
    let does = match op {
        _ if copy => "copies",
        Operation::Rotate => "turns",
        Operation::Mirror => "mirrors",
        Operation::Align => "aligns",
        _ => "moves",
    };
    cx.notes.push(format!("{does} {}", told(taken)));
    Ok(edits)
}

/// New places of the same solids. The cuts belong to their part and need no copies.
pub(crate) fn linked(taken: &[Taken], steps: &[Carry], figure: &ludwig_book::frame::Frame) -> Result<Vec<Edit>, Fault> {
    let mut edits = Vec::new();
    for (i, &(part, _)) in taken.iter().enumerate() {
        if taken[..i].iter().any(|(p, _)| p.meta.id == part.meta.id) {
            continue;
        }
        let mut def = part.def.clone();
        let from: Vec<_> = taken.iter().filter(|(p, _)| p.meta.id == part.meta.id).flat_map(|p| places(*p)).collect();
        if from.len() * steps.len() + def.places.len() > ludwig_plane::array::MOST {
            return Err(Fault::Figure("a solid stands in at most 10,000 places"));
        }
        for by in steps {
            for at in &from {
                let to = by.pose(at.pose, figure).ok_or(Fault::Outside)?;
                let origin = to.axes().ok_or(Fault::Outside)?.0;
                if ![origin.x, origin.y, origin.z].iter().all(|n| n.abs() <= ludwig_math::tol::EXTENT) {
                    return Err(Fault::Figure("a place leaves model space"));
                }
                def.places.copy_at(at.id, to).ok_or(Fault::Outside)?;
            }
        }
        edits.push(Edit::SetPart { id: part.id(), def });
    }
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

/// The edits that take places of a solid away; it stands in others. What it is made with goes where the next one stands, if
/// the first went.
pub(crate) fn take(cx: &mut Cx, part: &Part, places: &[PlaceId]) -> Result<Vec<Edit>, Fault> {
    let mut def = part.def.clone();
    let mut gone = Vec::with_capacity(places.len());
    for place in places {
        gone.push((part, Some(def.places.take(*place).ok_or(Fault::Outside)?.id)));
    }
    let mut edits = tools_along(cx, part, &def)?;
    cx.notes.push(format!("removes {}", told(&gone)));
    edits.extend(settled(cx, vec![(part.id(), def)]));
    Ok(edits)
}

/// The edits that carry along what `part` is made with, where its first place will be another.
pub(crate) fn tools_along(cx: &Cx, part: &Part, def: &Definition) -> Result<Vec<Edit>, Fault> {
    let first = |def: &Definition| def.places.first().map(|p| p.pose);
    let (Some(was), Some(now)) = (first(&part.def), first(def)) else { return Ok(Vec::new()) };
    if was == now {
        return Ok(Vec::new());
    }
    let tools = with_tools(cx, &[part])?.into_iter().filter(|p| p.meta.id != part.meta.id);
    let carried = tools.map(|tool| {
        let places = tool.def.places.mapped(|at| at.pose.carried(was, now)).ok_or(Fault::Outside)?;
        Ok(Edit::SetPart { id: tool.id(), def: Definition { places, ..tool.def.clone() } })
    });
    carried.collect()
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
/// which line became which.
pub(crate) fn along(cx: &mut Cx, copied_as: &[(ItemId, ItemId)], by: &By) -> Vec<Edit> {
    let lines: Vec<ItemId> = copied_as.iter().map(|(was, _)| was.clone()).collect();
    let (come, _) = come_along(cx, &lines);
    if come.is_empty() {
        return Vec::new();
    }
    let all = whole(cx, &come);
    let called = copied(cx, &all, 0);
    let now = |line: &mut ItemId| {
        if let Some((_, new)) = copied_as.iter().find(|(was, _)| was == line) {
            *line = new.clone();
        }
    };
    let mut ids = Vec::new();
    let mut edits = Vec::new();
    for part in all {
        let mut def = with_lines(cx, &part.def, &lines, by);
        renamed(&mut def, now);
        edits.push(own(cx, part.id(), def, &called, &mut ids));
    }
    edits
}

/// Gives every line that a solid is made from the name that `now` puts in its place.
fn renamed(def: &mut Definition, now: impl Fn(&mut ItemId)) {
    now(&mut def.outline);
    def.holes.iter_mut().for_each(&now);
    match &mut def.how {
        How::Depth(_) | How::Pipe(_) => {}
        How::Roof(roof) => roof.sides.iter_mut().for_each(|s| now(&mut s.of.item)),
        How::Turn(turn) => now(&mut turn.about.item),
        How::Along(along) => now(&mut along.path),
        How::Loft(loft) => {
            if let Top::Path { path, .. } = &mut loft.top {
                now(path);
            }
        }
    }
    def.halves.iter_mut().for_each(|half| now(&mut half.line));
}

/// How a solid is made once these lines are carried on the figure, its outline among them. In a mirror what lay
/// left lies right, and a turn goes the other way.
fn with_lines(cx: &Cx, was: &Definition, lines: &[ItemId], by: &By) -> Definition {
    let mut def = was.clone();
    let mirrored = by.mirrors();
    match &mut def.how {
        How::Turn(turn)
            if mirrored && lines.contains(&turn.about.item) && (turn.degrees != WHOLE_TURN || turn.rise != 0.0) =>
        {
            turn.degrees = -turn.degrees;
        }
        How::Along(along) if lines.contains(&along.path) => match &by.flat {
            Flat::Motion(motion) => along.carried(motion),
            // Of the drawing only the region's size and its way up count.
            Flat::Scale(scale) if lines.contains(&was.outline) => {
                let grows = |way: Vec2| scale.vector(way).dot(way);
                along.at = Vec2::new(along.at.x * grows(-along.up.perp()), along.at.y * grows(along.up));
            }
            Flat::Scale(_) | Flat::Pull(_) => {}
        },
        How::Loft(loft) if lines.contains(&was.outline) => loft.carried(|p| by.point(p)),
        _ => {}
    }
    for half in &mut def.halves {
        half.left ^= mirrored && lines.contains(&half.line);
    }
    // It stands on that line's plane, wherever that goes.
    let on = was.how.stands_on(&was.outline);
    let rise = if lines.contains(on) { risen(cx, was, on, by.up) } else { 0.0 };
    if rise != 0.0 {
        let up = |p: &PartPlace| match p.pose.frame {
            Frame::Plane { origin, u, v } => Some(Frame::Plane { origin: origin + u.cross(v) * rise, u, v }),
            _ => None,
        };
        def.places = def.places.carried(up).unwrap_or(def.places);
    }
    def
}

/// How much higher this line of a solid lies then.
fn risen(cx: &Cx, of: &Definition, line: &ItemId, up: Up) -> f64 {
    if up.times == 1.0 {
        return up.by;
    }
    let high = || {
        let sheet = cx.book.sheet(&of.of)?;
        section::height(sheet, sheet.item(line)?)
    };
    high().map_or(0.0, |high| up.of(high) - high)
}

/// The solids that are made otherwise once their outline and these lines are carried, such as one along a path that turned.
pub(crate) fn remade(cx: &Cx, lines: &[ItemId], by: &By) -> Vec<Edit> {
    let changed = |part: &Part| {
        let def = with_lines(cx, &part.def, lines, by);
        (def != part.def).then(|| Edit::SetPart { id: part.id(), def })
    };
    of(cx.book, cx.sheet, lines).into_iter().filter_map(changed).collect()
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

/// What the names of the copies end in: ` copy`, or ` copy 2` where one of them is taken, and so on; `n` passes over as many
/// that are free.
fn copied(cx: &Cx, all: &[&Part], n: usize) -> String {
    let free = |end: &String| {
        let taken = |p: &Part| all.iter().any(|a| p.def.name.strip_prefix(&*a.def.name) == Some(end));
        !live(cx).any(taken)
    };
    let ends = std::iter::once(" copy".to_owned()).chain((2_u32..).map(|n| format!(" copy {n}")));
    ends.filter(free).nth(n).unwrap_or_default()
}

/// A motion, and for a row of copies the same step again and again: `count` of them.
pub(crate) fn row(by: Carry, count: u32) -> Vec<Carry> {
    if count == 1 {
        return vec![by];
    }
    let step = by.motion.point(Point2::ORIGIN) - Point2::ORIGIN;
    let at = |n: u32| Carry { motion: Motion::moved(step * f64::from(n)), rise: by.rise * f64::from(n) };
    (1..=count).map(at).collect()
}
