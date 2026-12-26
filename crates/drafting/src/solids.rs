//! Solids moved, turned and copied (PLAN OC10a): what Move, Rotate and Copy do with solids in place of items. The motion is one in
//! the plane of the figure in hand, and it takes a solid of any figure along that plane, as high over it as it stood. The
//! places of a solid change, and its lines go along where it leaves them (V224); of a solid that stands in several places one
//! can go alone (OC18). What a solid is
//! made with goes along, so it stays the same solid. A line that is copied has its solid copied too, made from the copied line
//! (OC11d). Where solids stand is in [`places`].

mod places;
pub(crate) mod shift;

use crate::combine::live;
use crate::operator::{Operation, rotation};
use crate::{call, extrude};
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::model::{Book, ItemId, Part, PartId, SheetId, With};
use ludwig_book::part::{Definition, How, WHOLE_TURN};
use ludwig_book::places::{PartPlace, PlaceId};
use ludwig_book::solids::said;
use ludwig_plane::place::Motion;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::Cx;
pub(crate) use places::{Carry, Taken, edges, gone, line, no_place, one_of, outlines, placed, places};
use places::{along_with, middle, settled};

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
/// of the same solid, and with several motions there is a copy at each. What a solid is made with shapes it where its first place is, so it goes with that one alone.
pub(crate) fn carry(
    cx: &mut Cx,
    taken: &[Taken],
    all_by: &[Carry],
    op: Operation,
    copy: bool,
) -> Result<Vec<Edit>, Fault> {
    let (_, figure) = extrude::figure(cx).map_err(Fault::Figure)?;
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
            for by in all_by {
                let at = part.def.places.find(id).and_then(|p| by.of(&p.frame, &figure)).ok_or(Fault::Outside)?;
                def.places.again(id, at);
            }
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
    let mut moved = Vec::new();
    for (n, by) in all_by.iter().enumerate() {
        let called = copy.then(|| copied(cx, &all, n));
        let mut ids: Vec<(PartId, PartId)> = Vec::new();
        for part in &all {
            let mut def = part.def.clone();
            let to = |at: &PartPlace| if goes(part, at) { by.of(&at.frame, &figure) } else { Some(at.frame) };
            def.places = def.places.carried(to).ok_or(Fault::Outside)?;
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

/// The edits that take places of a solid away; it stands in others. What it is made with goes where the next one stands, if
/// the first went.
pub(crate) fn take(cx: &mut Cx, part: &Part, places: &[PlaceId]) -> Result<Vec<Edit>, Fault> {
    let mut def = part.def.clone();
    let mut gone = Vec::with_capacity(places.len());
    for place in places {
        gone.push((part, Some(def.places.take(*place).ok_or(Fault::Outside)?.id)));
    }
    let mut edits = Vec::new();
    if let (Some(was), Some(now)) = (part.def.places.first().filter(|p| places.contains(&p.id)), def.places.first()) {
        let tools = with_tools(cx, &[part])?;
        for tool in tools.into_iter().filter(|p| p.meta.id != part.meta.id) {
            let mut def = tool.def.clone();
            def.places =
                def.places.carried(|at| along_with(&at.frame, &was.frame, &now.frame)).ok_or(Fault::Outside)?;
            edits.push(Edit::SetPart { id: tool.id(), def });
        }
    }
    cx.notes.push(format!("removes {}", told(&gone)));
    edits.extend(settled(cx, vec![(part.id(), def)]));
    Ok(edits)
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
/// which line became which, by this motion. In a mirror what lay left lies right, and a turn goes the other way.
pub(crate) fn along(cx: &mut Cx, copied_as: &[(ItemId, ItemId)], motion: &Motion) -> Vec<Edit> {
    let lines: Vec<ItemId> = copied_as.iter().map(|(was, _)| was.clone()).collect();
    let (come, _) = come_along(cx, &lines);
    if come.is_empty() {
        return Vec::new();
    }
    let all = whole(cx, &come);
    let (called, mirrored) = (copied(cx, &all, 0), motion.mirrors());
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
        match &mut def.how {
            How::Depth(_) => {}
            How::Turn(turn) => {
                now(&mut turn.about.item);
                if mirrored && (turn.degrees != WHOLE_TURN || turn.rise != 0.0) {
                    turn.degrees = -turn.degrees;
                }
            }
            How::Along(along) => {
                now(&mut along.path);
                along.carried(motion);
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

/// The solids that are carried along a path, once that and their outline are carried through a motion on the figure.
pub(crate) fn upright(cx: &Cx, lines: &[ItemId], motion: &Motion) -> Vec<Edit> {
    let turned = |part: &Part| {
        let mut def = part.def.clone();
        let How::Along(along) = &mut def.how else { return None };
        along.carried(motion);
        let both = lines.contains(&along.path) && lines.contains(&def.outline);
        (both && def != part.def).then(|| Edit::SetPart { id: part.id(), def })
    };
    of(cx.book, cx.sheet, lines).into_iter().filter_map(turned).collect()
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
pub(crate) fn row(motion: Motion, rise: f64, count: u32) -> Vec<Carry> {
    if count == 1 {
        return vec![Carry { motion, rise }];
    }
    let step = motion.point(Point2::ORIGIN) - Point2::ORIGIN;
    let at = |n: u32| Carry { motion: Motion::moved(step * f64::from(n)), rise: rise * f64::from(n) };
    (1..=count).map(at).collect()
}

/// `{"parts": ids or names, "place": the number of one place of one solid, "base": ref, "target": ref}`, or `"degrees"` for the
/// target; a turn without a base is about the middle of the solids.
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
    let copy = op == Operation::Copy || f.or("copy", false).map_err(|e| e.to_string())?;
    let by = row(motion.map_err(|e| e.to_string())?, 0.0, call::count(&f, op)?);
    carry(cx, &taken, &by, op, copy).map_err(|fault| fault.words())
}
