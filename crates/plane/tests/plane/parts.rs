//! Paths cut at places along them, and parted evenly.

use ludwig_math::tol::Tol;
use ludwig_math::vec::Point2;
use ludwig_plane::curve::{Circle, Curve, Refusal};
use ludwig_plane::parts::{Spot, cut, even, nearest};
use ludwig_plane::path::{Path, Span};

const TOL: Tol = Tol::RESOLUTION;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

/// A line of 100, then a half circle of radius 10 up.
fn hook() -> Path {
    let spans = [Span::Line { to: p(100.0, 0.0) }, Span::Arc { center: p(100.0, 10.0), to: p(100.0, 20.0), ccw: true }];
    Path::new(p(0.0, 0.0), &spans, TOL).unwrap()
}

#[test]
fn the_pieces_join_end_to_end_and_say_which_stretch_they_are() {
    let spots =
        [Spot { span: 1, t: 0.5 }, Spot { span: 0, t: 0.25 }, Spot { span: 0, t: 1.0 }, Spot { span: 0, t: 0.0 }];
    let made = cut(&hook(), &spots, TOL).unwrap();
    assert_eq!(made.at, [3, 1, 2, 0], "a corner and an end cut nothing");
    let said: Vec<_> = made.pieces.iter().map(|p| (p.span, p.from, p.till)).collect();
    assert_eq!(said, [(0, 0.0, 0.25), (0, 0.25, 1.0), (1, 0.0, 0.5), (1, 0.5, 1.0)]);
    for two in made.pieces.windows(2) {
        assert_eq!(two[0].curve.ends().unwrap().1, two[1].curve.ends().unwrap().0, "one point, to the bit");
    }
    assert!(made.pieces[2].curve.ends().unwrap().1.distance(p(110.0, 10.0)) < 1e-9);
    let last = Spot { span: 1, t: 1.0 };
    assert_eq!(cut(&hook(), &[last], TOL).unwrap().at, [2]);
}

#[test]
fn a_circle_is_cut_at_two_places_or_more() {
    let circle = Path::from_circle(Circle::new(p(0.0, 0.0), 10.0, TOL).unwrap(), TOL).unwrap();
    let at = |t| Spot { span: 0, t };
    assert_eq!(cut(&circle, &[at(0.5)], TOL), Err(Refusal::Degenerate));
    assert_eq!(cut(&circle, &[at(0.0), at(1.0 - 1e-12)], TOL), Err(Refusal::Degenerate), "one place, across the east");
    let made = cut(&circle, &[at(0.75), at(0.25)], TOL).unwrap();
    assert_eq!(made.at, [1, 0]);
    assert_eq!(made.pieces.iter().map(|p| (p.from, p.till)).collect::<Vec<_>>(), [(0.25, 0.75), (0.75, 1.25)]);
    assert!(made.pieces.iter().all(|p| (p.curve.length() - 10.0 * std::f64::consts::PI).abs() < 1e-9));
}

#[test]
fn even_parts_have_one_length_across_the_corners() {
    let path = hook();
    let whole: f64 = path.curves().iter().map(Curve::length).sum();
    for count in [2, 3, 7, 40] {
        let made = cut(&path, &even(&path, count), TOL).unwrap();
        let mut from = 0;
        for upto in made.at.iter().copied().chain([made.pieces.len()]) {
            let long: f64 = made.pieces[from..upto].iter().map(|p| p.curve.length()).sum();
            assert!((long - whole / f64::from(count)).abs() < 1e-9, "{count}: {long}");
            from = upto;
        }
    }
    let circle = Path::from_circle(Circle::new(p(5.0, 5.0), 10.0, TOL).unwrap(), TOL).unwrap();
    assert_eq!(cut(&circle, &even(&circle, 5), TOL).unwrap().pieces.len(), 5);
    assert!(even(&path, 1).is_empty());
}

#[test]
fn the_nearest_place_is_on_the_nearest_span() {
    let (spot, at) = nearest(&hook(), p(40.0, 3.0)).unwrap();
    assert_eq!((spot, at), (Spot { span: 0, t: 0.4 }, p(40.0, 0.0)));
    assert_eq!(nearest(&hook(), p(130.0, 10.0)).unwrap().0.span, 1);
}
