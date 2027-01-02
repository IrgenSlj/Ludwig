//! What rises as it turns, cut by a plane: straight across a level ramp, in its outline through the axis, and in cubics
//! within 0.002 mm anywhere else.

use crate::rig::circle;
use crate::turns::about_y;
use crate::winds::{about_z, close, profile, ramp, tall};
use ludwig_kernel::{Body, CutArc, CutLoop, Meridian, Rising, Section, Surface, Unclear};
use ludwig_math::curve::Plane;
use ludwig_math::tol::EXTENT;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point2, Point3, Vec3};
use proptest::prelude::*;
use std::f64::consts::{PI, TAU};

/// How far a cut may lie from the true one, mm.
const NEAR: f64 = 0.002;

pub fn plane(at: (f64, f64, f64), n: (f64, f64, f64)) -> Plane {
    Plane::new(Point3::new(at.0, at.1, at.2), Dir3::new(Vec3::new(n.0, n.1, n.2)).unwrap())
}

/// Points along one piece of a loop, its first end with them.
fn along(l: &CutLoop, i: usize, n: usize) -> Vec<Point3> {
    let (p, q) = (l.points[i], l.points[(i + 1) % l.points.len()]);
    let at = |t: f64| match &l.arcs[i] {
        None => p.lerp(q, t),
        Some(CutArc::Round(a)) => a.at(a.sweep * t),
        Some(CutArc::Oval(a)) => a.at(a.from + a.sweep * t),
        Some(CutArc::Bent([a, b])) => {
            let (m, n) = (a.lerp(*b, t), p.lerp(*a, t));
            n.lerp(m, t).lerp(m.lerp(b.lerp(q, t), t), t)
        }
    };
    (0..n).map(|k| at(k as f64 / n as f64)).collect()
}

/// How far a point near a surface lies off it. What is measured in the half plane is more than that where the surface rises:
/// straight up from a steep ramp it is farther than square to it.
fn off(s: &Surface, p: Point3) -> f64 {
    let of = |frame: &Frame, m: &Meridian, climb: f64| {
        let l = frame.to_local(p);
        let q = Point2::new(l.x.hypot(l.y), l.z - climb * l.y.atan2(l.x));
        // How far off in the half plane, and how much of that is upward there.
        let (far, up) = match m {
            Meridian::Line(m) => (m.signed_distance(q), m.dir.x()),
            Meridian::Arc { circle, .. } => {
                let out = q - circle.center;
                (out.length() - circle.radius, out.y / out.length())
            }
        };
        far / (climb * up / q.x).hypot(1.0)
    };
    match s {
        Surface::Plane(f) => f.signed_distance(p),
        Surface::Cylinder(c) => c.axis.to_uv(p).to_vec().length() - c.radius,
        Surface::Turned(t) => of(&t.axis, &t.meridian, 0.0),
        Surface::Rising(r) if r.tilt.y() == 0.0 => of(&r.of.axis, &r.of.meridian, r.climb),
        Surface::Rising(r) => leaning(r, p),
    }
}

/// The same where the half plane leans: the nearest point is looked for over the angles near the point's own.
fn leaning(r: &Rising, p: Point3) -> f64 {
    let (l, k, s) = (r.of.axis.to_local(p), r.tilt.x(), r.tilt.y());
    let far = |angle: f64| {
        let (out, round) = (l.x * angle.cos() + l.y * angle.sin(), l.y * angle.cos() - l.x * angle.sin());
        let up = l.z - r.climb * angle;
        let q = Point2::new(out, up * k - round * s);
        let off = match &r.of.meridian {
            Meridian::Line(m) => m.signed_distance(q),
            Meridian::Arc { circle, .. } => q.distance(circle.center) - circle.radius,
        };
        off.hypot(round * k + up * s)
    };
    let own = l.y.atan2(l.x);
    let (mut a, mut b) = (own - 0.8, own + 0.8);
    for _ in 0..36 {
        let (s, t) = (a + (b - a) / 3.0, b - (b - a) / 3.0);
        if far(s) < far(t) { b = t } else { a = s }
    }
    far(0.5 * (a + b))
}

/// A section whose every piece lies in the plane and on its face.
pub fn cut(b: &Body, p: &Plane) -> Section {
    let s = b.section(p).unwrap_or_else(|e| panic!("{e}"));
    for l in &s.loops {
        for i in 0..l.points.len() {
            let face = b.face_surface(l.faces[i]).unwrap();
            for q in along(l, i, 9) {
                let far = (p.signed_distance(q).abs(), off(&face, q).abs());
                assert!(far.0 < 3e-6 && far.1 < NEAR, "{far:?} in piece {i} of {l:?}");
            }
        }
    }
    s
}

/// The loops of a cut in the plane, in steps so short that they lie within a tenth of a millimetre.
fn walked(s: &Section, p: &Plane) -> Vec<Vec<Point2>> {
    let steps = |a: &Option<CutArc>| match a {
        None => 1,
        Some(CutArc::Bent(_)) => 64,
        Some(_) => 512,
    };
    let walk =
        |l: &CutLoop| (0..l.points.len()).flat_map(|i| along(l, i, steps(&l.arcs[i]))).map(|q| p.to_uv(q)).collect();
    s.loops.iter().map(walk).collect()
}

/// Whether a point of the plane lies inside the loops.
fn within(loops: &[Vec<Point2>], q: Point2) -> bool {
    let mut turns = 0;
    for all in loops {
        for (i, a) in all.iter().enumerate() {
            let b = all[(i + 1) % all.len()];
            if (a.y > q.y) != (b.y > q.y) && a.x + (b.x - a.x) * (q.y - a.y) / (b.y - a.y) > q.x {
                turns += if b.y > a.y { 1 } else { -1 };
            }
        }
    }
    turns == 1
}

/// How far a point of the plane is from the nearest edge of the loops.
fn from_edge(loops: &[Vec<Point2>], q: Point2) -> f64 {
    let sides = loops.iter().flat_map(|all| all.iter().zip(all.iter().cycle().skip(1)));
    let far = |(a, b): (&Point2, &Point2)| {
        let (side, to) = (*b - *a, q - *a);
        let share = (to.dot(side) / side.dot(side).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
        (to - side * share).length()
    };
    sides.map(far).fold(f64::INFINITY, f64::min)
}

#[test]
fn a_level_cut_of_a_flat_ramp_is_straight_across_it() {
    let climb = 3000.0 / TAU;
    let body = about_z(&[ramp()], 1.25 * TAU, climb).unwrap().body;
    // Of each mm in height it takes up this much area.
    let share = 0.5 * (2200.0_f64.powi(2) - 1000.0_f64.powi(2)) / climb;
    for (z, high) in [(700.0, 200.0), (3100.0, 200.0), (120.0, 120.0), (3900.0, 50.0)] {
        for n in [1.0, -1.0] {
            let s = cut(&body, &plane((0.0, 0.0, z), (0.0, 0.0, n)));
            assert_eq!(s.loops.len(), 1, "{z}");
            close(s.area, share * high, 1e-9);
            let straight = s.loops[0].arcs.iter().filter(|a| a.is_none()).count();
            let round = s.loops[0].arcs.iter().filter(|a| matches!(a, Some(CutArc::Round(_)))).count();
            assert!(straight == 2 && straight + round == s.loops[0].arcs.len(), "{s:?}");
        }
    }
    assert!(cut(&body, &plane((0.0, 0.0, 0.0), (0.0, 0.0, 1.0))).loops.is_empty(), "it only stands on its first edge");
    assert!(cut(&body, &plane((0.0, 0.0, 4000.0), (0.0, 0.0, 1.0))).loops.is_empty(), "over it");
}

#[test]
fn an_upright_cut_through_the_axis_is_the_outline_itself() {
    let body = about_z(&[ramp()], 1.25 * TAU, 400.0).unwrap().body;
    let rail = about_z(&[circle(900.0, 0.0, 25.0), circle(900.0, 0.0, 20.0)], 1.25 * TAU, 400.0).unwrap().body;
    for turn in [0.3, 1.2, 2.0, 4.0] {
        let p = plane((0.0, 0.0, 0.0), (f64::sin(turn), -f64::cos(turn), 0.0));
        // At this angle and half a turn on: three times or two in a turn and a quarter.
        let count = (0..4).filter(|k| turn % PI + f64::from(*k) * PI < 1.25 * TAU).count();
        let s = cut(&body, &p);
        assert_eq!(s.loops.len(), count, "{turn}");
        close(s.area, count as f64 * 1200.0 * 200.0, 1e-9);
        assert!(s.loops.iter().flat_map(|l| &l.arcs).all(Option::is_none));
        let s = cut(&rail, &p);
        assert_eq!(s.loops.len(), 2 * count, "{turn}");
        close(s.area, count as f64 * PI * 225.0, 1e-9);
        assert!(s.loops.iter().flat_map(|l| &l.arcs).all(|a| matches!(a, Some(CutArc::Round(_)))));
    }
}

#[test]
fn an_upright_cut_beside_the_axis_is_as_high_as_the_ramp_everywhere() {
    let body = about_z(&[ramp()], 1.9 * PI, 400.0).unwrap().body;
    // x = 500 passes the hollow, x = 1500 does not; each upright line in it goes through 200 mm. The start lies along x.
    let y = |r: f64, x: f64| (r * r - x * x).sqrt();
    // The end is at 1.9 π, y = −x · tan(0.1 π): of what lies below the start only what is beyond that is there.
    let end = |x: f64| x * (0.1 * PI).tan();
    let wide = [(500.0, 2.0 * (y(2200.0, 500.0) - y(1000.0, 500.0))), (1500.0, 2.0 * y(2200.0, 1500.0) - end(1500.0))];
    for (x, wide) in wide {
        let s = cut(&body, &plane((x, 0.0, 0.0), (1.0, 0.0, 0.0)));
        close(s.area, wide * 200.0, 5e-5);
        assert_eq!(s.loops.len(), 2);
        assert!(s.loops.iter().map(|l| l.points.len()).sum::<usize>() < 60, "few pieces");
    }
}

#[test]
fn a_spring_is_cut_in_ovals_wherever_the_plane_stands() {
    let spring = about_z(&[circle(20.0, 3.0, 3.0)], 5.0 * TAU, 7.0 / TAU).unwrap().body;
    // Near the axis there are two ovals for each turn, farther out one, and it starts and ends half way through one.
    for (x, count) in [(5.0, 10), (18.5, 6), (21.0, 6), (22.99, 6)] {
        let s = cut(&spring, &plane((x, 0.0, 0.0), (1.0, 0.0, 0.0)));
        assert_eq!(s.loops.len(), count, "{x}");
        assert!(s.loops.iter().map(|l| l.points.len()).sum::<usize>() < 200, "few pieces at {x}");
    }
    // Level: a crescent of less than a turn.
    let s = cut(&spring, &plane((0.0, 0.0, 17.3), (0.0, 0.0, 1.0)));
    assert_eq!(s.loops.len(), 1);
    assert!(cut(&spring, &plane((23.1, 0.0, 0.0), (1.0, 0.0, 0.0))).loops.is_empty());
}

/// Which way a plane looks, where it stands and on which side of its edges it is asked: as picked by chance.
#[derive(Debug, Clone)]
pub struct Any {
    pub n: (f64, f64, f64),
    kind: u8,
    share: f64,
    corner: prop::sample::Index,
    far: bool,
    spots: Vec<(f64, f64)>,
}

pub fn chosen() -> impl Strategy<Value = Any> {
    let n = (-1.0..1.0_f64, -1.0..1.0_f64, -1.0..1.0_f64).prop_filter("a way", |n| n.0.hypot(n.1) > 0.1);
    let spots = proptest::collection::vec((0.0..1.0_f64, 0.0..1.0_f64), 24);
    (n, 0u8..5, 0.02..0.98_f64, any::<prop::sample::Index>(), any::<bool>(), spots)
        .prop_map(|(n, kind, share, corner, far, spots)| Any { n, kind, share, corner, far, spots })
}

/// The points of the plane inside the cut are those inside the body, and from its other side it is cut in as much. `up`
/// is the body's axis, through the origin.
pub fn agrees(still: &Body, up: Dir3, any: Any) -> Result<(), TestCaseError> {
    let place = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(1.0, 2.0, 3.0)).unwrap(), 77.0)
        .then(&Transform::translation(Vec3::new(8.5e4, -8.5e4, 100.0)));
    let place = if any.far { place } else { Transform::IDENTITY };
    let body = still.placed(&place).unwrap();
    let axis = Frame::new(Point3::ORIGIN, up, None);
    let n = match any.kind {
        0 => up.vec(),
        1 | 3 => axis.x() * any.n.0 + axis.y() * any.n.1,
        _ => Vec3::new(any.n.0, any.n.1, any.n.2),
    };
    let b = still.bounds();
    // Anywhere, through the axis, or through a corner.
    let corners: Vec<Point3> = (0..still.counts().vertices).filter_map(|i| still.vertex(i)).map(|v| v.at).collect();
    let at = match any.kind {
        3 => Point3::ORIGIN,
        4 if !corners.is_empty() => *any.corner.get(&corners),
        _ => b.min.lerp(b.max, any.share),
    };
    let p = Plane::new(place.apply_point(at), place.apply_dir(Dir3::new(n).unwrap()));
    told_alike(&body, &p, [b.min, b.max].map(|q| place.apply_point(q)), &any.spots)
}

/// The cut in this plane has the same area from its other side, and holds those of the spots that the body does: shares of the room
/// that the cut takes up, or of this `room` where nothing is cut.
pub fn told_alike(body: &Body, p: &Plane, room: [Point3; 2], spots: &[(f64, f64)]) -> Result<(), TestCaseError> {
    if let Err(Unclear::Steep { face }) = body.section(p) {
        // All but along a drum's axis the ellipse is ten thousand times as long as wide, or longer than the space there is.
        let Some(Surface::Cylinder(c)) = body.face_surface(face) else { panic!("face {face} is no drum") };
        let rate = c.axis.z().dot(p.normal()).abs();
        prop_assert!(rate < 1e-4 || c.radius > 0.9 * EXTENT * rate, "{rate} for {}", c.radius);
        return Ok(());
    }
    let s = cut(body, p);
    let back = cut(body, &p.reversed());
    prop_assert!((s.area - back.area).abs() <= 1e-6 * s.area + NEAR, "{} {}", s.area, back.area);
    let loops = walked(&s, p);
    let all = loops.concat();
    let [low, high] = if all.is_empty() {
        room.map(|q| p.to_uv(q))
    } else {
        [(f64::min as fn(f64, f64) -> f64, f64::INFINITY), (f64::max, f64::NEG_INFINITY)]
            .map(|(f, o)| Point2::new(all.iter().map(|q| q.x).fold(o, f), all.iter().map(|q| q.y).fold(o, f)))
    };
    for (u, v) in spots {
        let q = Point2::new(low.x + u * (high.x - low.x), low.y + v * (high.y - low.y));
        // The loops are walked in steps: a point that near an edge may be told to lie on either side.
        if let Some(is) = body.contains(p.at_uv(q)).filter(|_| from_edge(&loops, q) > 0.1) {
            prop_assert_eq!(within(&loops, q), is, "{:?}", p.at_uv(q));
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn any_plane_cuts_out_what_lies_inside(
        r in profile(), angle in 0.2..9.0_f64, more in 1.05..3.0_f64, down: bool, any in chosen(),
    ) {
        let climb = tall(&r) * more / TAU * if down { -1.0 } else { 1.0 };
        agrees(&about_z(&[r], angle, climb).unwrap().body, Dir3::Z, any)?;
    }

    #[test]
    fn any_plane_cuts_out_what_lies_inside_a_ring(
        r in 20.0..3000.0_f64, thin in 0.02..0.98_f64, y in -500.0..500.0_f64, angle in prop::option::of(0.2..6.2_f64),
        any in chosen(),
    ) {
        agrees(&about_y(&[circle(r, y, thin * r)], angle).unwrap().body, Dir3::Y, any)?;
    }
}

/// A plane may cut a ring too in what is no circle: it is a tube that rises by nothing.
#[test]
fn a_ring_is_cut_by_any_plane() {
    let torus = about_y(&[circle(10.0, 1.0, 3.0)], None).unwrap().body;
    for (x, lean) in [(9.0, 0.2), (9.0, 0.0), (3.0, 0.1), (12.5, 0.0), (0.0, 0.29), (7.0, 0.0001)] {
        let s = cut(&torus, &plane((x, 0.0, 0.0), (1.0, lean, 0.0)));
        assert!(!s.loops.is_empty() && s.area > 0.0, "{x} {lean}");
    }
    // Upright, ∫ 2 √(9 − (√(d² + z²) − 10)²) dz, summed in small steps.
    let slice = |d: f64| {
        let n = 200_000;
        let step = 26.0 / f64::from(n);
        (0..n)
            .map(|k| -13.0 + (f64::from(k) + 0.5) * step)
            .map(|z| 9.0 - (d.hypot(z) - 10.0).powi(2))
            .map(|q| 2.0 * q.max(0.0).sqrt() * step)
            .sum::<f64>()
    };
    for d in [1.0, 6.9, 7.1, 9.0, 12.0] {
        let s = cut(&torus, &plane((d, 0.0, 0.0), (1.0, 0.0, 0.0)));
        eprintln!(
            "ring at {d}: {} pieces, {} for {}",
            s.loops.iter().map(|l| l.points.len()).sum::<usize>(),
            s.area,
            slice(d)
        );
    }
}

/// Where a plane meets a seam at so flat an angle that it lies less than the resolution over it, the cut turns back just
/// past the seam. It stays in the plane there too.
#[test]
fn a_cut_that_turns_back_just_past_a_seam_stays_in_the_plane() {
    let ring = about_y(&[circle(20.0, 0.0, 0.4)], None).unwrap().body;
    let areas: Vec<f64> = [1.0, -1.0]
        .into_iter()
        .flat_map(|side| [0.0, 1e-6, 1e-4, 1.3e-4, 1e-3, 1e-2].map(|lean| (side, lean)))
        .map(|(side, lean)| {
            let s = cut(&ring, &plane((20.4 * side, 0.0, 0.0), (-0.75, lean, -0.73)));
            assert_eq!(s.loops.len(), 2, "{side} {lean}");
            assert!(s.loops.iter().map(|l| l.points.len()).sum::<usize>() < 40, "few pieces for {side} {lean}");
            s.area
        })
        .collect();
    for (side, other) in areas[..6].iter().zip(&areas[6..]) {
        close(*side, *other, 1e-5);
    }
}
