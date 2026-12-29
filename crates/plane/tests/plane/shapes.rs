//! Closed shapes taken together, against what "covered" and "nearer than" mean point by point.

use crate::common::p;
use ludwig_math::num::{cos, sin};
use ludwig_math::tol::Tol;
use ludwig_math::vec::Point2;
use ludwig_plane::curve::{Circle, Curve};
use ludwig_plane::offset::{Fault, Join, answer};
use ludwig_plane::parts::stretch;
use ludwig_plane::path::{Path, Span};
use ludwig_plane::shapes::{How, ask, serve, shape};
use proptest::prelude::*;
use std::f64::consts::TAU;

const TOL: Tol = Tol::RESOLUTION;

fn polygon(points: &[Point2]) -> Path {
    let spans: Vec<_> = points[1..].iter().chain(&points[..1]).map(|&to| Span::Line { to }).collect();
    Path::new(points[0], &spans, TOL).unwrap()
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Path {
    polygon(&[p(x, y), p(x + w, y), p(x + w, y + h), p(x, y + h)])
}

fn circle(x: f64, y: f64, r: f64) -> Path {
    Path::from_circle(Circle::new(p(x, y), r, TOL).unwrap(), TOL).unwrap()
}

fn back(path: &Path) -> Path {
    let spans = path.curves().iter().rev().map(|c| {
        let to = c.ends().unwrap().0;
        if let Curve::Arc(a) = c { Span::Arc { center: a.center(), to, ccw: !a.ccw() } } else { Span::Line { to } }
    });
    Path::new(path.start(), &spans.collect::<Vec<_>>(), TOL).unwrap()
}

/// Spans of each loop, 0 for a full circle.
fn counts(made: &[Path]) -> Vec<usize> {
    made.iter().map(|l| if l.circle().is_some() { 0 } else { l.curves().len() }).collect()
}

fn holds(made: &[Path], at: Point2) -> bool {
    made.iter().filter(|l| l.holds(at)).count() % 2 == 1
}

fn far(path: &Path, at: Point2) -> f64 {
    path.curves().iter().filter_map(|c| c.nearest(at)).map(|(_, n)| n.distance(at)).fold(f64::MAX, f64::min)
}

#[test]
fn two_rooms_make_one_and_a_shared_wall_goes() {
    let (a, b) = (rect(0.0, 0.0, 40.0, 30.0), rect(40.0, 0.0, 20.0, 30.0));
    let one = shape(&[a.clone(), b.clone()], How::Union, TOL).unwrap();
    assert_eq!(counts(&one), [6], "a corner stays where two shapes met: their walls are two");
    assert_eq!(shape(&[a.clone(), b.clone()], How::Intersect, TOL), Err(Fault::Collapsed), "an edge covers nothing");
    assert_eq!(counts(&shape(&[a.clone(), back(&b)], How::Subtract, TOL).unwrap()), [4], "either way round");
    let cross = shape(&[a.clone(), rect(10.0, -10.0, 5.0, 50.0)], How::Subtract, TOL).unwrap();
    assert_eq!(counts(&cross), [4, 4], "cut through, it is two");
}

#[test]
fn a_hole_and_a_whole_circle_stay_what_they_are() {
    let (plate, bore) = (rect(0.0, 0.0, 100.0, 100.0), circle(50.0, 50.0, 10.0));
    let cut = shape(&[plate.clone(), bore.clone()], How::Subtract, TOL).unwrap();
    assert_eq!(counts(&cut), [4, 0]);
    assert_eq!(cut[1].circle(), bore.circle(), "to the bit");
    assert_eq!(counts(&shape(&[bore.clone(), plate.clone()], How::Intersect, TOL).unwrap()), [0]);
    assert_eq!(shape(&[bore.clone(), plate], How::Subtract, TOL), Err(Fault::Collapsed));
    let two = shape(&[bore.clone(), circle(200.0, 0.0, 5.0)], How::Union, TOL).unwrap();
    assert_eq!(counts(&two), [0, 0], "apart, both stay");
    assert_eq!(counts(&shape(&[bore.clone(), bore], How::Union, TOL).unwrap()), [0]);
}

#[test]
fn a_region_with_islands_grows_and_shrinks_as_one() {
    let grow = |out| How::Offset { out, join: Join::Miter { limit: 4.0 } };
    let plate = [rect(0.0, 0.0, 100.0, 100.0), circle(30.0, 50.0, 10.0), rect(60.0, 40.0, 20.0, 20.0)];
    let radius = |l: &Path| l.circle().map(|c| c.radius());
    let wide = shape(&plate, grow(4.0), TOL).unwrap();
    assert_eq!(counts(&wide), [4, 4, 0], "its outline first");
    assert_eq!(radius(&wide[2]), Some(6.0));
    let turned = [back(&plate[0]), plate[1].clone(), back(&plate[2])];
    assert_eq!(counts(&shape(&turned, grow(4.0), TOL).unwrap()), [4, 4, 0], "either way round");
    assert_eq!(counts(&shape(&plate, grow(10.0), TOL).unwrap()), [4], "both islands are closed over");
    // 10 mm lie between the circle and the square, whose offsets run into each other.
    let narrow = shape(&plate, grow(-12.0), TOL).unwrap();
    assert_eq!(narrow.len(), 2);
    assert_eq!(shape(&plate, grow(-45.0), TOL), Err(Fault::Collapsed));
}

#[test]
fn a_polygon_offset_starts_on_the_same_side_by_item_or_region() {
    let join = Join::Round;
    let corners = [p(0.0, 0.0), p(40.0, 0.0), p(40.0, 30.0), p(0.0, 30.0)];
    for mut points in [corners, corners.map(|a| p(0.8 * a.x - 0.6 * a.y, 0.6 * a.x + 0.8 * a.y))] {
        let region = shape(&[polygon(&points)], How::Offset { out: -5.0, join }, TOL).unwrap().remove(0);
        for _ in 0..points.len() {
            points.rotate_left(1);
            let ring = polygon(&points);
            for (source, d, want) in [(back(&ring), -5.0, back(&region)), (ring, 5.0, region.clone())] {
                assert_eq!(ludwig_plane::offset::path(&source, d, join, TOL).unwrap(), [want]);
            }
        }
    }
}

#[test]
fn widening_a_region_closes_a_many_sided_hole() {
    use ludwig_plane::build::{PolygonRadius, regular_polygon};

    let hole = regular_polygon(p(50.0, 50.0), p(60.0, 50.0), 4096, PolygonRadius::Inscribed, TOL).unwrap();
    let plate = [rect(0.0, 0.0, 100.0, 100.0), back(&hole)];
    let widen = |out| shape(&plate, How::Offset { out, join: Join::Bevel }, TOL).unwrap();
    let small = widen(8.0);
    assert_eq!(counts(&small), [8, 4096]);
    assert!(!holds(&small, p(50.0, 50.0)));
    let filled = widen(12.0);
    assert_eq!(counts(&filled), [8]);
    assert!(holds(&filled, p(50.0, 50.0)));
}

#[test]
fn a_question_in_bytes_gets_the_same_answer() {
    let paths = [rect(0.0, 0.0, 10.0, 10.0), circle(10.0, 5.0, 3.0)];
    for how in [How::Union, How::Subtract, How::Intersect, How::Offset { out: 1.5, join: Join::Round }] {
        let question = ask(&paths, how, TOL);
        assert_eq!(answer(&serve(&question).unwrap(), TOL), Some(shape(&paths, how, TOL)));
        assert_eq!(serve(&question[..question.len() - 1]), Some(Vec::new()));
    }
    assert_eq!(serve(&[3, 0]), None, "an offset question");
}

#[test]
fn a_stretch_is_told_by_the_old_curves_parameters() {
    let line = |a: f64, b: f64| polygon(&[p(a, 0.0), p(b, 0.0), p(0.0, 50.0)]).curves()[0];
    let near = |got: Option<(f64, f64)>, want: (f64, f64)| {
        let got = got.unwrap();
        assert!((got.0 - want.0).abs() < 1e-12 && (got.1 - want.1).abs() < 1e-12, "{got:?} for {want:?}");
    };
    near(stretch(&line(10.0, 20.0), &line(16.0, 5.0), TOL), (0.6, -0.5));
    assert_eq!(stretch(&line(10.0, 20.0), &line(20.0, 30.0), TOL), None, "end to end");
    let whole = Curve::Circle(circle(0.0, 0.0, 10.0).circle().unwrap());
    let halves = circle(0.0, 0.0, 10.0);
    near(stretch(&whole, &halves.curves()[1], TOL), (0.5, 1.0));
    near(stretch(&halves.curves()[1], &whole, TOL), (-1.0, 1.0));
    assert_eq!(stretch(&halves.curves()[0], &halves.curves()[1], TOL), None);
}

/// A star of 3 to 7 corners about a centre: closed, and never across itself.
fn star() -> impl Strategy<Value = Path> {
    let at = prop::collection::vec((0.1..0.9f64, 15.0..60.0f64), 3..8);
    (at, -30.0..30.0f64, -30.0..30.0f64).prop_map(|(corners, x, y)| {
        let n = corners.len() as f64;
        let corner = |(i, (a, r)): (usize, &(f64, f64))| {
            let angle = (i as f64 + a) / n * TAU;
            p(x + r * cos(angle), y + r * sin(angle))
        };
        polygon(&corners.iter().enumerate().map(corner).collect::<Vec<_>>())
    })
}

proptest! {
    #[test]
    fn a_point_is_covered_as_the_shapes_cover_it(a in star(), b in star(), r in 5.0..40.0f64) {
        let paths = [a, b, circle(3.0, 4.0, r)];
        for how in [How::Union, How::Subtract, How::Intersect] {
            let made = match shape(&paths, how, TOL) {
                Err(Fault::Collapsed) => Vec::new(),
                Err(Fault::Arranged(_)) => continue,
                made => made.unwrap(),
            };
            for i in 0..400 {
                let at = p(f64::from(i % 20) * 9.7 - 92.0, f64::from(i / 20) * 9.7 - 92.0);
                if paths.iter().any(|l| far(l, at) < 1e-3) { continue }
                let on = paths.each_ref().map(|l| l.holds(at));
                let want = match how {
                    How::Union => on[0] | on[1] | on[2],
                    How::Subtract => on[0] & !on[1] & !on[2],
                    _ => on[0] & on[1] & on[2],
                };
                prop_assert_eq!(holds(&made, at), want, "{:?} at {:?}", how, at);
            }
        }
    }

    #[test]
    fn a_region_reaches_as_far_as_it_is_asked(island in star(), out in -25.0..25.0f64) {
        let paths = [rect(-120.0, -110.0, 240.0, 220.0), island, circle(95.0, 85.0, 12.0)];
        let made = match shape(&paths, How::Offset { out, join: Join::Round }, TOL) {
            Err(Fault::Arranged(_)) => return Ok(()),
            made => made.unwrap(),
        };
        for i in 0..900 {
            let at = p(f64::from(i % 30) * 10.3 - 150.0, f64::from(i / 30) * 10.3 - 150.0);
            let off = paths.iter().map(|l| far(l, at)).fold(f64::MAX, f64::min);
            if (off - out.abs()).abs() < 1e-3 || off < 1e-3 { continue }
            let within = paths[0].holds(at) && !paths[1].holds(at) && !paths[2].holds(at);
            let want = if out > 0.0 { within || off < out } else { within && off > -out };
            prop_assert_eq!(holds(&made, at), want, "{} at {:?}", out, at);
        }
    }
}
