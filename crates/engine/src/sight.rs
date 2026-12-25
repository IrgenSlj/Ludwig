//! What a click in 3D takes: the line of sight under it, and the place on a solid that is near it, exact as the kernel has it.
//!
//! Corners, the middles of straight edges and the centres of round ones come first, the nearest of them on the screen; with
//! none in reach, the nearest place on an edge. What a face hides is not taken.

use crate::solids::{Placed, Stood};
use crate::view::{Parts, View};
use ludwig_geometry::DVec3;
use ludwig_geometry::kernel::{CurveKind, EdgeInfo};
use ludwig_math::curve::Arc3;
use ludwig_math::vec::{Dir3, Point3};

/// What a place on a solid is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Catch {
    Corner,
    Middle,
    Centre,
    Edge,
}

/// A place on a solid near a point of the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caught {
    pub what: Catch,
    pub at: DVec3,
}

/// A round edge is looked along in this many parts before the nearest place is worked out.
const PARTS: u32 = 48;

/// Places nearer each other than this on the screen, px, show as one: the one nearest the eye is meant.
const ONE: f64 = 0.5;

/// How much nearer the eye a face's flat pieces may lie than the face, mm.
const HAIR: f64 = 0.5;

/// Ends nearer each other than this are one corner, mm.
const SAME: f64 = 1e-6;

impl View {
    /// The place on a solid nearest `at` on the screen and no farther from it than `px`.
    pub fn caught(&self, parts: &Parts, at: [f64; 2], px: f64) -> Option<Caught> {
        let far = |p: DVec3| {
            let [x, y] = self.screen(p);
            (self.in_front(p)).then_some((x - at[0]).hypot(y - at[1])).filter(|d| *d <= px)
        };
        let mut points: Vec<(f64, Caught)> = Vec::new();
        let mut along: Vec<(f64, Caught)> = Vec::new();
        for placed @ Placed { shape, .. } in parts.iter().filter_map(|(_, made)| made.as_ref().ok()) {
            for Stood { at: stands, .. } in placed.taken().filter(|s| self.near(shape, &s.at, at, px)) {
                for edge in &shape.edges {
                    let place = |p: [f64; 3]| stands.transform_point(DVec3::from_array(p));
                    let mut put = |what, p: [f64; 3]| {
                        let at = place(p);
                        points.extend(far(at).map(|d| (d, Caught { what, at })));
                    };
                    for end in [edge.start, edge.end] {
                        if turns(&shape.edges, edge, end) {
                            put(Catch::Corner, end);
                        }
                    }
                    match &edge.kind {
                        CurveKind::Line => put(Catch::Middle, edge.mid),
                        CurveKind::Circle { center, .. } => put(Catch::Centre, *center),
                        _ => {}
                    }
                    let on = self.nearest_on(edge, place, at).map(|at| Caught { what: Catch::Edge, at });
                    along.extend(on.and_then(|c| Some((far(c.at)?, c))));
                }
            }
        }
        [points, along].into_iter().find_map(|mut found| {
            ludwig_math::sorted::sort_by(&mut found, |a, b| a.0.total_cmp(&b.0));
            let first = found.iter().find(|(_, c)| self.uncovered(parts, c.at))?.1;
            // From straight above, the head and the foot of a post show as one, and only rounding tells which is hidden.
            let [x, y] = self.screen(first.at);
            let one = |c: &Caught| {
                let [cx, cy] = self.screen(c.at);
                (cx - x).hypot(cy - y) < ONE
            };
            let eye = self.sight(at).eye;
            let closer = |a: Caught, b: Caught| if eye.dot(b.at - a.at) > SAME { b } else { a };
            Some(found.into_iter().map(|(_, c)| c).filter(one).fold(first, closer))
        })
    }

    /// Whether no face lies nearer the eye than `p`. A round face is picked by its flat pieces, so a hair is let go.
    fn uncovered(&self, parts: &Parts, p: DVec3) -> bool {
        let at = self.screen(p);
        let sight = self.sight(at);
        self.pick(parts, at).is_none_or(|pick| sight.eye.dot(pick.at - p) <= HAIR)
    }

    /// The place on the edge that shows nearest `at`.
    fn nearest_on(&self, edge: &EdgeInfo, place: impl Fn([f64; 3]) -> DVec3, at: [f64; 2]) -> Option<DVec3> {
        match &edge.kind {
            CurveKind::Line => self.nearest_between(place(edge.start), place(edge.end), at),
            CurveKind::Circle { center, .. } => {
                let [center, start, mid, end] = [*center, edge.start, edge.mid, edge.end].map(|p| point(place(p)));
                // Its middle says which of the two ways round it goes.
                let axis = Dir3::new((start - center).cross(mid - center))?;
                let arc = Arc3::between(center, axis, start, end)?;
                let on = |angle: f64| {
                    let p = arc.at(angle);
                    DVec3::new(p.x, p.y, p.z)
                };
                let far = |angle: f64| {
                    let [x, y] = self.screen(on(angle));
                    (x - at[0]).hypot(y - at[1])
                };
                let step = arc.sweep / f64::from(PARTS);
                let nearest = (0..=PARTS).map(|i| f64::from(i) * step).min_by(|a, b| far(*a).total_cmp(&far(*b)))?;
                // Between its neighbours the distance falls to one least and rises again.
                let [mut low, mut high] = [(nearest - step).max(0.0), (nearest + step).min(arc.sweep)];
                for _ in 0..60 {
                    let third = (high - low) / 3.0;
                    if far(low + third) <= far(high - third) { high -= third } else { low += third }
                }
                Some(on((low + high) / 2.0))
            }
            _ => None,
        }
    }

    /// The place between two points that shows nearest `at`: worked out on the screen, then carried back, as in perspective
    /// the nearer half of a line shows longer.
    fn nearest_between(&self, a: DVec3, b: DVec3, at: [f64; 2]) -> Option<DVec3> {
        let [off_a, off_b] = [a, b].map(|p| self.how_far(p));
        if off_a <= 0.0 || off_b <= 0.0 {
            return None;
        }
        let [[ax, ay], [bx, by]] = [a, b].map(|p| self.screen(p));
        let (dx, dy) = (bx - ax, by - ay);
        let square = dx * dx + dy * dy;
        if square < 1e-12 {
            return Some(a);
        }
        let shown = (((at[0] - ax) * dx + (at[1] - ay) * dy) / square).clamp(0.0, 1.0);
        let t = shown * off_a / (off_b + shown * (off_a - off_b));
        Some(a.lerp(b, t))
    }
}

fn point(p: DVec3) -> Point3 {
    Point3::new(p.x, p.y, p.z)
}

/// Whether the outline turns at this end of an edge. Where the halves of one circle meet there is no corner to see.
fn turns(edges: &[EdgeInfo], edge: &EdgeInfo, end: [f64; 3]) -> bool {
    let CurveKind::Circle { center, radius } = &edge.kind else { return true };
    let one = |a: [f64; 3], b: [f64; 3]| DVec3::from_array(a).distance(DVec3::from_array(b)) < SAME;
    let on = |e: &&EdgeInfo| one(e.start, end) || one(e.end, end);
    edges.iter().filter(on).any(|e| match &e.kind {
        CurveKind::Circle { center: c, radius: r } => !one(*c, *center) || (r - radius).abs() >= SAME,
        _ => true,
    })
}
