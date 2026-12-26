//! What is seen of turned bodies: closed forms, and rays through their triangles.

use crate::rig::{Round, arc, circle, straight};
use crate::round_booleans::place;
use crate::seen_round::sees;
use crate::turns::{about_y, half};
use ludwig_kernel::{Body, Fineness, Seen, seen};
use ludwig_math::area::Span;
use ludwig_math::free::Free;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point2, Point3, Vec3};
use proptest::prelude::*;
use std::f64::consts::PI;

/// From this way round the axis, which stands upright in the view, or down along it.
fn eye(round: Option<f64>, from: f64) -> Frame {
    let z = round.map_or(Dir3::Y, |a| Dir3::new(Vec3::new(a.cos(), 0.0, -a.sin())).unwrap());
    let y = if round.is_some() { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(0.0, 0.0, -1.0) };
    Frame::new(Point3::new(0.0, 0.5, 0.0) + z * from, z, Dir3::new(y.cross(z.vec())))
}

fn look(b: &Body, round: Option<f64>) -> Vec<Seen> {
    seen(&[(b, Transform::IDENTITY)], &eye(round, 50.0)).unwrap()
}

/// How long all lines are together.
fn long(lines: &[Seen], hidden: bool) -> f64 {
    let one = |l: &Seen| match l.span {
        Span::Line => l.ends[0].distance(l.ends[1]),
        Span::Free { way } => Free::through(l.ends[0], way, l.ends[1]).length(),
        Span::Arc { center: c, ccw } => {
            let (a, b) = (l.ends[0] - c, l.ends[1] - c);
            let turn = a.cross(b).atan2(a.dot(b)) * if ccw { 1.0 } else { -1.0 };
            a.length() * if turn > 0.0 { turn } else { turn + 2.0 * PI }
        }
    };
    lines.iter().filter(|l| l.hidden == hidden).map(one).sum()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-6, "{a} for {b}");
}

#[test]
fn a_ball_a_cone_and_a_ring_are_seen_as_their_outlines() {
    let ball = about_y(&[half(5.0, 2.0)], None).unwrap().body;
    let cone = about_y(&[straight(&vec![(0.0, 0.0), (3.0, 0.0), (0.0, 4.0)])], None).unwrap().body;
    let torus = about_y(&[circle(5.0, 1.0, 1.0)], None).unwrap().body;
    for k in 0..16 {
        let way = Some(f64::from(k) * PI / 8.0);
        let lines = look(&ball, way);
        assert!(lines.iter().all(|l| !l.hidden && l.span != Span::Line), "{lines:?}");
        close(long(&lines, false), 10.0 * PI);
        let lines = look(&cone, way);
        close(long(&lines, false), 16.0);
        close(long(&lines, true), 0.0);
        // The outer halves of the ring and the tangents above and below; the inner halves lie behind its near side.
        let lines = look(&torus, way);
        close(long(&lines, false), 2.0 * PI + 20.0);
        close(long(&lines, true), 2.0 * PI);
    }
    close(long(&look(&ball, None), false), 10.0 * PI);
    close(long(&look(&cone, None), false), 6.0 * PI);
    close(long(&look(&torus, None), false), 20.0 * PI);
}

/// A ring's outline lies everywhere as far as its tube is thick from the ellipse its middle is seen as.
#[test]
fn a_ring_at_a_slant_is_seen_in_a_line_beside_an_ellipse() {
    let torus = about_y(&[circle(5.0, 1.0, 1.0)], None).unwrap().body;
    for up in [0.001, 0.1, 0.3, PI / 4.0, 1.2, 1.5, -0.6] {
        let z = Dir3::new(Vec3::new(up.cos() * 0.8, up.sin(), up.cos() * 0.6)).unwrap();
        let eye = Frame::new(Point3::new(0.0, 1.0, 0.0) + z * 50.0, z, None);
        let lines = seen(&[(&torus, Transform::IDENTITY)], &eye).unwrap();
        let middle = |k: i32| {
            let a = f64::from(k) * PI / 5000.0;
            eye.to_uv(Point3::new(5.0 * a.cos(), 1.0, 5.0 * a.sin()))
        };
        for l in &lines {
            let Span::Free { way } = l.span else { panic!("{l:?}") };
            let f = Free::through(l.ends[0], way, l.ends[1]);
            for k in 0..=8 {
                let q = f.at(f64::from(k) / 8.0);
                // So far off, square to it. The nearest place of the ellipse may be on its other side.
                let aside = |k: i32| {
                    let on = middle(k + 1) - middle(k);
                    (q - middle(k)).dot(on) / on.length()
                };
                let square = |k: i32| aside(k).abs() < 2e-3 || (aside(k) > 0.0) != (aside(k + 1) > 0.0);
                let beside = |k: &i32| (middle(*k).distance(q) - 1.0).abs() < 2e-3 && square(*k);
                assert!((0..10_000).any(|k| beside(&k)), "at {up}: {l:?}");
            }
        }
        // Its outside is as much longer than the ellipse as a turn of the tube.
        let round = (0..10_000).map(|k| middle(k).distance(middle(k + 1))).sum::<f64>();
        let shown = long(&lines, false);
        assert!(shown > round + 2.0 * PI - 1e-3, "{shown} for {round} at {up}");
        assert!(lines.len() < 200, "{} lines at {up}", lines.len());
    }
}

#[test]
fn a_ball_and_a_cone_are_seen_at_a_slant() {
    let ball = about_y(&[half(5.0, 2.0)], None).unwrap().body;
    let cone = about_y(&[straight(&vec![(0.0, 0.0), (3.0, 0.0), (0.0, 4.0)])], None).unwrap().body;
    for k in (1..24).filter(|k| *k != 12) {
        // From straight below, round to straight above.
        let up = (f64::from(k) / 12.0 - 1.0) * 0.5 * PI;
        let z = Dir3::new(Vec3::new(up.cos() * 0.8, up.sin(), up.cos() * 0.6)).unwrap();
        let eye = Frame::new(Point3::new(0.0, 0.5, 0.0) + z * 50.0, z, None);
        let look = |b: &Body| seen(&[(b, Transform::IDENTITY)], &eye).unwrap();
        let lines = look(&ball);
        assert!(lines.iter().all(|l| !l.hidden && l.span != Span::Line), "{up}: {lines:?}");
        close(long(&lines, false), 10.0 * PI);
        let lines = look(&cone);
        // Its sides are seen where the eye is not within the cone that goes on over the tip: 3 / 4 is its slope.
        let sides: Vec<_> = lines.iter().filter(|l| l.span == Span::Line).collect();
        let above = up.sin().abs() * 3.0 >= 4.0 * up.cos();
        assert_eq!(
            (sides.len(), sides.iter().any(|l| l.hidden)),
            (if above { 0 } else { 2 }, false),
            "{up}: {lines:?}"
        );
        // From the tip to where the ellipse of the rim is touched.
        let far = 4.0 * up.cos();
        let touch = (far * far - (3.0 * up.sin()).powi(2)).max(0.0).sqrt() / far;
        let tip = Point2::new(0.0, far);
        let side = tip.distance(Point2::new(3.0 * touch, 9.0 * up.sin().powi(2) / far));
        assert!(sides.iter().all(|l| (l.ends[0].distance(l.ends[1]) - side).abs() < 1e-6), "{up}: {side} {sides:?}");
        // The rim is whole from below, and as much of it as lies on the near side from above.
        let hidden = lines.iter().any(|l| l.hidden);
        assert_eq!(hidden, up > 1e-9 && !above, "{up}: {lines:?}");
    }
}

/// Corners in whole numbers or anywhere, some on the axis, some sides bent.
fn outline() -> impl Strategy<Value = Round> {
    let corner = (0u8..7, 0u8..12, 0u8..5, prop_oneof![Just(0.0), -0.4..0.4f64]);
    (proptest::collection::vec(corner, 3..7), any::<bool>()).prop_map(|(all, off)| {
        let at = |i: usize| {
            let (x, y, _, by) = all[i];
            let x = if x == 0 { 0.0 } else { f64::from(x) + if off { by } else { 0.0 } };
            (x, f64::from(y) - 5.0 + if off { by } else { 0.0 })
        };
        let side = |i: usize| {
            let ((x, y), (u, v)) = (at(i), at((i + 1) % all.len()));
            let bend = [0.0, 0.0, 0.4, -0.4, 0.0][usize::from(all[i].2)];
            let middle = (0.5 * (x + u) - bend * (v - y), 0.5 * (y + v) + bend * (u - x));
            (at(i), if bend == 0.0 || (x, y) == (u, v) { Span::Line } else { arc(middle.0, middle.1, bend > 0.0) })
        };
        (0..all.len()).map(side).collect()
    })
}

/// A ball between two heights, or a bowl cut out of a block, or a ball with a cone on it.
fn ball() -> impl Strategy<Value = Round> {
    (1.5..5.0f64, -1.4..0.6f64, 0.3..2.0f64, 0..3u8).prop_map(|(r, low, by, kind)| {
        let (a, b) = (low, (low + by).min(1.45));
        let [p, q] = [a, b].map(|t| (r * t.cos(), r * t.sin()));
        match kind {
            0 => vec![((0.0, p.1), Span::Line), (p, arc(0.0, 0.0, true)), (q, Span::Line), ((0.0, q.1), Span::Line)],
            1 => vec![((6.0, p.1), Span::Line), ((6.0, q.1), Span::Line), (q, arc(0.0, 0.0, false)), (p, Span::Line)],
            _ => vec![
                ((0.0, p.1), Span::Line),
                (p, arc(0.0, 0.0, true)),
                (q, Span::Line),
                ((0.0, q.1 + 2.0), Span::Line),
            ],
        }
    })
}

proptest! {
    #![proptest_config(ProptestConfig { max_global_rejects: 20_000, ..ProptestConfig::with_cases(20) })]

    /// Shapes of straight sides and of parts of balls and rings, seen from any height, some cut by the plane of the view.
    #[test]
    fn cones_balls_and_rings_seen(
        r in prop_oneof![outline(), ball()], way in 0.0..6.2f64, up in -1.5..1.5f64, place in place(),
        from in prop_oneof![Just(30.0), -3.0..3.0f64],
    ) {
        let Ok(made) = about_y(std::slice::from_ref(&r), None) else { return Err(TestCaseError::reject("no solid")) };
        let z = Dir3::new(Vec3::new(up.cos() * way.cos(), up.sin(), -up.cos() * way.sin())).unwrap();
        let own = Frame::new(Point3::new(0.0, 0.5, 0.0) + z * from, z, Dir3::new(Vec3::new(0.0, 1.0, 0.0).cross(z.vec())));
        let there = Frame::new(place.apply_point(own.origin), place.apply_dir(own.z()), Some(place.apply_dir(own.x())));
        let tight = |q: Point2| q.x.abs() < 0.5;
        sees(&made.body, &place, &own, &there, Fineness { bow: 2e-3, turn: 0.1 }, &tight, &|| format!("{r:?} way {way:?} up {up} from {from}"))?;
    }

    #[test]
    fn turned_shapes_seen(
        r in outline(), way in prop_oneof![Just(None), (0u8..8).prop_map(|k| Some(f64::from(k) * PI / 4.0)), (0.0..6.2f64).prop_map(Some)],
        place in place(), from in prop_oneof![Just(30.0), Just(0.0)],
    ) {
        let Ok(made) = about_y(std::slice::from_ref(&r), None) else { return Err(TestCaseError::reject("no solid")) };
        let own = eye(way, from);
        let there = Frame::new(place.apply_point(own.origin), place.apply_dir(own.z()), Some(place.apply_dir(own.x())));
        let tight = |q: Point2| q.x.abs() < 0.5 && (way.is_some() || q.y.abs() < 0.5);
        sees(&made.body, &place, &own, &there, Fineness { bow: 2e-3, turn: 0.1 }, &tight, &|| format!("{r:?} way {way:?} from {from}"))?;
    }
}
