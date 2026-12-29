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

impl Catch {
    /// Its bit among the kinds that are left out.
    pub const fn bit(self) -> u32 {
        1 << self as u32
    }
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
        self.caught_along(parts, at, px).map(|(caught, _)| caught)
    }

    /// The same, with the edge that it is on, or in the middle of, from end to end, a round one in short pieces; none for a corner
    /// or a centre.
    pub fn caught_along(&self, parts: &Parts, at: [f64; 2], px: f64) -> Option<(Caught, Vec<[f64; 3]>)> {
        self.caught_but(parts, at, px, 0)
    }

    /// The same without the kinds of places left `out`, a [`Catch::bit`] each.
    pub fn caught_but(&self, parts: &Parts, at: [f64; 2], px: f64, out: u32) -> Option<(Caught, Vec<[f64; 3]>)> {
        let (caught, edge, stands) = self.hit_edge(parts, at, px, out, false)?;
        let place = |p: [f64; 3]| stands.transform_point(DVec3::from_array(p));
        let runs = matches!(caught.what, Catch::Edge | Catch::Middle);
        Some((caught, if runs { pieces(edge, place) } else { Vec::new() }))
    }

    /// The actual ends of a straight edge in model coordinates. A curved edge supplies no chord.
    pub fn straight_edge(&self, parts: &Parts, at: [f64; 2], px: f64) -> Option<[Point3; 2]> {
        let (_, edge, stands) = self.hit_edge(parts, at, px, !Catch::Edge.bit(), true)?;
        matches!(edge.kind, CurveKind::Line)
            .then(|| [edge.start, edge.end].map(|p| point(stands.transform_point(DVec3::from_array(p)))))
    }

    fn hit_edge<'a>(
        &self,
        parts: &'a Parts,
        at: [f64; 2],
        px: f64,
        out: u32,
        verified: bool,
    ) -> Option<(Caught, &'a EdgeInfo, &'a ludwig_geometry::placement::Placement)> {
        let takes = |what: Catch| out & what.bit() == 0;
        let far = |p: DVec3| {
            let [x, y] = self.screen(p);
            (self.in_front(p)).then_some((x - at[0]).hypot(y - at[1])).filter(|d| *d <= px)
        };
        let mut points: Vec<(f64, Caught, _)> = Vec::new();
        let mut along: Vec<(f64, Caught, _)> = Vec::new();
        for placed @ Placed { shape, .. } in parts.iter().filter_map(|(_, made)| made.as_ref().ok()) {
            if verified && !shape.measures.verified {
                continue;
            }
            for Stood { at: stands, .. } in placed.taken().filter(|s| self.near(shape, &s.at, at, px)) {
                for edge in &shape.edges {
                    let place = |p: [f64; 3]| stands.transform_point(DVec3::from_array(p));
                    let mut put = |what, p: [f64; 3]| {
                        if !takes(what) {
                            return;
                        }
                        let at = place(p);
                        points.extend(far(at).map(|d| (d, Caught { what, at }, (edge, stands))));
                    };
                    for end in [edge.start, edge.end] {
                        if takes(Catch::Corner) && turns(&shape.edges, edge, end) {
                            put(Catch::Corner, end);
                        }
                    }
                    match &edge.kind {
                        CurveKind::Line => put(Catch::Middle, edge.mid),
                        CurveKind::Circle { center, .. } => put(Catch::Centre, *center),
                        _ => {}
                    }
                    if !takes(Catch::Edge) {
                        continue;
                    }
                    let on = self.nearest_on(edge, place, at).map(|at| Caught { what: Catch::Edge, at });
                    along.extend(on.and_then(|c| Some((far(c.at)?, c, (edge, stands)))));
                }
            }
        }
        let (caught, (edge, stands)) = [points, along].into_iter().find_map(|mut found| {
            ludwig_math::sorted::sort_by(&mut found, |a, b| a.0.total_cmp(&b.0));
            let first = found.iter().find(|(_, c, _)| self.uncovered(parts, c.at)).map(|f| (f.1, f.2))?;
            // From straight above, the head and the foot of a post show as one, and only rounding tells which is hidden.
            let [x, y] = self.screen(first.0.at);
            let one = |(c, _): &(Caught, _)| {
                let [cx, cy] = self.screen(c.at);
                (cx - x).hypot(cy - y) < ONE
            };
            let eye = self.sight(at).eye;
            let closer = |a: (Caught, _), b: (Caught, _)| if eye.dot(b.0.at - a.0.at) > SAME { b } else { a };
            Some(found.into_iter().map(|(_, c, of)| (c, of)).filter(one).fold(first, closer))
        })?;
        Some((caught, edge, stands))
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
                let arc = round(edge, *center, place)?;
                let on = |angle: f64| back(arc.at(angle));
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

fn back(p: Point3) -> DVec3 {
    DVec3::new(p.x, p.y, p.z)
}

/// A round edge about `center` where it stands.
fn round(edge: &EdgeInfo, center: [f64; 3], place: impl Fn([f64; 3]) -> DVec3) -> Option<Arc3> {
    let [center, start, mid, end] = [center, edge.start, edge.mid, edge.end].map(|p| point(place(p)));
    // Its middle says which of the two ways round it goes.
    let axis = Dir3::new((start - center).cross(mid - center))?;
    Arc3::between(center, axis, start, end)
}

/// The edge where it stands, from end to end, a round one in [`PARTS`].
fn pieces(edge: &EdgeInfo, place: impl Fn([f64; 3]) -> DVec3) -> Vec<[f64; 3]> {
    if let CurveKind::Circle { center, .. } = &edge.kind
        && let Some(arc) = round(edge, *center, &place)
    {
        return (0..=PARTS).map(|i| back(arc.at(arc.sweep * f64::from(i) / f64::from(PARTS))).to_array()).collect();
    }
    vec![place(edge.start).to_array(), place(edge.end).to_array()]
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
