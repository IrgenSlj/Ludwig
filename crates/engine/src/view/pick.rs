//! What a click on a view of the solids meets: the face under the pointer, and in a look that paints no faces each solid that lies
//! there, one behind the other (V448). What a face hides is told beside it, for Tab (V511).

use super::{Parts, Sight, View};
use crate::solids::{Shape, Stood};
use ludwig_book::model::PartId;
use ludwig_book::places::PlaceId;
use ludwig_geometry::DVec3;
use ludwig_geometry::placement::Placement;
use ludwig_math::sorted::sort_by;

/// What is under a point of the screen: a part, at which of its places, and which face of its solid.
#[derive(Clone, Debug, PartialEq)]
pub struct Pick {
    pub part: PartId,
    pub place: PlaceId,
    /// In the mesh's order: [`Shape::faces`] has its name. None where a line of the solid is met beside its faces ([`View::under`]).
    pub face: Option<usize>,
    /// Where on it, in the model.
    pub at: DVec3,
    /// The way out of the solid there, one long; on a cut, and beside the faces, the way to the eye.
    pub out: DVec3,
}

/// Lines no farther apart than this on the screen, px, are as near the pointer.
const ALIKE: f64 = 0.5;

impl View {
    /// Whether it paints no faces from now on: then none hides a place, a line or a solid behind it.
    pub fn bare(&mut self, bare: bool) {
        self.bare = bare;
    }

    /// The nearest face under a point of the screen.
    pub fn pick(&self, parts: &Parts, at: [f64; 2]) -> Option<Pick> {
        let ray = self.ray(at);
        let met = standing(parts).filter_map(|(id, shape, stood)| {
            let met = ray.meets(shape, &stood.at)?;
            Some((met.height, id, stood.id, met))
        });
        let (_, id, place, met) = met.reduce(|a, b| if b.0 > a.0 { b } else { a })?;
        Some(ray.pick(id, place, &met))
    }

    /// Every solid whose face lies under a point of the screen, each once, the nearest to the eye first, whether another hides it or not.
    pub fn all_under(&self, parts: &Parts, at: [f64; 2]) -> Vec<Pick> {
        let ray = self.ray(at);
        let met = standing(parts).filter_map(|(id, shape, stood)| {
            let met = ray.meets(shape, &stood.at)?;
            Some((met.height, ray.pick(id, stood.id, &met)))
        });
        let mut all: Vec<(f64, Pick)> = met.collect();
        sort_by(&mut all, |(a, _), (b, _)| b.total_cmp(a));
        all.into_iter().map(|(_, pick)| pick).collect()
    }

    /// The solids that a click goes down through, each once, in the order it takes them. Where faces are painted there is one, whose face
    /// is met. Where none are ([`View::bare`]) those with a line no farther than `px` come first, the nearest on the screen before the
    /// others, then those whose face lies there, the nearest to the eye before the others.
    pub fn under(&self, parts: &Parts, at: [f64; 2], px: f64) -> Vec<Pick> {
        if !self.bare {
            return self.pick(parts, at).into_iter().collect();
        }
        let ray = self.ray(at);
        let mut all: Vec<([f64; 2], Pick)> = Vec::new();
        for (id, shape, stood) in standing(parts) {
            let (met, line) = (ray.meets(shape, &stood.at), self.line_near(shape, &stood.at, at, px));
            let off = line.map_or(f64::INFINITY, |(off, _)| (off / ALIKE).round());
            let pick = match (met, line) {
                (Some(met), _) => ray.pick(id, stood.id, &met),
                (None, Some((_, at))) => Pick { part: id.clone(), place: stood.id, face: None, at, out: ray.eye },
                (None, None) => continue,
            };
            all.push(([off, -(pick.at - ray.through).dot(ray.eye)], pick));
        }
        sort_by(&mut all, |([a, b], _), ([c, d], _)| a.total_cmp(c).then(b.total_cmp(d)));
        all.into_iter().map(|(_, pick)| pick).collect()
    }

    /// How far from `at` on the screen the nearest line of a solid is painted, no farther than `px`, and the place on it.
    fn line_near(&self, shape: &Shape, stands: &Placement, at: [f64; 2], px: f64) -> Option<(f64, DVec3)> {
        if !self.near(shape, stands, at, px) {
            return None;
        }
        let place = |p: [f32; 3]| stands.transform_point(DVec3::from(p.map(f64::from)));
        let runs = shape.mesh.edges.iter().flat_map(|run| run.windows(2));
        let near = runs.filter_map(|ends| {
            let on = self.nearest_between(place(ends[0]), place(ends[1]), at)?;
            Some((self.gap(on, at, px)?, on))
        });
        near.min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// The line of sight through a point of the screen.
    fn ray(&self, at: [f64; 2]) -> Ray {
        let Sight { through, eye, away, .. } = self.sight(at);
        // How far a face on the way to the eye may lie.
        let reach = away.map_or(f64::INFINITY, |away| away * (1.0 - self.begins()));
        // A solid that the cut goes through there is met on the cut.
        let cut = self.until(through, eye);
        Ray { through, eye, reach: cut.map_or(reach, |cut| cut.min(reach)), open: cut.is_some() }
    }
}

/// Every solid that a hand can take, at each of its places.
fn standing(parts: &Parts) -> impl Iterator<Item = (&PartId, &Shape, &Stood)> {
    let made = parts.iter().filter_map(|(id, made)| Some((id, made.as_ref().ok()?)));
    made.flat_map(|(id, placed)| placed.taken().map(move |stood| (id, &*placed.shape, stood)))
}

/// A line of sight.
struct Ray {
    through: DVec3,
    /// The way to the eye, and how far along it a face is still seen.
    eye: DVec3,
    reach: f64,
    /// Whether that is a cut, where the inside of a solid is met too.
    open: bool,
}

/// Where it meets a solid first: how far towards the eye, which face that is, and the way out of the solid there.
struct Met {
    height: f64,
    face: usize,
    out: DVec3,
}

impl Ray {
    fn pick(&self, part: &PartId, place: PlaceId, met: &Met) -> Pick {
        let at = self.through + self.eye * met.height;
        Pick { part: part.clone(), place, face: Some(met.face), at, out: met.out }
    }

    /// Where it meets the solid of this shape that stands there. Worked out in the solid's own coordinates.
    fn meets(&self, shape: &Shape, stands: &Placement) -> Option<Met> {
        let own = stands.basis().transpose();
        let (from, eye) = (own * (self.through - stands.origin()), own * self.eye);
        let mesh = &shape.mesh;
        let point = |i: u32| DVec3::from(mesh.positions[i as usize].map(f64::from)) - from;
        let height = |t: &[u32; 3]| {
            let [a, b, c] = t.map(point);
            // Twice the triangle's area as seen, by the corner across from each side; a face looking away is behind, or the solid is cut
            // before it.
            let whole = (b - a).cross(c - a).dot(eye);
            let share = [b.cross(c), c.cross(a), a.cross(b)].map(|side| side.dot(eye));
            let inside = (whole > 0.0 || self.open && whole < 0.0) && share.iter().all(|s| *s * whole.signum() >= 0.0);
            inside.then(|| ((a * share[0] + b * share[1] + c * share[2]).dot(eye) / whole, whole < 0.0))
        };
        let seen = |t| height(t).filter(|(h, _)| *h < self.reach);
        let met = mesh.triangles.iter().enumerate().filter_map(|(i, t)| Some((seen(t)?, i)));
        let ((height, away), triangle) = met.reduce(|a, b| if b.0.0 > a.0.0 { b } else { a })?;
        let height = if away { self.reach } else { height };
        let [a, b, c] = mesh.triangles[triangle].map(point);
        let out = if away { eye } else { (b - a).cross(c - a).normalize_or(eye) };
        let face = mesh.face_starts.partition_point(|&start| start as usize <= triangle).checked_sub(1)?;
        Some(Met { height, face, out: stands.basis() * out })
    }
}
