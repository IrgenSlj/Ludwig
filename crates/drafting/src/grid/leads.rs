//! What stands on a line of the grid goes along when the line does (V228). It is found when the line moves and not kept: a solid stands
//! on a line where it is centred on it and does not reach the lines beside it. So a post and a wall go, and a slab over
//! three lines stays, though its middle lies on one. Of these goes what is bound: what has a role in the building, or all, or nothing
//! (V236).

use super::held;
use crate::refs::TOL;
use crate::solids::Fault;
use crate::solids::outlines;
use crate::solids::shift::{along, going, shifted};
use ludwig_book::edit::Edit;
use ludwig_book::extent;
use ludwig_book::frame::Frame;
use ludwig_book::grid::{Grid, GridDef, GridLine, Row};
use ludwig_book::model::{Book, Part};
use ludwig_book::outline::points;
use ludwig_book::places::PartPlace;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::{Point2, Point3, Vec2};

/// Why a line does not move.
pub(super) enum Stuck {
    Held(GridLine),
    Solid(Fault),
}

impl Stuck {
    /// For the hand.
    pub fn short(&self) -> &'static str {
        match self {
            Stuck::Held(_) => "a line of the grid is held",
            Stuck::Solid(fault) => fault.short(),
        }
    }

    pub fn words(&self) -> String {
        match self {
            Stuck::Held(line) => held(line),
            Stuck::Solid(fault) => fault.words(),
        }
    }
}

/// The edits that make the grid `now`, with what stands on its lines, or the lines `alone`.
pub(super) fn moved(cx: &mut Cx, grid: &Grid, now: GridDef, alone: bool) -> Result<Vec<Edit>, Stuck> {
    let was = &grid.def;
    if now == *was {
        return Ok(vec![]);
    }
    let whole = (was.corner, was.turned) != (now.corner, now.turned);
    let stays = |line: &GridLine| {
        let mut there = now.across.iter().chain(&now.up).filter(|l| l.key == line.key);
        !whole && there.any(|l| !l.held || l.place == line.place)
    };
    if let Some(line) = was.across.iter().chain(&was.up).find(|l| l.held && !stays(l)) {
        return Err(Stuck::Held(line.clone()));
    }
    let mut edits = vec![Edit::SetGrid { id: grid.id(), def: now.clone() }];
    if alone {
        return Ok(edits);
    }
    let book = cx.book;
    let with = shifted(cx, &|part, place| goes(book, was, &now, part, place), &|_| None);
    edits.extend(with.map_err(Stuck::Solid)?);
    Ok(edits)
}

/// A solid that goes along, from the place it has to where that would be.
pub(super) struct Went<'a> {
    pub part: &'a Part,
    pub place: &'a PartPlace,
    pub to: Frame,
}

/// What would go along.
pub(super) fn went<'a>(cx: &Cx<'a>, was: &GridDef, now: &GridDef) -> Vec<Went<'a>> {
    let to = |part: &Part, place: &PartPlace| goes(cx.book, was, now, part, place);
    let mut all = Vec::new();
    for part in going(cx, &to, &|_| None).parts {
        let bound = part.def.places.iter().filter(|p| cx.book.bound(part, p));
        let there = bound.filter_map(|place| Some(Went { part, place, to: to(part, place)? }));
        all.extend(there.filter(|w| w.to != w.place.pose.frame));
    }
    all
}

/// The outlines of what would go along, where it would stand on the plan in hand.
pub(super) fn seen(cx: &Cx, was: &GridDef, now: &GridDef, plan: &Frame) -> Vec<[Point2; 2]> {
    went(cx, was, now).iter().flat_map(|w| outline(cx, w.part, w.place, &w.to, plan)).collect()
}

/// The outline of a solid at one of its places as the plan in hand shows it, but standing at `to`, which is not turned.
pub(super) fn outline(cx: &Cx, part: &Part, at: &PartPlace, to: &Frame, plan: &Frame) -> Vec<[Point2; 2]> {
    let rings = rings(cx, part, at, to, plan);
    rings.iter().flat_map(|ring| ring.windows(2).map(|side| [side[0], side[1]])).collect()
}

/// The same as closed rings.
pub(super) fn rings(cx: &Cx, part: &Part, at: &PartPlace, to: &Frame, plan: &Frame) -> Vec<Vec<Point2>> {
    let on = |frame: &Frame| plan.from_world(frame.to_world(Point2::ORIGIN)?);
    let (Some(from), Some(to)) = (on(&at.pose.frame), on(to)) else { return Vec::new() };
    let paths = outlines(cx, (part, Some(at.id)));
    paths.iter().map(|path| points(path).into_iter().map(|p| p + (to - from)).collect()).collect()
}

/// Where a solid's place goes when the grid that was becomes the one that is `now`; `None` where it stands on no line.
fn goes(book: &Book, was: &GridDef, now: &GridDef, part: &Part, place: &PartPlace) -> Option<Frame> {
    let mut by = [0.0; 2];
    let mut stands = false;
    for (i, row) in [Row::Across, Row::Up].into_iter().enumerate() {
        let Some(line) = on(book, was, row, part, place) else { continue };
        stands = true;
        let to = now.row(row).iter().find(|l| l.key == line.key);
        by[i] = to.map_or(0.0, |to| to.place - line.place);
    }
    stands.then_some(())?;
    let frame = along(&place.pose.frame, &was.frame(), &now.frame())?;
    stepped(&frame, now, Vec2::new(by[0], by[1]))
}

/// A frame so far across the grid and so far up it.
pub(super) fn stepped(frame: &Frame, def: &GridDef, by: Vec2) -> Option<Frame> {
    let (Frame::Plane { origin, u, v }, Frame::Plane { u: x, v: y, .. }) = (*frame, def.frame()) else { return None };
    Some(Frame::Plane { origin: origin + x * by.x + y * by.y, u, v })
}

/// How far a solid reaches along a row of the grid at one of its places, from the corner on.
pub(super) fn span(book: &Book, def: &GridDef, row: Row, part: &Part, at: &PartPlace) -> Option<[f64; 2]> {
    let Frame::Plane { origin, u, v } = def.frame() else { return None };
    let way = if row == Row::Across { u } else { v };
    let zero = (origin - Point3::default()).dot(way);
    Some(extent::along(book, part, at.pose, way)?.map(|at| at - zero))
}

/// The line of the row on which it stands.
fn on<'a>(book: &Book, def: &'a GridDef, row: Row, part: &Part, place: &PartPlace) -> Option<&'a GridLine> {
    let [low, high] = span(book, def, row, part, place)?;
    let (lines, near) = (def.row(row), TOL.mm());
    let i = lines.iter().position(|l| (l.place - (low + high) / 2.0).abs() <= near)?;
    let free = lines[..i].last().is_none_or(|l| l.place < low - near)
        && lines.get(i + 1).is_none_or(|l| l.place > high + near);
    free.then_some(&lines[i])
}
