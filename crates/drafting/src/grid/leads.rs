//! What stands on a line of the grid goes along when the line does (V228). It is found when the line moves and not kept: a solid stands
//! on a line where it is centred on it and does not reach the lines beside it. So a post and a wall go, and a slab over
//! three lines stays, though its middle lies on one.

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
use ludwig_book::outline;
use ludwig_book::places::PartPlace;
use ludwig_book::solids::said;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::{Point2, Point3};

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
    let with = shifted(cx, &|part, place| goes(book, was, &now, part, place)).map_err(Stuck::Solid)?;
    if !with.parts.is_empty() {
        cx.notes.push(format!("takes along {}", said(with.parts.iter().copied(), true)));
    }
    if !with.locked.is_empty() {
        cx.notes.push(format!("stays, for its layer is locked: {}", said(with.locked.iter().copied(), true)));
    }
    edits.extend(with.edits);
    Ok(edits)
}

/// The outlines of what would go along, where it would stand on the plan in hand.
pub(super) fn seen(cx: &Cx, was: &GridDef, now: &GridDef, plan: &Frame) -> Vec<[Point2; 2]> {
    let to = |part: &Part, place: &PartPlace| goes(cx.book, was, now, part, place);
    let [parts, _] = going(cx, &to);
    let mut all = Vec::new();
    for part in parts {
        for place in part.def.places.iter() {
            let ends = to(part, place).and_then(|to| {
                Some([
                    plan.from_world(place.frame.to_world(Point2::ORIGIN)?)?,
                    plan.from_world(to.to_world(Point2::ORIGIN)?)?,
                ])
            });
            let Some([from, to]) = ends else { continue };
            for path in outlines(cx, (part, Some(place.id))) {
                let ring = outline::points(&path);
                all.extend(ring.windows(2).map(|side| [side[0] + (to - from), side[1] + (to - from)]));
            }
        }
    }
    all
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
    let [from, to] = [was, now].map(|def| def.frame());
    stands.then_some(())?;
    let frame = along(&place.frame, &from, &to)?;
    let (Frame::Plane { origin, u, v }, Frame::Plane { u: x, v: y, .. }) = (frame, to) else { return None };
    Some(Frame::Plane { origin: origin + x * by[0] + y * by[1], u, v })
}

/// The line of the row on which it stands.
fn on<'a>(book: &Book, def: &'a GridDef, row: Row, part: &Part, place: &PartPlace) -> Option<&'a GridLine> {
    let Frame::Plane { origin, u, v } = def.frame() else { return None };
    let way = if row == Row::Across { u } else { v };
    let zero = (origin - Point3::default()).dot(way);
    let [low, high] = extent::along(book, part, &place.frame, way)?.map(|at| at - zero);
    let (lines, near) = (def.row(row), TOL.mm());
    let i = lines.iter().position(|l| (l.place - (low + high) / 2.0).abs() <= near)?;
    let free = lines[..i].last().is_none_or(|l| l.place < low - near)
        && lines.get(i + 1).is_none_or(|l| l.place > high + near);
    free.then_some(&lines[i])
}
