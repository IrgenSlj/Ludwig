//! Exact plane sections of the parts where they stand, with the dimensions a maker reads off a cut.
//!
//! Every place of a part shares its solid. The world plane is carried into the part's own frame, the shared solid is
//! cut there, and the result is carried back. Places whose local plane is the very same get one kernel call, and only
//! the first of them is dimensioned: the others are the same cut. A plane that is only near another is cut again: a
//! small tilt moves the far end of a long part well off the plane.

use ludwig_book::model::PartId;
use ludwig_geometry::DVec3;
use ludwig_geometry::kernel::{CurveKind, EdgeInfo, KernelAdapter, SectionLoop, SectionPlane, ShapeKey};
use ludwig_geometry::placement::Placement;

use crate::region::Refusal;
use crate::solids::{Measures, Placed};

/// Most chord-to-arc distance of a display polyline, mm.
const ARC_CHORD_MM: f64 = 0.05;
const ARC_MAX_STEP_RAD: f64 = 0.25;
const ARC_MAX_SEGMENTS: usize = 1024;
/// Equal-length and parallel tests for skipping a repeated dimension.
const SAME_LENGTH_REL: f64 = 1e-9;
const PARALLEL_COS: f64 = 1.0 - 1e-9;
/// Most distance of an exact cut's points from the section plane, mm: rounding
/// of the placement, far below any tolerance of the model.
const ON_PLANE_MM: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EdgeKind {
    Line,
    Arc,
    /// About the edge's centre, by its half axes: it runs from the long one to the short one.
    Ellipse {
        long: [f64; 3],
        short: [f64; 3],
    },
    /// By its two control points, the one its start points to first.
    Cubic {
        near: [f64; 3],
        far: [f64; 3],
    },
    /// A curve the section reports without an analytic form; its polyline
    /// passes through three exact points only.
    Other,
}

/// One section edge in world coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct CutEdge {
    pub kind: EdgeKind,
    pub length_mm: f64,
    pub radius_mm: Option<f64>,
    pub center: Option<[f64; 3]>,
    /// Display polyline from start to end, within [`ARC_CHORD_MM`] of an arc or an ellipse.
    pub points: Vec<[f64; 3]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CutLoop {
    pub part: PartId,
    /// Which of the part's places, from 0.
    pub place: usize,
    pub closed: bool,
    pub edges: Vec<CutEdge>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DimensionKind {
    Length,
    Radius,
}

/// An exact value placed on the cut: a line's length or an arc's radius.
#[derive(Debug, Clone, PartialEq)]
pub struct Dimension {
    pub kind: DimensionKind,
    pub value_mm: f64,
    /// Where the label belongs: the edge's midpoint, in world coordinates.
    pub at: [f64; 3],
}

/// The parts cut by one plane.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub loops: Vec<CutLoop>,
    pub dimensions: Vec<Dimension>,
    /// Every edge is a line, an arc or a part of an ellipse, every loop closes and every point lies on the plane, so every value is analytic.
    pub exact: bool,
}

/// Cuts every part where it stands by a plane of the world. `tol` is how far outside a part's bounds a plane still
/// counts as touching it, in mm; below zero, how far inside it must be.
pub(crate) fn cut<'a>(
    kernel: &mut dyn KernelAdapter,
    parts: impl Iterator<Item = (&'a PartId, ShapeKey, &'a Placed)>,
    plane: &SectionPlane,
    tol: f64,
) -> Result<Section, (Option<PartId>, Refusal)> {
    let (origin, normal) = (DVec3::from_array(plane.origin), DVec3::from_array(plane.normal));
    let normal = normal.try_normalize().filter(|n| n.is_finite() && origin.is_finite());
    let n = normal.ok_or_else(|| (None, Refusal::new("not_a_plane", "a cut needs a finite point and a direction")))?;
    let world = SectionPlane { origin: plane.origin, normal: n.to_array() };
    let offset = origin.dot(n);
    let (mut loops, mut dimensions) = (Vec::new(), Vec::new());
    for (part, shape, placed) in parts {
        // The part's own plane, and the loops there, of each distinct cut.
        let mut cuts: Vec<(SectionPlane, Vec<SectionLoop>)> = Vec::new();
        for (place, placement) in placed.places.iter().enumerate() {
            let (lo, hi) = span(placement, &placed.shape.measures, n);
            if offset < lo - tol || offset > hi + tol {
                continue;
            }
            let local = local_plane(placement, &world);
            let lay = |raw: &[SectionLoop]| place_loops((part, place, placement), &local, raw);
            if let Some((_, raw)) = cuts.iter().find(|(seen, _)| same_plane(seen, &local)) {
                loops.extend(lay(raw));
                continue;
            }
            let raw = kernel
                .section(shape, &local)
                .map_err(|e| (Some(part.clone()), Refusal::new(e.code.as_str(), e.detail)))?;
            let laid = lay(&raw);
            dimensions.extend(self::dimensions(&laid));
            loops.extend(laid);
            cuts.push((local, raw));
        }
    }
    let exact = is_exact(&loops, &world);
    Ok(Section { loops, dimensions, exact })
}

/// How far a part reaches along `n` where it stands, from its exact bounds.
fn span(placement: &Placement, of: &Measures, n: DVec3) -> (f64, f64) {
    (0..8).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), c| {
        let corner = DVec3::from_array(std::array::from_fn(|k| if c >> k & 1 == 1 { of.max[k] } else { of.min[k] }));
        let d = placement.transform_point(corner).dot(n);
        (lo.min(d), hi.max(d))
    })
}

/// The world plane in a part's own frame. The basis is orthonormal,
/// so its inverse is its transpose.
fn local_plane(placement: &Placement, world: &SectionPlane) -> SectionPlane {
    let bt = placement.basis().transpose();
    let o = bt * (DVec3::from_array(world.origin) - placement.origin());
    let n = bt * DVec3::from_array(world.normal);
    SectionPlane { origin: o.to_array(), normal: n.to_array() }
}

/// The very same plane: equal normals at an equal distance from the part's
/// origin, wherever on the plane each origin lies. No tolerance: a copy moved
/// along the plane passes, and any other is cut for itself.
fn same_plane(a: &SectionPlane, b: &SectionPlane) -> bool {
    let along = |p: &SectionPlane| DVec3::from_array(p.normal).dot(DVec3::from_array(p.origin));
    a.normal == b.normal && along(a) == along(b)
}

/// Whether the loops are what a cut by `world` must be: closed, of lines, arcs, parts of ellipses and cubics, with every point
/// on the plane.
fn is_exact(loops: &[CutLoop], world: &SectionPlane) -> bool {
    let (n, o) = (DVec3::from_array(world.normal), DVec3::from_array(world.origin));
    let on = |p: &[f64; 3]| n.dot(DVec3::from_array(*p) - o).abs() <= ON_PLANE_MM;
    loops.iter().all(|l| l.closed && l.edges.iter().all(|e| e.kind != EdgeKind::Other && e.points.iter().all(on)))
}

/// Carries kernel loops cut by `local` from the part's frame to where it stands.
fn place_loops(at: (&PartId, usize, &Placement), local: &SectionPlane, loops: &[SectionLoop]) -> Vec<CutLoop> {
    let (part, place, placement) = at;
    let normal = DVec3::from_array(local.normal);
    let p = |a: [f64; 3]| placement.transform_point(DVec3::from_array(a)).to_array();
    let v = |a: [f64; 3]| (placement.basis() * DVec3::from_array(a)).to_array();
    loops
        .iter()
        .map(|l| CutLoop {
            part: part.clone(),
            place,
            closed: l.closed,
            edges: l.edges.iter().map(|e| world_edge(e, normal, &p, &v)).collect(),
        })
        .collect()
}

/// An edge where the part stands: `p` places a point and `v` turns a direction.
fn world_edge(
    e: &EdgeInfo,
    normal: DVec3,
    p: &impl Fn([f64; 3]) -> [f64; 3],
    v: &impl Fn([f64; 3]) -> [f64; 3],
) -> CutEdge {
    match (&e.kind, e.radius, e.center) {
        (CurveKind::Line, ..) => CutEdge {
            kind: EdgeKind::Line,
            length_mm: e.length,
            radius_mm: None,
            center: None,
            points: vec![p(e.start), p(e.end)],
        },
        (CurveKind::Circle, Some(r), Some(c)) => CutEdge {
            kind: EdgeKind::Arc,
            length_mm: e.length,
            radius_mm: Some(r),
            center: Some(p(c)),
            points: arc_points(c, e.start, e.mid, r, normal).into_iter().map(p).collect(),
        },
        (&CurveKind::Ellipse { long, short }, _, Some(c)) => CutEdge {
            kind: EdgeKind::Ellipse { long: v(long), short: v(short) },
            length_mm: e.length,
            radius_mm: None,
            center: Some(p(c)),
            points: ellipse_points(c, [long, short], e.start, e.mid).into_iter().map(p).collect(),
        },
        (&CurveKind::Cubic { near, far }, ..) => CutEdge {
            kind: EdgeKind::Cubic { near: p(near), far: p(far) },
            length_mm: e.length,
            radius_mm: None,
            center: None,
            points: cubic_points([e.start, near, far, e.end]).into_iter().map(p).collect(),
        },
        _ => CutEdge {
            kind: EdgeKind::Other,
            length_mm: e.length,
            radius_mm: None,
            center: None,
            points: vec![p(e.start), p(e.mid), p(e.end)],
        },
    }
}

/// Samples the arc from `start` through `mid` in the plane with `normal`.
/// `mid` is at the parameter midpoint, so the sweep is twice the signed
/// start-to-mid angle; a full circle (mid opposite start) sweeps 2π.
fn arc_points(center: [f64; 3], start: [f64; 3], mid: [f64; 3], radius: f64, normal: DVec3) -> Vec<[f64; 3]> {
    let c = DVec3::from_array(center);
    let (s, m) = (DVec3::from_array(start) - c, DVec3::from_array(mid) - c);
    let u = s.normalize();
    let v = normal.normalize().cross(u);
    let sweep = 2.0 * m.dot(v).atan2(m.dot(u));
    walk(radius, sweep, |a| c + radius * (u * a.cos() + v * a.sin()))
}

/// The same along an ellipse with these half axes, by its own angle.
fn ellipse_points(center: [f64; 3], axes: [[f64; 3]; 2], start: [f64; 3], mid: [f64; 3]) -> Vec<[f64; 3]> {
    let (c, [long, short]) = (DVec3::from_array(center), axes.map(DVec3::from_array));
    let angle = |p: [f64; 3]| {
        let d = DVec3::from_array(p) - c;
        (d.dot(short) / short.length_squared()).atan2(d.dot(long) / long.length_squared())
    };
    let from = angle(start);
    let sweep = 2.0 * (angle(mid) - from).rem_euclid(std::f64::consts::TAU);
    walk(long.length(), sweep, |a| c + long * (from + a).cos() + short * (from + a).sin())
}

/// Points of a cubic so near each other that no chord leaves it by more than an arc's may: that is an eighth of the step
/// squared times how fast its speed changes.
fn cubic_points(of: [[f64; 3]; 4]) -> Vec<[f64; 3]> {
    let [p, a, b, q] = of.map(DVec3::from_array);
    let turns = 6.0 * (p - 2.0 * a + b).length().max((a - 2.0 * b + q).length());
    let n = ((turns / (8.0 * ARC_CHORD_MM)).sqrt().ceil() as usize).clamp(1, ARC_MAX_SEGMENTS);
    let at = |t: f64| p.lerp(a, t).lerp(a.lerp(b, t), t).lerp(a.lerp(b, t).lerp(b.lerp(q, t), t), t).to_array();
    (0..=n).map(|i| at(i as f64 / n as f64)).collect()
}

/// Points at even steps of a sweep, none of whose chords leaves a curve that bends no faster than this radius.
fn walk(radius: f64, sweep: f64, at: impl Fn(f64) -> DVec3) -> Vec<[f64; 3]> {
    let step = if radius > ARC_CHORD_MM { 2.0 * (1.0 - ARC_CHORD_MM / radius).acos() } else { ARC_MAX_STEP_RAD };
    let n = ((sweep.abs() / step.min(ARC_MAX_STEP_RAD)).ceil() as usize).clamp(2, ARC_MAX_SEGMENTS);
    (0..=n).map(|i| at(sweep * i as f64 / n as f64).to_array()).collect()
}

/// Dimensions for one place's loops: each arc's radius, and each line's
/// length unless the same loop already shows a parallel line of equal length
/// (the far side of a rectangle repeats its near side).
fn dimensions(loops: &[CutLoop]) -> Vec<Dimension> {
    let mut out = Vec::new();
    for l in loops {
        let mut shown: Vec<(f64, DVec3)> = Vec::new();
        for e in &l.edges {
            let mid = e.points[e.points.len() / 2];
            match e.kind {
                EdgeKind::Arc => out.push(Dimension {
                    kind: DimensionKind::Radius,
                    value_mm: e.radius_mm.unwrap_or_default(),
                    at: mid,
                }),
                EdgeKind::Line => {
                    let (a, b) = (DVec3::from_array(e.points[0]), DVec3::from_array(e.points[1]));
                    let dir = (b - a).normalize_or_zero();
                    let repeat = shown.iter().any(|(len, d)| {
                        (len - e.length_mm).abs() <= SAME_LENGTH_REL * len.max(1.0) && d.dot(dir).abs() >= PARALLEL_COS
                    });
                    if !repeat {
                        shown.push((e.length_mm, dir));
                        out.push(Dimension {
                            kind: DimensionKind::Length,
                            value_mm: e.length_mm,
                            at: ((a + b) * 0.5).to_array(),
                        });
                    }
                }
                EdgeKind::Ellipse { .. } | EdgeKind::Cubic { .. } | EdgeKind::Other => {}
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(a: [f64; 3], b: [f64; 3]) -> CutEdge {
        let length_mm = (DVec3::from_array(b) - DVec3::from_array(a)).length();
        CutEdge { kind: EdgeKind::Line, length_mm, radius_mm: None, center: None, points: vec![a, b] }
    }

    #[test]
    fn arc_sweep_follows_mid_and_stays_on_the_circle() {
        // Quarter arc from +x to +y through 45°, radius 100.
        let r = 100.0;
        let h = r / 2f64.sqrt();
        let pts = arc_points([0.0; 3], [r, 0.0, 0.0], [h, h, 0.0], r, DVec3::Z);
        // The same arc seen from the other side of its plane.
        assert_eq!(pts, arc_points([0.0; 3], [r, 0.0, 0.0], [h, h, 0.0], r, -DVec3::Z));
        assert!(pts.iter().all(|p| (DVec3::from_array(*p).length() - r).abs() < 1e-9));
        let last = pts.last().unwrap();
        assert!((last[0]).abs() < 1e-9 && (last[1] - r).abs() < 1e-9);
        // Chord sagitta within the display bound.
        let step = std::f64::consts::FRAC_PI_2 / (pts.len() - 1) as f64;
        assert!(r * (1.0 - (step / 2.0).cos()) <= ARC_CHORD_MM + 1e-12);
    }

    #[test]
    fn full_circle_closes() {
        let pts = arc_points([0.0; 3], [5.0, 0.0, 0.0], [-5.0, 0.0, 0.0], 5.0, DVec3::Z);
        let (first, last) = (pts[0], *pts.last().unwrap());
        assert!((DVec3::from_array(first) - DVec3::from_array(last)).length() < 1e-9);
        assert!(pts.len() > 8);
    }

    #[test]
    fn rectangle_gets_one_dimension_per_side_pair() {
        let (a, b, c, d) = ([0.0, 0.0, 0.0], [0.0, 90.0, 0.0], [0.0, 90.0, 40.0], [0.0, 0.0, 40.0]);
        let l = CutLoop {
            part: PartId("frame".into()),
            place: 0,
            closed: true,
            edges: vec![line(a, b), line(b, c), line(c, d), line(d, a)],
        };
        let dims = dimensions(&[l]);
        let values: Vec<f64> = dims.iter().map(|d| d.value_mm).collect();
        assert_eq!(values, vec![90.0, 40.0]);
        assert_eq!(dims[0].at, [0.0, 45.0, 0.0]);
    }

    #[test]
    fn plane_is_carried_into_a_mirrored_frame() {
        let pl = Placement::from_axes(-DVec3::X, DVec3::Y, DVec3::Z, DVec3::new(1000.0, 0.0, 0.0)).unwrap();
        let world = SectionPlane { origin: [900.0, 0.0, 0.0], normal: [1.0, 0.0, 0.0] };
        let local = local_plane(&pl, &world);
        assert_eq!(local.normal, [-1.0, 0.0, 0.0]);
        assert_eq!(local.origin[0], 100.0);
        let back = SectionPlane { origin: [100.0, 7.0, 3.0], normal: [-1.0, 0.0, 0.0] };
        assert!(same_plane(&local, &back));
        assert!(!same_plane(&local, &SectionPlane { origin: [100.1, 0.0, 0.0], normal: [-1.0, 0.0, 0.0] }));
    }

    #[test]
    fn a_plane_only_near_another_is_not_the_same() {
        let plane = |origin, normal| SectionPlane { origin, normal };
        let a = plane([0.0, 0.0, 45.0], [0.0, 0.0, 1.0]);
        assert!(same_plane(&a, &plane([1350.0, -1750.0, 45.0], [0.0, 0.0, 1.0])), "moved along the plane");
        assert!(!same_plane(&a, &plane([0.0, 0.0, 45.0005], [0.0, 0.0, 1.0])));
        let (sin, cos) = 0.000_04_f64.sin_cos();
        assert!(!same_plane(&a, &plane([0.0, 0.0, 45.0], [sin, 0.0, cos])));
        assert!(!same_plane(&a, &plane([0.0, 0.0, -45.0], [0.0, 0.0, -1.0])), "seen from the other side");
    }

    #[test]
    fn a_cut_is_exact_only_when_closed_analytic_and_on_its_plane() {
        let world = SectionPlane { origin: [0.0, 0.0, 45.0], normal: [0.0, 0.0, 1.0] };
        let (a, b, c) = ([0.0, 0.0, 45.0], [90.0, 0.0, 45.0], [90.0, 40.0, 45.0]);
        let good = CutLoop {
            part: PartId("frame".into()),
            place: 0,
            closed: true,
            edges: vec![line(a, b), line(b, c), line(c, a)],
        };
        assert!(is_exact(std::slice::from_ref(&good), &world));
        assert!(!is_exact(&[CutLoop { closed: false, ..good.clone() }], &world));
        let mut free = good.clone();
        free.edges[1].kind = EdgeKind::Other;
        assert!(!is_exact(&[good.clone(), free], &world));
        let mut off = good.clone();
        off.edges[2].points[0][2] = 45.0005;
        assert!(!is_exact(&[off], &world));
    }
}
