//! Solids made larger or smaller along the axes of the figure in hand (T11): along its figure the lines of a solid get other
//! sizes, square to it its depth.

use super::change::{Change, Going, Planned, Which, changed, drawn, going, inside, lines, picks, placed, which};
use super::places::seen_from;
use super::sized::{Figure, Seen, Space};
use super::{Fault, Taken, places, with_tools};
use crate::extrude;
use crate::sizes::{By, Sizes};
use ludwig_book::edit::Edit;
use ludwig_book::extent;
use ludwig_book::frame::Frame;
use ludwig_book::part::{Definition, How, axis};
use ludwig_book::placed::is_outlines;
use ludwig_book::places::{PartPlace, Pose};
use ludwig_sketchbook::tool::{Cx, Edge};
use ludwig_sketchbook::{Dir2, Point2, Point3};

const LEANS: &str = "it would lean over: it takes one size all ways";
const TURNED: &str = "its places lie turned to one another: pick one of them";

/// The edits that make the solids so many times their size along the axes of the figure in hand.
pub(crate) fn scaled(cx: &mut Cx, taken: &[Taken], sizes: &Sizes, how: Which) -> Result<Vec<Edit>, Fault> {
    let (_, figure) = extrude::figure(cx).map_err(Fault::Figure)?;
    let space = Space::of(sizes, &figure).ok_or(Fault::Outside)?;
    let linked = taken.iter().map(|(part, _)| *part).filter(|part| which(taken, part, how) == Which::Linked);
    with_tools(cx, &linked.collect::<Vec<_>>())?;
    let going = going(cx, taken, Change::Size(space), how)?;
    let made = changed(cx, &going)?;
    made.told(cx, taken, how, if how == Which::Copy { "scales a copy of" } else { "scales" });
    if made.keeps {
        cx.notes.push("a wall's thickness and a rim keep their size".into());
    }
    Ok(made.edits)
}

/// What the same is for the lines of another drawing, whose heights count from `zero`. `None` where it would lean them out of their
/// plane.
pub(crate) fn on(sizes: &Sizes, zero: &Frame, figure: &Frame) -> Option<By> {
    Some(Space::of(sizes, figure)?.seen(Pose::from(zero))?.lines())
}

/// The point that solids are scaled from where none is said: their middle on the figure in hand, as high as their foot.
pub(crate) fn foot(cx: &Cx, taken: &[Taken]) -> Option<(Point2, f64)> {
    let (_, figure) = extrude::figure(cx).ok()?;
    let Frame::Plane { origin, u, v } = figure else { return None };
    let up = u.cross(v);
    let low = |place: &PartPlace, part| Some(extent::along(cx.book, part, place.pose, up)?[0]);
    let mut foot = f64::INFINITY;
    for &(part, only) in taken {
        for place in places((part, only)) {
            foot = foot.min(low(place, part)?);
        }
    }
    let high = foot - (origin - Point3::ORIGIN).dot(up);
    Some((super::middle(cx, taken, &figure)?, high)).filter(|_| high.is_finite())
}

/// How a solid is made when it has its new sizes.
pub(super) fn planned(cx: &Cx, of: &Going, space: &Space, before: &[Planned]) -> Result<Planned, Fault> {
    let grows = seen(of, space, &of.def)?.grows();
    let (figure, was) = placed(cx, of, of.which != Which::Linked && grows)?;
    let seen = seen(of, space, &was)?;
    let mut def = was.clone();
    let about = about(&figure, &was, of, space, &seen, before).ok_or(Fault::Outside)?;
    let by = seen.made(&figure, &mut def, about).map_err(|why| of.refused(why))?;
    let step = |p: &PartPlace| {
        let seen = if of.is_picked(p) { space.seen(p.pose)? } else { seen };
        seen.step(p.pose, about)
    };
    def.places = was.places.mapped(step).filter(|all| all.iter().all(inside)).ok_or(Fault::Outside)?;
    let lines = lines(cx, of, &figure, &was, |line| by.of(&was, line))?;
    Ok(Planned { def, even: seen.even().is_some(), about, lines })
}

/// The scale as the lines of a solid see it at the first of the places it is said of, and so at each other of them.
fn seen(of: &Going, space: &Space, def: &Definition) -> Result<Seen, Fault> {
    let mut all = def.places.iter().filter(|p| of.is_picked(p)).map(|p| p.pose);
    let see = |at: Pose| space.seen(at).ok_or_else(|| of.refused(LEANS));
    let first = see(all.next().ok_or(Fault::Outside)?)?;
    for at in all {
        if !see(at)?.as_much(&first) {
            return Err(of.refused(TURNED));
        }
    }
    Ok(first)
}

/// The point of its figure that stays: where the scale has it for a solid that stands as it is drawn, so its lines go as it does;
/// else one amid its lines, which then stay about where they are on the drawing.
fn about(
    figure: &Figure,
    def: &Definition,
    of: &Going,
    space: &Space,
    seen: &Seen,
    before: &[Planned],
) -> Option<Point2> {
    if matches!(def.how, How::Pipe(_)) {
        return Some(Point2::ORIGIN);
    }
    let first = Planned::first(def);
    if let Some(same) = before.iter().find(|p| p.def.of == def.of && Planned::first(&p.def) == first) {
        return Some(same.about);
    }
    match def.places.iter().find(|p| figure.laid.is_some() || drawn(figure.sheet, p.pose)) {
        Some(place) if of.is_picked(place) => Some(space.seen(place.pose)?.stays),
        Some(_) => Some(seen.stays),
        None => {
            let How::Turn(turn) = &def.how else { return figure.middle(def) };
            // On the axis, which stays the line it is then; on a sheet of shapes it goes through zero.
            let [a, b] = axis(figure.sheet.item(&turn.about.item)?, turn.about.span)?;
            let near = if is_outlines(figure.sheet) { Point2::ORIGIN } else { figure.middle(def)? };
            let way = Dir2::new(b - a)?.vec();
            Some(a + way * (near - a).dot(way))
        }
    }
}

/// The edges of the solids as they are then, for who scales them by hand.
pub(crate) fn edges(cx: &Cx, taken: &[Taken], sizes: &Sizes, how: Which) -> Vec<Edge> {
    let shown = || {
        let (_, figure) = extrude::figure(cx).ok()?;
        let space = Space::of(sizes, &figure)?;
        let mut all = Vec::new();
        for (i, (part, _)) in taken.iter().enumerate() {
            if taken[..i].iter().any(|(p, _)| p.meta.id == part.meta.id) {
                continue;
            }
            let (picked, all_of_it) = (picks(taken, part), which(taken, part, how) == Which::Linked);
            let first = picked.first().and_then(|id| part.def.places.find(*id)).map(|p| p.pose);
            let axes = |at: &PartPlace| {
                let by = match first {
                    Some(first) if !picked.contains(&at.id) => space.carried(first, at.pose)?,
                    _ => space,
                };
                let (origin, u, v, z) = at.pose.axes()?;
                Some((by.point(origin), by.vector(u), by.vector(v), by.vector(z)))
            };
            let goes = |at: &&PartPlace| all_of_it || picked.is_empty() || picked.contains(&at.id);
            all.extend(seen_from(cx, part, part.def.places.iter().filter(goes), axes));
        }
        Some(all)
    };
    shown().unwrap_or_default()
}
