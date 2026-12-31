//! What a window drawn over a 3D view takes (V219), by the drawing's own rule ([`Window`]): drawn to the right the solids that
//! show wholly inside it, drawn to the left every one it touches. A solid behind another one is taken as well.

use crate::solids::{Placed, Shape};
use crate::view::{Parts, View};
use ludwig_book::hit::{Take, Window};
use ludwig_book::model::PartId;
use ludwig_book::places::PlaceId;
use ludwig_geometry::DVec3;
use ludwig_geometry::placement::Placement;
use ludwig_math::vec::Point2;

impl View {
    /// The solids it takes, each at its place, in the order of the parts. `window` is in px of the view.
    pub fn within(&self, parts: &Parts, window: &Window) -> Vec<(PartId, PlaceId)> {
        let made = parts.iter().filter_map(|(id, made)| Some((id, made.as_ref().ok()?)));
        let mut taken = Vec::new();
        for (id, placed @ Placed { shape, .. }) in made {
            taken.extend(placed.taken().filter(|s| self.takes(window, shape, &s.at)).map(|s| (id.clone(), s.id)));
        }
        taken
    }

    fn takes(&self, window: &Window, shape: &Shape, stands: &Placement) -> bool {
        // Where a point shows; one behind the eye does not.
        let show = |p: &[f32; 3]| {
            let at = stands.transform_point(DVec3::from(p.map(f64::from)));
            self.in_front(at).then(|| self.screen(at)).map(|[x, y]| Point2::new(x, y))
        };
        // Without its faces a solid is touched at its lines.
        if self.bare && window.take() == Take::Touch {
            let mut lines = shape.mesh.edges.iter().flat_map(|run| run.windows(2));
            return lines.any(|ends| show(&ends[0]).zip(show(&ends[1])).is_some_and(|(a, b)| window.takes(&[a, b])));
        }
        let shown: Vec<Option<Point2>> = shape.mesh.positions.iter().map(show).collect();
        match window.take() {
            Take::Inside => shown.iter().all(|p| p.is_some_and(|p| window.takes(&[p]))),
            Take::Touch => shape.mesh.triangles.iter().any(|t| {
                let [a, b, c] = t.map(|i| shown[i as usize]);
                a.zip(b).zip(c).is_some_and(|((a, b), c)| window.takes(&[a, b, c]))
            }),
        }
    }
}
