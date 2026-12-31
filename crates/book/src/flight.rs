//! A stair is one thing, though its steps are one part in many places and its landing or winders are parts beside it: the steps of a
//! flight follow one another in their part and each is higher than the one before, and the outlines of the parts are one group.

use crate::about::Role;
use crate::facts::Question;
use crate::model::{Book, Part, PartId};
use crate::places::PlaceId;
use ludwig_math::vec::Point2;

fn high(part: &Part, at: usize) -> Option<f64> {
    part.def.places.get(at)?.frame.to_world(Point2::ORIGIN).map(|p| p.z)
}

/// The places of a part, cut where the next one is not higher: a copy of a stair begins at its foot again.
fn flights(part: &Part) -> Vec<Vec<PlaceId>> {
    let mut all: Vec<Vec<PlaceId>> = Vec::new();
    for (at, place) in part.def.places.iter().enumerate() {
        let climbs = at > 0 && high(part, at) > high(part, at - 1);
        match all.last_mut().filter(|_| climbs) {
            Some(flight) => flight.push(place.id),
            None => all.push(vec![place.id]),
        }
    }
    all
}

/// The solids that are one stair with this one, itself among them; alone where it is of no stair.
pub fn whole(book: &Book, id: &PartId, place: PlaceId) -> Vec<(PartId, PlaceId)> {
    let alone = || vec![(id.clone(), place)];
    let stair = Question::from(Some(Role::Stair));
    let is = |p: &&Part| !p.meta.deleted && stair.holds(book, p, None);
    let Some(part) = book.part(id).filter(is) else { return alone() };
    let Some(nth) = flights(part).iter().position(|f| f.contains(&place)) else { return alone() };
    let tied = |p: &Part| {
        let item = book.sheet(&p.def.of).and_then(|s| s.item(&p.def.outline));
        item.and_then(|i| i.tied.clone())
    };
    let group = tied(part);
    let one = |p: &&Part| p.meta.id == part.meta.id || group.is_some() && p.def.of == part.def.of && tied(p) == group;
    let mut all = Vec::new();
    for of in book.parts.iter().filter(is).filter(one) {
        let steps = flights(of).into_iter().nth(nth).unwrap_or_default();
        all.extend(steps.into_iter().map(|step| (of.id(), step)));
    }
    // Its opening in the floor over it goes along: it is drawn in the same group (V402).
    let opening = Question::from(Some(Role::Opening));
    let own = |p: &&Part| nth == 0 && !p.meta.deleted && opening.holds(book, p, None) && one(p);
    all.extend(book.parts.iter().filter(own).filter_map(|p| Some((p.id(), p.def.places.first()?.id))));
    all
}
