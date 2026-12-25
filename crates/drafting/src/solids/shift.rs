//! Solids that go along with what they stand on, each by a step of its own: with a line of the grid (V228), with a level (LC3).

use super::places::{along_with, settled};
use super::{Fault, with_tools};
use crate::combine::live;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::model::{Part, PartId};
use ludwig_book::part::Definition;
use ludwig_book::places::{PartPlace, Places};
use ludwig_sketchbook::tool::Cx;

/// Where a place of a solid goes; `None` for one that stays.
pub(crate) type To<'t> = &'t dyn Fn(&Part, &PartPlace) -> Option<Frame>;

/// What goes along.
pub(crate) struct Shifted<'a> {
    pub edits: Vec<Edit>,
    pub parts: Vec<&'a Part>,
    /// What would go, but its lines are locked.
    pub locked: Vec<&'a Part>,
}

/// The solids that `to` stands elsewhere, at one of their places at least: those that go, and those whose lines are locked. What
/// a solid is made with does not go by itself.
pub(crate) fn going<'a>(cx: &Cx<'a>, to: To) -> [Vec<&'a Part>; 2] {
    let shapes: Vec<&str> = live(cx).flat_map(|p| p.def.with.iter().map(|w| &*w.part.0)).collect();
    let mut all = [Vec::new(), Vec::new()];
    for part in live(cx).filter(|p| !shapes.contains(&&*p.meta.id)) {
        if !part.def.places.iter().any(|p| to(part, p).is_some_and(|frame| frame != p.frame)) {
            continue;
        }
        let sheet = cx.book.sheet(&part.def.of);
        let mut lines = part.def.drawn().filter_map(|line| sheet?.item(line));
        let locked = lines.any(|item| cx.book.layer_of(item).is_some_and(|l| l.def.locked));
        all[usize::from(locked)].push(part);
    }
    all
}

/// Every solid at the places where `to` stands it, `None` for a place that stays. What a solid is made with goes with it.
pub(crate) fn shifted<'a>(cx: &Cx<'a>, to: To) -> Result<Shifted<'a>, Fault> {
    let [parts, locked] = going(cx, to);
    let mut all = Vec::new();
    for &part in &parts {
        let places = part.def.places.carried(|p| Some(to(part, p).unwrap_or(p.frame)));
        all.push((part, places.ok_or(Fault::Outside)?));
    }
    Ok(Shifted { edits: given(cx, all)?, parts, locked })
}

/// The edits that give solids these places. What one is made with shapes it where its first place is, so it goes with that.
pub(crate) fn given<'a>(cx: &Cx<'a>, all: Vec<(&'a Part, Places)>) -> Result<Vec<Edit>, Fault> {
    let mut defs: Vec<(PartId, Definition)> = Vec::new();
    for (part, places) in all {
        if let (Some(was), Some(now)) = (part.def.places.first(), places.first())
            && was.frame != now.frame
        {
            for tool in with_tools(cx, &[part])?.into_iter().filter(|p| p.meta.id != part.meta.id) {
                let places = tool.def.places.carried(|p| along(&p.frame, &was.frame, &now.frame));
                let places = places.ok_or(Fault::Outside)?;
                defs.push((tool.id(), Definition { places, ..tool.def.clone() }));
            }
        }
        defs.push((part.id(), Definition { places, ..part.def.clone() }));
    }
    Ok(settled(cx, defs))
}

/// `at` as it lies to `was`, but to `now`; a step alone is added as it is.
pub(crate) fn along(at: &Frame, was: &Frame, now: &Frame) -> Option<Frame> {
    match (*at, *was, *now) {
        (
            Frame::Plane { origin, u, v },
            Frame::Plane { origin: from, u: x, v: y },
            Frame::Plane { origin: to, u: a, v: b },
        ) if (x, y) == (a, b) => Some(Frame::Plane { origin: origin + (to - from), u, v }),
        _ => along_with(at, was, now),
    }
}
