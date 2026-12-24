//! What lies inside an outline, held against the arrangement: an outline lies in another when no face is in the one
//! and out of the other.

use ludwig_math::tol::Tol;
use ludwig_math::vec::Point2;
use ludwig_plane::curve::{Arc, Curve, Seg};
use ludwig_plane::graph::arrange;
use ludwig_plane::nest::{Lies, Outline, outermost};
use proptest::prelude::*;

const TOL: Tol = Tol::RESOLUTION;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn seg(a: Point2, b: Point2) -> Curve {
    Curve::Seg(Seg::new(a, b, TOL).unwrap())
}

fn arc(c: Point2, a: Point2, b: Point2) -> Curve {
    Curve::Arc(Arc::new(c, a, b, true, TOL).unwrap())
}

fn polygon(corners: &[(f64, f64)]) -> Vec<Curve> {
    let n = corners.len();
    (0..n).map(|i| (corners[i], corners[(i + 1) % n])).map(|(a, b)| seg(p(a.0, a.1), p(b.0, b.1))).collect()
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Vec<Curve> {
    polygon(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)])
}

fn outline(curves: &[Curve]) -> Outline {
    Outline::of(curves, TOL).unwrap()
}

fn lies(a: &[Curve], b: &[Curve]) -> Lies {
    outline(a).lies(&outline(b), TOL)
}

const INSIDE: Lies = Lies::In { touching: false };
const TOUCHING: Lies = Lies::In { touching: true };

#[test]
fn an_outline_that_shares_an_edge_or_a_corner_is_inside() {
    let room = rect(0.0, 0.0, 10.0, 10.0);
    assert_eq!(lies(&rect(2.0, 2.0, 3.0, 3.0), &room), INSIDE);
    assert_eq!(lies(&rect(0.0, 2.0, 3.0, 3.0), &room), TOUCHING, "one edge on the other's");
    assert_eq!(lies(&rect(0.0, 0.0, 10.0, 3.0), &room), TOUCHING, "three edges on the other's");
    assert_eq!(lies(&polygon(&[(0.0, 5.0), (5.0, 3.0), (5.0, 7.0)]), &room), TOUCHING, "one corner on an edge");
    assert_eq!(lies(&room, &room), Lies::Same);
    assert_eq!(lies(&polygon(&[(10.0, 10.0), (10.0, 0.0), (0.0, 0.0), (0.0, 10.0)]), &room), Lies::Same, "run back");
}

#[test]
fn an_outline_beside_across_or_around_is_out() {
    let room = rect(0.0, 0.0, 10.0, 10.0);
    assert_eq!(lies(&rect(12.0, 0.0, 3.0, 3.0), &room), Lies::Out);
    assert_eq!(lies(&rect(10.0, 0.0, 3.0, 3.0), &room), Lies::Out, "an edge shared from outside");
    assert_eq!(lies(&rect(8.0, 2.0, 5.0, 3.0), &room), Lies::Out);
    assert_eq!(lies(&room, &rect(2.0, 2.0, 3.0, 3.0)), Lies::Out);
    // Every corner and every middle of an edge is inside; a notch reaches in between them.
    let notched =
        polygon(&[(0.0, 0.0), (3.0, 0.0), (3.0, 6.0), (3.5, 6.0), (3.5, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]);
    assert_eq!(lies(&rect(1.0, 2.0, 8.0, 7.0), &notched), Lies::Out);
}

#[test]
fn a_bow_counts_as_it_runs() {
    // A half disc on the edge x = 0 to 8, y = 0: its ends lie inside the narrow room and its bow goes out.
    let bow = vec![arc(p(4.0, 1.0), p(8.0, 1.0), p(0.0, 1.0)), seg(p(0.0, 1.0), p(8.0, 1.0))];
    assert_eq!(lies(&bow, &rect(-1.0, 0.0, 10.0, 4.0)), Lies::Out);
    assert_eq!(lies(&bow, &rect(-1.0, 0.0, 10.0, 5.0)), TOUCHING, "the bow touches the edge");
    assert_eq!(lies(&bow, &rect(-1.0, 0.0, 10.0, 6.0)), INSIDE);
    // Two that share the bow, cut at other places.
    let quarter =
        vec![arc(p(4.0, 1.0), p(8.0, 1.0), p(4.0, 5.0)), seg(p(4.0, 5.0), p(4.0, 1.0)), seg(p(4.0, 1.0), p(8.0, 1.0))];
    assert_eq!(lies(&quarter, &bow), TOUCHING);
    assert_eq!(lies(&bow, &quarter), Lies::Out);
}

#[test]
fn the_outermost_are_those_in_no_other() {
    let hole = outline(&rect(0.0, 0.0, 10.0, 10.0));
    let (left, right) = (outline(&rect(0.0, 0.0, 5.0, 10.0)), outline(&rect(5.0, 0.0, 5.0, 10.0)));
    let apart = outline(&rect(20.0, 0.0, 5.0, 5.0));
    let of = |all: &[&Outline]| (0..all.len()).filter(|&i| outermost(all, i, TOL)).collect::<Vec<_>>();
    assert_eq!(of(&[&left, &hole, &right, &apart, &hole]), [1, 3], "of two alike the first stands");
    assert_eq!(of(&[&left, &right]), [0, 1]);
}

#[test]
fn an_open_line_is_closed_and_a_point_is_nothing() {
    let open = Outline::through(&[p(0.0, 0.0), p(4.0, 0.0), p(4.0, 0.0), p(4.0, 4.0)], TOL).unwrap();
    assert!(open.holds(p(3.0, 1.0)) && !open.holds(p(1.0, 3.0)));
    assert!(Outline::through(&[p(1.0, 1.0), p(1.0, 1.0)], TOL).is_none());
}

/// Shapes on a small grid, so that corners and edges often fall together: rectangles, an L, a triangle, a half disc.
fn shape() -> impl Strategy<Value = Vec<Curve>> {
    (0..4u8, 0..5i32, 0..5i32, 1..5i32, 1..5i32).prop_map(|(kind, x, y, w, h)| {
        let (x, y, w, h) = (f64::from(x), f64::from(y), f64::from(w), f64::from(h));
        match kind {
            0 => rect(x, y, w, h),
            1 => polygon(&[
                (x, y),
                (x + 2.0 * w, y),
                (x + 2.0 * w, y + h),
                (x + w, y + h),
                (x + w, y + 2.0 * h),
                (x, y + 2.0 * h),
            ]),
            2 => polygon(&[(x, y), (x + w, y), (x, y + h)]),
            _ => vec![arc(p(x + w, y), p(x + 2.0 * w, y), p(x, y)), seg(p(x, y), p(x + 2.0 * w, y))],
        }
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]
    #[test]
    fn inside_is_what_the_faces_say(a in shape(), b in shape()) {
        let all: Vec<Curve> = a.iter().chain(&b).copied().collect();
        let Ok(g) = arrange(&all, TOL) else { return Ok(()) };
        let (of_a, of_b) = (g.windings_of(&all, |i| i < a.len()), g.windings_of(&all, |i| i >= a.len()));
        let faces = || of_a.iter().zip(&of_b).map(|(a, b)| (*a != 0, *b != 0));
        let (out, more) = (faces().any(|f| f == (true, false)), faces().any(|f| f == (false, true)));
        let found = lies(&a, &b);
        prop_assert_eq!(found == Lies::Out, out, "{:?}", found);
        prop_assert_eq!(found == Lies::Same, !out && !more, "{:?}", found);
    }
}
