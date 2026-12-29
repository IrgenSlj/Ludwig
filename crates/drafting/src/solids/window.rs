//! What goes along when the outline of a solid is carried by itself: the window in it, be that a hole in the outline or a solid
//! that shapes the wall (V339, V358). What shapes another solid too stays with that one.

use super::places::settled;
use super::{Carry, of, whole};
use crate::combine::live;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::model::{ItemId, Part, PartId};
use ludwig_book::part::Definition;
use ludwig_book::places::{PartPlace, Pose};
use ludwig_book::solids::said;
use ludwig_plane::place::Motion;
use ludwig_sketchbook::Vec2;
use ludwig_sketchbook::tool::Cx;

/// How far from 1 the factor of a motion may be that changes no size.
const RIGID: f64 = 1e-12;

#[derive(Default)]
pub(crate) struct Windows<'a> {
    /// The lines on the same figure, which go as the outline does.
    pub lines: Vec<ItemId>,
    /// The solids whose lines do not go so, for they are drawn or stand elsewhere, each with the place of the wall it shapes.
    far: Vec<(&'a Part, Pose)>,
    goes: Vec<&'a Part>,
    /// Those that stay, each with a solid that stays and is made with it.
    stays: Vec<(&'a Part, &'a Part)>,
}

fn among(all: &[&Part], part: &Part) -> bool {
    all.iter().any(|p| p.meta.id == part.meta.id)
}

/// Takes out of `goes` what shapes a solid that neither goes nor is one of `walls`: that stays with it. Each comes back with the
/// solid it stays for.
pub(crate) fn torn<'a, T>(
    cx: &Cx<'a>,
    walls: &[&Part],
    goes: &mut Vec<T>,
    part: impl Fn(&T) -> &'a Part,
) -> Vec<(&'a Part, &'a Part)> {
    let other = |goes: &[T], tool: &Part| {
        let there = |p: &Part| among(walls, p) || goes.iter().any(|g| part(g).meta.id == p.meta.id);
        live(cx).find(|p| !there(p) && p.def.with.iter().any(|w| w.part.0 == tool.meta.id))
    };
    let mut stays = Vec::new();
    while let Some((at, by)) = goes.iter().enumerate().find_map(|(i, g)| Some((i, other(goes, part(g))?))) {
        stays.push((part(&goes.remove(at)), by));
    }
    stays
}

/// Says what goes along, and what stays for the sake of another.
pub(crate) fn told(goes: &[&Part], stays: &[(&Part, &Part)], notes: &mut Vec<String>) {
    if !goes.is_empty() {
        notes.push(format!("takes along {}", said(goes.iter().copied(), true)));
    }
    for (tool, other) in stays {
        notes.push(format!("{} stays, for it shapes {} too", tool.def.name, other.def.name));
    }
}

/// What goes with these items of the sheet where they are carried, beside themselves.
pub(crate) fn along<'a>(cx: &Cx<'a>, items: &[ItemId]) -> Windows<'a> {
    let walls = of(cx.book, cx.sheet, items);
    let mut all = Windows::default();
    let mut goes: Vec<(&Part, Pose)> = Vec::new();
    for wall in &walls {
        let Some(first) = wall.def.places.first() else { continue };
        for tool in whole(cx, &[*wall]) {
            if !among(&walls, tool) && goes.iter().all(|(p, _)| p.meta.id != tool.meta.id) {
                goes.push((tool, first.pose));
            }
        }
    }
    let stays = torn(cx, &walls, &mut goes, |(part, _)| part);
    // A solid that is drawn on this figure and lies in it as the wall does goes by its lines, so it is as exact as the wall.
    let lies = |(tool, pose): &(&Part, Pose)| {
        tool.def.of == *cx.sheet && tool.def.places.iter().all(|p: &PartPlace| p.pose == *pose)
    };
    let mut near: Vec<&Part> = goes.iter().filter(|g| lies(g)).map(|(p, _)| *p).collect();
    let free = |near: &[&Part], line: &ItemId| {
        let item = cx.active().and_then(|s| s.item(line)).filter(|i| !i.meta.deleted);
        let locked = item.is_none_or(|i| cx.book.layer_of(i).is_some_and(|l| l.def.locked));
        let mut with = live(cx).filter(|p| p.def.of == *cx.sheet && p.def.drawn().any(|l| l == line));
        !locked && with.all(|p| among(&walls, p) || among(near, p))
    };
    while let Some(at) = near.iter().position(|p| !p.def.drawn().all(|line| free(&near, line))) {
        near.remove(at);
    }
    let holes = walls.iter().flat_map(|p| &p.def.holes).filter(|line| free(&near, line));
    for line in holes.chain(near.iter().flat_map(|p| p.def.drawn())) {
        if !items.contains(line) && !all.lines.contains(line) {
            all.lines.push(line.clone());
        }
    }
    all.goes = goes.iter().map(|(p, _)| *p).collect();
    all.far = goes.into_iter().filter(|(p, _)| !among(&near, p)).collect();
    all.stays = stays;
    all
}

impl Windows<'_> {
    /// Whether they go through this motion: one that changes sizes leaves them.
    pub(crate) fn by(motion: &Motion) -> bool {
        (motion.scale() - 1.0).abs() < RIGID
    }

    /// The edits for the solids that do not go by their lines, once `moved` go through a motion on the figure.
    pub(crate) fn far(&self, cx: &Cx, moved: &[ItemId], motion: &Motion) -> Vec<Edit> {
        let by = Carry { motion: *motion, rise: 0.0 };
        let mut defs: Vec<(PartId, Definition)> = Vec::new();
        for (tool, wall) in &self.far {
            // The wall's own axes: in a mirrored one a step to the right goes left.
            let Some((origin, u, v, _)) = wall.axes() else { continue };
            let figure = Frame::Plane { origin, u, v };
            let Some(places) = tool.def.places.mapped(|p| by.pose(p.pose, &figure)) else { continue };
            defs.push((tool.id(), Definition { places, ..tool.def.clone() }));
        }
        let twice = |edit: &Edit| match edit {
            Edit::Reshape { id, .. } | Edit::Place { id, .. } | Edit::TurnOver { id, .. } => moved.contains(id),
            _ => false,
        };
        let edits = settled(cx, defs.clone());
        if edits.iter().any(twice) {
            // A line of theirs goes already: they stand where they should, and their lines stay.
            return defs.into_iter().map(|(id, def)| Edit::SetPart { id, def }).collect();
        }
        edits
    }

    pub(crate) fn told(&self, notes: &mut Vec<String>) {
        told(&self.goes, &self.stays, notes);
    }
}

/// What the hand's drag of a selection takes along: lines of the sheet, and the edits for what is elsewhere.
pub(crate) fn follow(cx: &Cx, items: &[ItemId], by: Vec2) -> (Vec<ItemId>, Vec<Edit>) {
    let with = along(cx, items);
    let moved: Vec<ItemId> = items.iter().chain(&with.lines).cloned().collect();
    let edits = with.far(cx, &moved, &Motion::moved(by));
    (with.lines, edits)
}
