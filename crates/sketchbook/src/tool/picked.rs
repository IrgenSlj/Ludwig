//! How what is picked shows on a drawing: its own lines in the colour of picking, the same in every view (V433, V437). What has no line
//! there to colour, a picture or a solid that the drawing does not show, has a dashed box.

use super::Things;
use super::points::Marks;
use crate::Vec2;
use ludwig_book::cache::{Cache, Derived};
use ludwig_book::hit::Bounds;
use ludwig_book::model::{Body, Book, Item, SheetId};
use ludwig_book::paint::{Geom, Part, Rgba, SELECT};
use ludwig_book::section;

/// Over a hatch or a fill the colour lets through what lies on it.
const THIN: Rgba = Rgba(SELECT.0 & !0xff | 0x80);

/// The parts that show these as picked on `sheet`, moved by `by`; their points too where it is given how many sheet units a px is
/// ([`super::points`]).
pub(crate) fn parts(
    book: &Book,
    sheet: &SheetId,
    picked: &Things,
    by: Vec2,
    points: Option<f64>,
    cache: &mut Cache,
) -> Vec<Part> {
    let Some(on) = book.sheet(sheet).filter(|_| !picked.is_empty()) else { return Vec::new() };
    let outlines = picked.outlines(book, sheet);
    let taken = |item: &Item| picked.items.iter().chain(&outlines).any(|id| id.0 == item.meta.id);
    let of_solid = |item: &Item| {
        !picked.solids.is_empty()
            && section::solid_of(on, item).is_some_and(|(part, place)| picked.has(&(part, Some(place))))
    };
    let mark = |on| Part { geom: Geom::Lit(on), colour: SELECT };
    let mut all = vec![mark(true)];
    let mut marks = Marks::default();
    let drawn = on.live().filter(|item| !item.stood);
    for item in drawn.filter(|item| taken(item) || picked.stands(on, item) || of_solid(item)) {
        lit(item, cache.get(book, sheet, item), by, &mut all);
        match points {
            None => {}
            Some(_) if picked.solids.is_empty() => marks.take(item),
            Some(_) if !section::hidden(on, item) => marks.take_solid(item),
            Some(_) => {}
        }
    }
    // None of them has a line here.
    if all.len() == 1 {
        all.clear();
    } else {
        all.push(mark(false));
    }
    let rest = picked.undrawn(book, sheet).boxes(book, sheet);
    all.extend(rest.into_iter().map(|b| boxed(b, by)));
    all.extend(points.and_then(|units_per_px| marks.parts(units_per_px, by)));
    all
}

/// All that these are on `sheet`, for a view that shows them.
pub(crate) fn bounds(book: &Book, sheet: &SheetId, picked: &Things, cache: &mut Cache) -> Option<Bounds> {
    let all = parts(book, sheet, picked, Vec2::ZERO, None, cache);
    Bounds::of(all.iter().filter(|p| !matches!(p.geom, Geom::Endless { .. })).flat_map(Part::points))
}

fn boxed(b: Bounds, by: Vec2) -> Part {
    Part { geom: Geom::Frame(Bounds { min: b.min + by, max: b.max + by }.ring()), colour: SELECT }
}

fn lit(item: &Item, derived: &Derived, by: Vec2, all: &mut Vec<Part>) {
    let covers = match &item.body {
        Body::Image(_) => true,
        Body::Note(n) => n.sticky.is_some(),
        _ => false,
    };
    if covers {
        return all.extend(derived.extent().map(|b| boxed(b, by)));
    }
    let colour = if matches!(item.body, Body::Hatch(_)) { THIN } else { SELECT };
    for part in &derived.parts {
        match &part.geom {
            // How the ink lies on the paper is no matter of a mark over it.
            Geom::Press(_) | Geom::Lit(_) | Geom::Lens { .. } => {}
            Geom::Image { corners, .. } => {
                all.push(Part { geom: Geom::Frame(corners.map(|c| c + by).to_vec()), colour: SELECT });
            }
            // Its outline, as paint in the colour of a selection would mix with what it marks.
            Geom::Dry(dry) => {
                let rings = dry.rings().into_iter().map(|r| r.into_iter().map(|p| p + by).collect()).collect();
                all.push(Part { geom: Geom::Stretches { rings, cut: dry.cut }, colour });
            }
            _ => all.push(Part { colour, ..part.moved(by) }),
        }
    }
}
