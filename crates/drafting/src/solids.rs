//! Solids moved, turned and copied (PLAN OC10a): what Move, Rotate and Copy do with solids in place of items. The motion is one in
//! the plane of the figure in hand, and it takes a solid of any figure along that plane, as high over it as it stood. Only the
//! places of a solid change, never a line. What a solid is made with goes along, so it stays the same solid.

use crate::combine::live;
use crate::operator::{Operation, rotation};
use crate::{call, extrude};
use ludwig_book::edit::Edit;
use ludwig_book::extent;
use ludwig_book::frame::Frame;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::model::{Book, ItemId, Part, PartId, SheetId, With};
use ludwig_plane::path::Path;
use ludwig_plane::place::Motion;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::{Point2, Vec3};

/// How many names a line for the person or a refusal says.
const NAMED: usize = 8;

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

    fn words(&self) -> String {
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

/// The outline of a solid that is drawn on the sheet in hand.
pub(crate) fn outline(cx: &Cx, part: &Part) -> Option<Path> {
    extrude::closed(cx.active().filter(|s| s.id() == part.def.of)?.item(&part.def.outline)?)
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

/// Their names, each once, with how many are called so where that is asked and more than one.
pub(crate) fn said<'a>(parts: impl Iterator<Item = &'a Part>, counted: bool) -> String {
    let mut names: Vec<(&str, usize)> = Vec::new();
    for part in parts {
        match names.iter_mut().find(|(name, _)| *name == part.def.name) {
            Some((_, n)) => *n += 1,
            None => names.push((&part.def.name, 1)),
        }
    }
    let one = |(name, n): &(&str, usize)| if counted && *n > 1 { format!("{name} ({n})") } else { (*name).to_owned() };
    let mut all: Vec<String> = names.iter().take(NAMED).map(one).collect();
    if names.len() > NAMED {
        all.push(format!("{} more", names.len() - NAMED));
    }
    all.join(", ")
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

/// The edits that carry the solids through the motion, or that stand copies of them there.
pub(crate) fn carry(cx: &mut Cx, parts: &[&Part], by: &Motion, op: Operation) -> Result<Vec<Edit>, Fault> {
    let (_, figure) = extrude::figure(cx).map_err(Fault::Figure)?;
    let all = whole(cx, parts);
    let among = |all: &[&Part], id: &str| all.iter().any(|p| p.meta.id == id);
    let copy = op == Operation::Copy;
    if !copy {
        let along = all.iter().filter(|p| !among(parts, &p.meta.id));
        for tool in along {
            let mut others = live(cx).filter(|p| !among(&all, &p.meta.id));
            if let Some(other) = others.find(|p| p.def.with.iter().any(|w| w.part.0 == tool.meta.id)) {
                return Err(Fault::Shared(tool.def.name.clone(), other.def.name.clone()));
            }
        }
    }
    let called = copy.then(|| copied(cx, &all));
    let mut ids: Vec<(PartId, PartId)> = Vec::new();
    let mut edits = Vec::new();
    for part in all {
        let mut def = part.def.clone();
        def.places = def.places.carried(|at| carried(at, &figure, by)).ok_or(Fault::Outside)?;
        let Some(called) = &called else {
            edits.push(Edit::SetPart { id: part.id(), def });
            continue;
        };
        let id = cx.ids.part(cx.book);
        let new = |old: &PartId| ids.iter().find(|(was, _)| was == old).map_or(old, |(_, now)| now).clone();
        def.with = def.with.iter().map(|w| With { by: w.by, part: new(&w.part) }).collect();
        def.name.push_str(called);
        // A number is one thing's own.
        def.about.number = None;
        def.places = def.places.unnumbered();
        ids.push((part.id(), id.clone()));
        edits.push(Edit::AddPart { id, def });
    }
    let does = match op {
        Operation::Copy => "copies",
        Operation::Rotate => "turns",
        _ => "moves",
    };
    let many = if parts.len() == 1 { "1 solid".into() } else { format!("{} solids", parts.len()) };
    cx.notes.push(format!("{does} {many}: {}", said(parts.iter().copied(), false)));
    Ok(edits)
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
fn middle(cx: &Cx, parts: &[&Part], figure: &Frame) -> Option<Point2> {
    let Frame::Plane { origin, u, v } = *figure else { return None };
    let mid = |way: Vec3| {
        let [mut low, mut high] = [f64::INFINITY, f64::NEG_INFINITY];
        for (part, place) in parts.iter().flat_map(|p| p.def.places.iter().map(move |at| (p, at))) {
            let [least, most] = extent::along(cx.book, part, &place.frame, way)?;
            [low, high] = [low.min(least), high.max(most)];
        }
        let mid = (low + high) / 2.0 - origin.to_vec().dot(way);
        mid.is_finite().then_some(mid)
    };
    Some(Point2::new(mid(u)?, mid(v)?))
}

/// `{"parts": ids or names, "base": ref, "target": ref}`, or `"degrees"` for the target; a turn without a base is about the
/// middle of the solids.
pub(crate) fn call(args: &Value, cx: &mut Cx, op: Operation) -> Result<Vec<Edit>, String> {
    let f = Fields::of(args).map_err(|e| e.to_string())?;
    let names: Vec<String> = f.req("parts").map_err(|e| e.to_string())?;
    let parts = named(cx, &names)?;
    let own = op == Operation::Rotate && !matches!(f.get("base"), Ok(Some(_)));
    let motion = if own {
        let (_, figure) = extrude::figure(cx)?;
        let base = middle(cx, &parts, &figure).ok_or("give `base`: the drawing does not tell the middle of these")?;
        f.req("degrees").and_then(|by| rotation(base, by).ok_or_else(|| Error::new(call::TURN)))
    } else {
        call::motion(&f, &call::curves(cx), op).map(|(motion, _)| motion)
    };
    carry(cx, &parts, &motion.map_err(|e| e.to_string())?, op).map_err(|fault| fault.words())
}
