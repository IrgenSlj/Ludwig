//! A solid on every crossing of the building's grid (V228), its middle on each. One that stands on none, for it was drawn beside
//! the grid, goes to the nearest first, so none is left over.

use super::{NONE, leads};
use crate::refs::TOL;
use crate::solids::Fault;
use crate::solids::shift::given;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::grid::Row;
use ludwig_book::model::Part;
use ludwig_book::places::Places;
use ludwig_plane::array::MOST;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::Cx;

/// The places the solid would have, the ones it has first.
fn every(cx: &Cx, part: &Part) -> Result<Places, Fault> {
    let def = &cx.book.live_grid().ok_or(Fault::Figure(NONE))?.def;
    let middle = |frame: &Frame| {
        let mid = |row| leads::span(cx.book, def, row, part, frame).map(|[low, high]| (low + high) / 2.0);
        Some(Point2::new(mid(Row::Across)?, mid(Row::Up)?))
    };
    let middles: Option<Vec<Point2>> = part.def.places.iter().map(|p| middle(&p.frame)).collect();
    let middles = middles.ok_or(Fault::Figure("the drawing does not give the middle of the solid"))?;
    let (Some(first), Some(&from)) = (part.def.places.first(), middles.first()) else { return Err(Fault::Outside) };
    let mut free: Vec<Point2> = Vec::new();
    for a in &def.across {
        free.extend(def.up.iter().map(|b| Point2::new(a.place, b.place)));
    }
    let all = free.len();
    free.retain(|at| middles.iter().all(|mid| (*at - *mid).length() > TOL.mm()));
    if free.is_empty() {
        return Err(Fault::Figure("it stands on every crossing already"));
    }
    if middles.len() + free.len() > MOST {
        return Err(Fault::Figure("a solid stands in at most 10,000 places"));
    }
    let to = |at: Point2| leads::stepped(&first.frame, def, at - from).ok_or(Fault::Outside);
    let mut places = part.def.places.clone();
    if free.len() == all {
        let far = |i: usize| (free[i] - from).length();
        let near = free.remove((1..all).fold(0, |best, i| if far(i) < far(best) { i } else { best }));
        let near = to(near)?;
        places = places.carried(|p| Some(if p.id == first.id { near } else { p.frame })).ok_or(Fault::Outside)?;
    }
    for at in free {
        places.add(to(at)?);
    }
    Ok(places)
}

/// The solid stands on every crossing.
pub(crate) fn stood(cx: &mut Cx, part: &Part) -> Result<Vec<Edit>, Fault> {
    let places = every(cx, part)?;
    cx.notes.push(format!("stands {} in {} places", part.def.name, places.len()));
    given(cx, vec![(part, places, None)])
}

/// Its outline on every crossing, as the plan in hand would show it.
pub(crate) fn seen(cx: &Cx, part: &Part, plan: &Frame) -> Vec<[Point2; 2]> {
    let (Ok(places), Some(first)) = (every(cx, part), part.def.places.first()) else { return Vec::new() };
    places.iter().flat_map(|to| leads::outline(cx, part, first, &to.frame, plan)).collect()
}
