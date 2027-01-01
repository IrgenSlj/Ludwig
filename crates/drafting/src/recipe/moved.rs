//! Where a run is now that a person took all of it somewhere else (3.16 c). The project says it itself, by whichever way it was moved: most
//! of what the run made went by one same motion from where the recipe puts it.

use crate::extrude::laid;
use crate::transform::rotation;
use ludwig_book::frame::Frame;
use ludwig_book::model::{Body, Book, Item, ItemId, PartId, Sheet, SheetId};
use ludwig_book::places::Pose;
use ludwig_book::section;
use ludwig_book::used::UseDef;
use ludwig_sketchbook::{Point2, Vec2};

/// So near are two motions one, in mm and in degrees: each was reckoned from another thing.
const NEAR: f64 = 1e-6;

/// Two points of what has no others.
const AXIS: [Point2; 2] = [Point2::ORIGIN, Point2::new(1.0, 0.0)];

/// Turned about 0,0 of the drawing by so many degrees, then moved, and lifted.
#[derive(Clone, Copy)]
struct Went {
    degrees: f64,
    by: Vec2,
    rise: f64,
}

/// A point of a thing and two ways square to each other, each seen from the drawing of the run: across, up and towards the eye.
type Stands = ([f64; 3], [[f64; 3]; 2]);

/// The run where its things are, if that is elsewhere. `pairs` has each of them as the project calls it and as `was` does, which ran it
/// where it was.
pub(super) fn moved<'a>(
    book: &Book,
    was: &Book,
    used: &UseDef,
    pairs: impl Iterator<Item = (&'a str, &'a str)>,
) -> Option<UseDef> {
    let on = book.sheet(&used.on).and_then(section::zero)?;
    let went = |(mine, was_id): (&str, &str)| went(stands(was, was_id, &on)?, stands(book, mine, &on)?);
    let all: Vec<Went> = pairs.filter_map(went).collect();
    // One that more than half agree on is left over when each other one takes one of them away.
    let (mut most, mut left) = (*all.first()?, 0_usize);
    for went in &all {
        match most.is(went) {
            true => left += 1,
            false if left == 0 => (most, left) = (*went, 1),
            false => left -= 1,
        }
    }
    let agree = all.iter().filter(|went| most.is(went)).count();
    if agree * 2 <= all.len() || most.is(&Went { degrees: 0.0, by: Vec2::ZERO, rise: 0.0 }) {
        return None;
    }
    let turned = rotation(Point2::ORIGIN, most.degrees).map_or(used.at, |turn| turn.point(used.at));
    let at = turned + most.by;
    let degrees = (used.degrees + most.degrees).rem_euclid(360.0);
    Some(UseDef {
        at: Point2::new(tidy(at.x), tidy(at.y)),
        degrees: if 360.0 - degrees < NEAR { 0.0 } else { tidy(degrees) },
        rise: tidy(used.rise + most.rise),
        ..used.clone()
    })
}

/// Without what is left of a number after it was reckoned.
fn tidy(n: f64) -> f64 {
    (n * 1e7).round() / 1e7
}

impl Went {
    fn is(&self, other: &Self) -> bool {
        let apart = (self.degrees - other.degrees).rem_euclid(360.0);
        apart.min(360.0 - apart) < NEAR && (self.by - other.by).length() < NEAR && (self.rise - other.rise).abs() < NEAR
    }
}

/// The motion in the plane of the drawing, and square to it, that takes the one to the other; none where no such motion does.
fn went((from, ways): Stands, (to, others): Stands) -> Option<Went> {
    let flat = |w: [f64; 3]| Vec2::new(w[0], w[1]);
    // Of two ways square to each other one lies well in the plane.
    let n = usize::from(flat(ways[1]).length() > flat(ways[0]).length());
    let (a, b) = (flat(ways[n]), flat(others[n]));
    let degrees = a.cross(b).atan2(a.dot(b)).to_degrees();
    let turn = rotation(Point2::ORIGIN, degrees);
    let turned = |w: [f64; 3]| turn.as_ref().map_or(flat(w), |turn| turn.vector(flat(w)));
    let same = |(a, b): (&[f64; 3], &[f64; 3])| (turned(*a) - flat(*b)).length() < NEAR && (a[2] - b[2]).abs() < NEAR;
    let by = flat(to) - turned(from);
    ways.iter().zip(&others).all(same).then_some(Went { degrees, by, rise: to[2] - from[2] })
}

fn stands(book: &Book, id: &str, on: &Frame) -> Option<Stands> {
    if let Some(part) = book.part(&PartId(id.into())) {
        let place = part.def.places.first().filter(|_| !part.meta.deleted)?;
        // It is moved by its lines, and its place by what they can't tell, as how high it stands.
        let lines = part.def.drawn().filter_map(|id| held(line(book, id)?.1)).next();
        return seen(&place.pose.frame, lines.unwrap_or(AXIS), on);
    }
    if let Some(sheet) = book.sheet(&SheetId(id.into())) {
        let frame = section::zero(sheet).filter(|_| !sheet.head.meta.deleted)?;
        return seen(&frame, AXIS, on);
    }
    let (sheet, item) = line(book, &ItemId(id.into()))?;
    seen(&section::plane_of(sheet, item).filter(|_| !item.meta.deleted)?, held(item)?, on)
}

fn line<'a>(book: &'a Book, id: &ItemId) -> Option<(&'a Sheet, &'a Item)> {
    book.sheets.iter().find_map(|sheet| Some((sheet, sheet.item(id)?)))
}

/// Two points that tell where a line or another item lies. A circle has no other than its middle, so it tells of no turn.
fn held(item: &Item) -> Option<[Point2; 2]> {
    let Body::Path(_) = item.body else {
        return Some(AXIS.map(|p| item.place.apply(p)));
    };
    let path = laid(item)?;
    if path.circle().is_some() {
        return None;
    }
    Some([path.start(), path.spans().next()?.to()])
}

/// What these two points of a plane are, seen from `on`.
fn seen(plane: &Frame, [a, b]: [Point2; 2], on: &Frame) -> Option<Stands> {
    let (to, x, y, z) = Pose::from(on).axes()?;
    let (_, u, v, _) = Pose::from(plane).axes()?;
    let along = (b - a) * (1.0 / (b - a).length());
    let across = along.perp();
    let of = |w: ludwig_book::Vec3| [w.dot(x), w.dot(y), w.dot(z)];
    let way = |w: Vec2| of(u * w.x + v * w.y);
    Some((of(plane.to_world(a)? - to), [way(along), way(across)]))
}
