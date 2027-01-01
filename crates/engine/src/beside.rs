//! What one part stands beside: every part it clashes with, and how near the nearest of the others is. Measured on the
//! solids where they stand, each time it is asked.

use ludwig_book::model::{PartId, PlaceId};
use ludwig_book::section::Built;
use ludwig_geometry::DVec3;
pub use ludwig_geometry::kernel::Standing;
use ludwig_geometry::placement::Placement;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::RESOLUTION;

use crate::region::Refusal;
use crate::solids::{Shape, Solids};

/// Another part, or another place of the same one, and how it stands to the part that was asked about.
#[derive(Clone, Debug, PartialEq)]
pub struct Beside {
    pub part: PartId,
    pub place: PlaceId,
    pub how: Standing,
}

/// The box a shape fills in the world, at one of its places.
fn room(shape: &Shape, at: &Placement) -> [DVec3; 2] {
    let ends = [shape.measures.min, shape.measures.max].map(DVec3::from_array);
    let corner = |i: usize| at.basis() * DVec3::new(ends[i & 1].x, ends[i >> 1 & 1].y, ends[i >> 2].z) + at.origin();
    (1..8).map(corner).fold([corner(0); 2], |[low, high], p| [low.min(p), high.max(p)])
}

fn apart([a, b]: [DVec3; 2], [c, d]: [DVec3; 2]) -> f64 {
    (c - b).max(a - d).max(DVec3::ZERO).length()
}

impl Solids {
    /// Everything that a part, at one of its places, clashes with or cannot be judged against, and then the one nearest to it
    /// among the rest.
    pub fn beside(&mut self, part: &PartId, place: PlaceId) -> Result<Vec<Beside>, Refusal> {
        let all = self.standing();
        let solid = |id: &PartId| self.part(id).and_then(|p| p.as_ref().ok());
        let shape = |id: &PartId| solid(id).map(|p| p.shape.clone());
        let own = solid(part).and_then(|p| Some((p.shape.clone(), *p.at(place)?)));
        let Some((own, here)) = own else { return Err(Refusal::new("no_part", "there is no such solid")) };
        let around = room(&own, &here);
        let mut others = Vec::new();
        for (id, _, places) in &all {
            let Some(shape) = shape(id) else { continue };
            for s in places.iter().filter(|s| id != part || s.id != place) {
                others.push((apart(around, room(&shape, &s.at)), id.clone(), s.id, s.at));
            }
        }
        sort_by(&mut others, |a, b| a.0.total_cmp(&b.0));
        let (mut found, mut nearest): (Vec<Beside>, Option<(f64, Beside)>) = (Vec::new(), None);
        for (least, id, place, at) in others {
            // What is farther off than the nearest neither clashes nor comes nearer.
            if nearest.as_ref().is_some_and(|(d, _)| least > *d) {
                break;
            }
            let how = self.stand([(part, &here), (&id, &at)])?;
            let far = match how {
                Standing::Apart { distance, .. } => distance,
                Standing::Touching { .. } => 0.0,
                Standing::Clashing { .. } | Standing::Unjudged(_) => {
                    found.push(Beside { part: id, place, how });
                    continue;
                }
            };
            if nearest.as_ref().is_none_or(|(d, _)| far < *d) {
                nearest = Some((far, Beside { part: id, place, how }));
            }
        }
        found.extend(nearest.map(|n| n.1));
        Ok(found)
    }

    /// The other parts that touch any of `these` solids or share room with them, in the book's order; the first few.
    pub(crate) fn against(&mut self, these: &[(PartId, PlaceId)]) -> Vec<PartId> {
        let stands = |solids: &Self, id: &PartId, place| {
            let placed = solids.part(id)?.as_ref().ok()?;
            let at = *placed.at(place)?;
            Some((id.clone(), at, room(&placed.shape, &at)))
        };
        let own: Vec<_> = these.iter().filter_map(|(id, place)| stands(self, id, *place)).collect();
        let all = if own.is_empty() { Vec::new() } else { self.standing() };
        let mut found = Vec::new();
        for (id, _, places) in all.iter().filter(|(id, ..)| !these.iter().any(|(this, _)| this == id)) {
            let near = places.iter().filter_map(|s| stands(self, id, s.id)).collect::<Vec<_>>();
            let pairs = near.iter().flat_map(|(_, at, other)| {
                own.iter().filter(move |(.., room)| apart(*room, *other) <= RESOLUTION).map(move |one| (at, one))
            });
            for (at, (this, here, _)) in pairs {
                // What cannot be judged meets it too.
                if !matches!(self.stand([(this, here), (id, at)]), Ok(Standing::Apart { .. })) {
                    found.push(id.clone());
                    break;
                }
            }
            if found.len() == Built::AGAINST {
                break;
            }
        }
        found
    }
}
