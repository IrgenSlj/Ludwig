//! What is seen of turned bodies: closed forms, and rays through their triangles.

use crate::rig::{Round, arc, circle, straight};
use crate::round_booleans::place;
use crate::seen_round::sees;
use crate::turns::{about_y, half};
use ludwig_kernel::{Body, Fineness, Seen, Unseen, seen};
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
    let slant = Frame::new(Point3::new(0.0, 50.0, 50.0), Dir3::new(Vec3::new(0.0, 1.0, 1.0)).unwrap(), None);
    assert!(matches!(seen(&[(&cone, Transform::IDENTITY)], &slant), Err(Unseen::Slanting { body: 0, .. })));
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

proptest! {
    #![proptest_config(ProptestConfig { max_global_rejects: 20_000, ..ProptestConfig::with_cases(20) })]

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
