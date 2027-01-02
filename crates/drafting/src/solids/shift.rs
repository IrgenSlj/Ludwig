//! Solids that go along with what they stand on, each by a step of its own: with a line of the grid (V228), with a level (LC3).

use super::places::settled;
use super::{Fault, with_tools};
use crate::combine::live;
use crate::refs::TOL;
use crate::stair::well::stair_of;
use ludwig_book::edit::Edit;
use ludwig_book::extent;
use ludwig_book::frame::Frame;
use ludwig_book::model::{Book, Part, PartId};
use ludwig_book::part::{Definition, How};
use ludwig_book::places::{PartPlace, Places, Pose};
use ludwig_book::solids::said;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::{Point3, Vec3};

/// Where a place of a solid goes; `None` for one that stays.
pub(crate) type To<'t> = &'t dyn Fn(&Part, &PartPlace) -> Option<Frame>;

/// How deep a solid is then, where one of its ends goes and the other stays; `None` where it keeps its depth.
pub(crate) type Deep<'t> = &'t dyn Fn(&Part) -> Option<f64>;

/// The solids that would go, each in one of these.
#[derive(Default)]
pub(crate) struct Going<'a> {
    pub parts: Vec<&'a Part>,
    /// Their lines are locked.
    pub locked: Vec<&'a Part>,
    /// Nothing binds them: they have no role in the building, or were let loose (V236).
    pub free: Vec<&'a Part>,
}

impl Going<'_> {
    /// Says what goes and what stays.
    pub fn told(&self, notes: &mut Vec<String>) {
        let why = [
            ("takes along", &self.parts),
            ("stays, for its layer is locked:", &self.locked),
            ("stays, for nothing binds it (a role does, or `binds`: all):", &self.free),
        ];
        for (words, parts) in why.into_iter().filter(|(_, parts)| !parts.is_empty()) {
            notes.push(format!("{words} {}", said(parts.iter().copied(), true)));
        }
    }
}

/// The solids that `to` or `deep` changes, at one of their places at least. What a solid is made with does not go by itself.
pub(crate) fn going<'a>(cx: &Cx<'a>, to: To, deep: Deep) -> Going<'a> {
    let shapes: Vec<&str> = live(cx).flat_map(|p| p.def.used().map(|id| &*id.0)).collect();
    let mut all = Going::default();
    // But for the opening of a stair, which goes as that does and not as the floor.
    let own = |p: &&Part| !shapes.contains(&&*p.meta.id) || stair_of(cx, p).is_some();
    for part in live(cx).filter(own) {
        let goes = |p: &&PartPlace| to(part, p).is_some_and(|frame| frame != p.pose.frame);
        let mut going = part.def.places.iter().filter(goes).peekable();
        if going.peek().is_none() && deep(part).is_none() {
            continue;
        }
        let bound = if going.peek().is_some() {
            going.any(|p| cx.book.bound(part, p))
        } else {
            part.def.places.iter().any(|p| cx.book.bound(part, p))
        };
        let group = match (bound, locked(cx, part)) {
            (false, _) => &mut all.free,
            (true, true) => &mut all.locked,
            (true, false) => &mut all.parts,
        };
        group.push(part);
    }
    all
}

/// Whether it is locked at one of its places, or a line it is drawn with is.
pub(crate) fn locked(cx: &Cx, part: &Part) -> bool {
    let sheet = cx.book.sheet(&part.def.of);
    let mut lines = part.def.drawn().filter_map(|line| sheet?.item(line));
    part.def.places.iter().any(|p| p.mark.off.locked) || lines.any(|item| cx.book.locked(item))
}

/// Every solid at the places where `to` stands it, `None` for a place that stays, and as deep as `deep` says. What a solid is
/// made with goes with it.
pub(crate) fn shifted<'a>(cx: &mut Cx<'a>, to: To, deep: Deep) -> Result<Vec<Edit>, Fault> {
    let going = going(cx, to, deep);
    let mut all = Vec::new();
    for &part in &going.parts {
        let bound = |p: &PartPlace| if cx.book.bound(part, p) { to(part, p) } else { None };
        let places = part.def.places.carried(|p| Some(bound(p).unwrap_or(p.pose.frame)));
        all.push((part, places.ok_or(Fault::Outside)?, deep(part)));
    }
    going.told(&mut cx.notes);
    given(cx, all)
}

/// The edits that give solids these places, and this depth where one is said. What one is made with shapes it where its first place
/// is, so it goes with that; what cuts it right through does so after.
pub(crate) fn given<'a>(cx: &Cx<'a>, all: Vec<(&'a Part, Places, Option<f64>)>) -> Result<Vec<Edit>, Fault> {
    let mut defs: Vec<(PartId, Definition)> = Vec::new();
    for (part, places, deep) in all {
        if let (Some(was), Some(now)) = (part.def.places.first(), places.first())
            && (was.pose != now.pose || deep.is_some())
        {
            for tool in with_tools(cx, &[part])?.into_iter().filter(|p| p.meta.id != part.meta.id) {
                let more = deep.and_then(|deep| through(cx.book, part, &was.pose.frame, deep, tool));
                let (back, how) = more.map_or((Vec3::ZERO, tool.def.how.clone()), |(by, deep)| (by, How::Depth(deep)));
                let places = tool.def.places.mapped(|p| {
                    let pose = p.pose.carried(was.pose, now.pose)?;
                    Some(Pose { frame: stepped(&pose.frame, back), ..pose })
                });
                let places = places.ok_or(Fault::Outside)?;
                defs.push((tool.id(), Definition { places, how, ..tool.def.clone() }));
            }
        }
        let how = deep.map_or_else(|| part.def.how.clone(), How::Depth);
        defs.push((part.id(), Definition { places, how, ..part.def.clone() }));
    }
    Ok(settled(cx, defs))
}

/// How a solid that shapes `part` goes on through it where that becomes `deep`: how far its own plane steps, and its depth. `None` for
/// one that does not reach the end of the part that moves, or that runs another way.
fn through(book: &Book, part: &Part, at: &Frame, deep: f64, tool: &Part) -> Option<(Vec3, f64)> {
    let (How::Depth(was), How::Depth(own)) = (&part.def.how, &tool.def.how) else { return None };
    let (Frame::Plane { origin, .. }, pose) = (*at, tool.def.places.first()?.pose) else { return None };
    let way = normal(at)? * was.signum();
    let end = (origin - Point3::default()).dot(way) + was.abs();
    let [_, reach] = extent::along(book, tool, pose, way)?;
    let same = normal(&pose.frame)?.dot(way) * own.signum();
    if reach < end - TOL.mm() || same.abs() < 1.0 - LEVEL {
        return None;
    }
    let more = deep.abs() - was.abs();
    let back = if same > 0.0 { Vec3::ZERO } else { way * more };
    let depth = own.abs() + more;
    (depth > TOL.mm()).then_some((back, depth * own.signum()))
}

/// The way a plane is seen from.
pub(crate) fn normal(frame: &Frame) -> Option<Vec3> {
    if let Frame::Plane { u, v, .. } = frame { Some(u.cross(*v)) } else { None }
}

pub(crate) fn stepped(frame: &Frame, by: Vec3) -> Frame {
    match *frame {
        Frame::Plane { origin, u, v } => Frame::Plane { origin: origin + by, u, v },
        other => other,
    }
}

/// How far from 1 the cosine between two directions may be that are one.
const LEVEL: f64 = 1e-12;

/// `at` as it lies to `was`, but to `now`; a step alone is added as it is.
pub(crate) fn along(at: &Frame, was: &Frame, now: &Frame) -> Option<Frame> {
    Some(Pose::from(at).carried(Pose::from(was), Pose::from(now))?.frame)
}
