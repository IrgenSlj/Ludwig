//! Lines drawn in a view, and what of each lies behind the bodies.

use crate::rig::{circle, prism, rect, round_prism};
use ludwig_kernel::{Body, Laid, Scene};
use ludwig_math::area::Span;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point2, Point3, Vec3};
use proptest::prelude::*;

/// Seen along y from the front, as far before the bodies as they need: x to the right and z up, and a depth is less than 0 by y.
fn front() -> Frame {
    Frame::new(Point3::ORIGIN, -Dir3::Y, Some(Dir3::X))
}

fn block(x: [f64; 2], y: [f64; 2], z: [f64; 2]) -> Body {
    Body::new(prism(&rect(x[0], y[0], x[1], y[1]), &[], z[0], z[1] - z[0])).unwrap()
}

/// A straight line from one place in the model to another, as the front shows it.
fn line(a: [f64; 3], b: [f64; 3]) -> Laid {
    Laid { ends: [a, b].map(|p| Point2::new(p[0], p[2])), span: Span::Line, depth: [-a[1], -b[1]] }
}

/// What of each lies behind the bodies, in thousandths of its length.
fn behind(bodies: &[&Body], lines: &[Laid]) -> Vec<Vec<[i64; 2]>> {
    let all: Vec<_> = bodies.iter().enumerate().map(|(i, b)| (i, *b, Transform::IDENTITY)).collect();
    let found = Scene::new(&front()).behind(&all, |_| false, lines).unwrap();
    found.into_iter().map(|of| of.into_iter().map(|s| s.map(|t| (t * 1000.0).round() as i64)).collect()).collect()
}

#[test]
fn a_line_before_in_and_behind_a_box() {
    let b = block([10.0, 30.0], [10.0, 20.0], [0.0, 30.0]);
    let level = |y: f64| line([0.0, y, 15.0], [40.0, y, 15.0]);
    let inside = |y: f64| line([12.0, y, 15.0], [28.0, y, 15.0]);
    let lines = [level(5.0), level(15.0), level(25.0), inside(5.0), inside(15.0), inside(25.0)];
    let part = vec![[250, 750]];
    let whole = vec![[0, 1000]];
    assert_eq!(behind(&[&b], &lines), [vec![], part.clone(), part, vec![], whole.clone(), whole]);
    // On its front it is seen, and on its back not.
    assert_eq!(behind(&[&b], &[inside(10.0), inside(20.0)]), [vec![], vec![[0, 1000]]]);
    // Along an edge of it there is nothing before one side.
    let under = line([12.0, 25.0, 0.0], [28.0, 25.0, 0.0]);
    assert_eq!(behind(&[&b], &[under]), [Vec::<[i64; 2]>::new()]);
}

#[test]
fn a_line_that_goes_into_the_depth_is_hidden_from_the_face_it_goes_through() {
    let b = block([0.0, 40.0], [10.0, 20.0], [0.0, 30.0]);
    // In through the front at a quarter; of its way behind the box all lies in its outline.
    assert_eq!(behind(&[&b], &[line([5.0, 5.0, 15.0], [35.0, 25.0, 15.0])]), [vec![[250, 1000]]]);
    assert_eq!(behind(&[&b], &[line([35.0, 25.0, 15.0], [5.0, 5.0, 15.0])]), [vec![[0, 750]]]);
    // A post is round: seen at its middle it begins at 10 - 5.
    let post = Body::new(round_prism(&circle(20.0, 10.0, 5.0), &[], 0.0, 30.0)).unwrap();
    assert_eq!(behind(&[&post], &[line([20.0, 0.0, 5.0], [20.0, 20.0, 25.0])]), [vec![[250, 1000]]]);
}

#[test]
fn a_bent_line_is_split_where_an_edge_crosses_it() {
    let b = block([0.0, 50.0], [10.0, 20.0], [-50.0, 50.0]);
    let at = Point2::new(0.0, 10.0);
    let whole =
        |depth: f64| Laid { ends: [at; 2], span: Span::Arc { center: Point2::ORIGIN, ccw: true }, depth: [depth; 2] };
    // From the top on, left round to the foot, then right behind the box.
    assert_eq!(behind(&[&b], &[whole(-30.0), whole(-5.0)]), [vec![[500, 1000]], vec![]]);
}

#[test]
fn a_look_at_other_bodies_comes_first_and_glass_hides_nothing() {
    let (b, far) = (block([10.0, 30.0], [10.0, 20.0], [0.0, 30.0]), line([0.0, 25.0, 15.0], [40.0, 25.0, 15.0]));
    let mut scene = Scene::new(&front());
    let mut of = |glass: bool, x: f64| {
        let at = Transform::translation(Vec3::new(x, 0.0, 0.0));
        scene.behind(&[((glass, x as i64), &b, at)], |key| key.0, &[far]).unwrap().remove(0)
    };
    assert_eq!(of(false, 0.0), [[0.25, 0.75]]);
    assert_eq!(of(false, 10.0), [[0.5, 1.0]]);
    assert!(of(true, 10.0).is_empty());
    assert_eq!(of(false, 0.0), [[0.25, 0.75]]);
}

proptest! {
    /// Against a look at many places of it: a box hides what its outline covers and what lies farther than its front there.
    #[test]
    fn many_places_say_the_same(
        from in prop::array::uniform3(-20.0..60.0f64), till in prop::array::uniform3(-20.0..60.0f64),
        x in 0.0..20.0f64, y in 0.0..20.0f64, wide in 5.0..20.0f64,
    ) {
        let (from, till) = (from.map(f64::round), till.map(f64::round));
        prop_assume!(from[0] != till[0] && from[1] >= 0.0 && till[1] >= 0.0);
        let b = block([x, x + wide], [y, y + wide], [0.0, 30.0]);
        let all = [(0, &b, Transform::IDENTITY)];
        let found = Scene::new(&front()).behind(&all, |_| false, &[line(from, till)]).unwrap().remove(0);
        for n in 0..200 {
            let t = (f64::from(n) + 0.5) / 200.0;
            let [px, py, pz] = [0, 1, 2].map(|i| from[i] + (till[i] - from[i]) * t);
            // How far inside what is hidden it lies: too near its rim is not asked.
            let deep = (px - x).min(x + wide - px).min(pz).min(30.0 - pz).min(py - y);
            if deep.abs() > 0.01 {
                let hidden = found.iter().any(|s| s[0] <= t && t <= s[1]);
                prop_assert_eq!(hidden, deep > 0.0, "{} of {:?}", t, &found);
            }
        }
    }
}
