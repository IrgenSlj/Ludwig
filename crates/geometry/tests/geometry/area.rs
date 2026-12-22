//! A profile's area and direction, and a section's, wherever they lie in the project.
//!
//! At 8.5 km a coordinate is stored to the nearest 1.9e-9 mm, so a boundary's area is known to about its length times
//! half of that. The code may add no more than rounding of its own.

use glam::DVec2;
use ludwig_geometry::profile::{Curve2, Profile, ProfileError, Segment, SegmentId, loop_signed_area, section_area};

const TOL: f64 = 1e-3;
/// 8.5 km from the origin, near the edge of the project.
const FAR: DVec2 = DVec2::new(8_500_000.0, 8_500_000.0);
/// The spacing of stored coordinates there.
const SPACING: f64 = 1.862_645_149_230_957e-9;

fn at(o: DVec2, x: f64, y: f64) -> DVec2 {
    o + DVec2::new(x, y)
}

fn named(curves: Vec<Curve2>) -> Vec<Segment> {
    curves.into_iter().enumerate().map(|(i, curve)| Segment { id: SegmentId::new(format!("s{i}")), curve }).collect()
}

fn square(o: DVec2, side: f64) -> Profile {
    Profile::rectangle("q", o, at(o, side, side), TOL).unwrap()
}

/// A chord of length 2 `half` along x, closed by an arc over it.
fn cap(o: DVec2, half: f64, radius: f64) -> Vec<Curve2> {
    let (a, b) = (at(o, 0.0, 0.0), at(o, 2.0 * half, 0.0));
    let below = -((radius - half) * (radius + half)).sqrt();
    vec![Curve2::Line { from: a, to: b }, Curve2::Arc { from: b, to: a, center: at(o, half, below), radius, ccw: true }]
}

/// The cap's area, by its angle's series: no cancellation when the arc is shallow.
fn cap_area(half: f64, radius: f64) -> f64 {
    let theta = 2.0 * (half / radius).asin();
    let t2 = theta * theta;
    let series: f64 = (1..=9).rev().fold(0.0, |s, k| {
        let n = f64::from(2 * k);
        t2 / (n * (n + 1.0)) * (1.0 - s)
    });
    0.5 * radius * radius * theta * series
}

fn reversed(curves: &[Curve2]) -> Vec<Curve2> {
    let back = |c: &Curve2| match *c {
        Curve2::Line { from, to } => Curve2::Line { from: to, to: from },
        Curve2::Arc { from, to, center, radius, ccw } => Curve2::Arc { from: to, to: from, center, radius, ccw: !ccw },
    };
    curves.iter().rev().map(back).collect()
}

#[test]
fn small_squares_far_out_keep_their_area_and_direction() {
    for o in [DVec2::ZERO, FAR, -FAR, DVec2::new(8.5e6, -8.5e6)] {
        for side in [0.05, 0.1, 1.0, 1200.0] {
            let q = square(o, side);
            let budget = 4.0 * side * SPACING;
            assert!((q.signed_area() - side * side).abs() <= budget, "{side} at {o}: {}", q.signed_area());
            assert!(q.is_ccw());
            let curves: Vec<_> = q.segments().iter().map(|s| s.curve).collect();
            let back = Profile::new(named(reversed(&curves)), TOL).unwrap();
            assert!((back.signed_area() + side * side).abs() <= budget && !back.is_ccw(), "{side} at {o}, reversed");
        }
    }
}

#[test]
fn a_long_thin_strip_keeps_its_area() {
    let p = Profile::rectangle("strip", FAR, at(FAR, 12_000.0, 0.05), TOL).unwrap();
    assert!((p.area() - 600.0).abs() <= 24_000.0 * SPACING, "{}", p.area());
}

#[test]
fn shallow_arcs_keep_their_area_near_and_far() {
    for o in [DVec2::ZERO, FAR] {
        // Rises of 0.125 mm, 0.05 mm and 0.002 mm.
        for (half, radius) in [(50.0, 10_000.0), (10.0, 1_000.0), (2.0, 1_000.0)] {
            let p = Profile::new(named(cap(o, half, radius)), TOL).unwrap();
            let (is, must) = (p.signed_area(), cap_area(half, radius));
            assert!((is - must).abs() <= 6.0 * half * SPACING, "{half} on {radius} at {o}: {is} for {must}");
            let back = Profile::new(named(reversed(&cap(o, half, radius))), TOL).unwrap();
            assert!((back.signed_area() + must).abs() <= 6.0 * half * SPACING, "reversed: {}", back.signed_area());
        }
    }
}

#[test]
fn a_hole_far_out_is_inside_and_leaves_the_right_area() {
    let outer = square(FAR, 0.5);
    let hole = square(at(FAR, 0.2, 0.2), 0.1);
    assert!((outer.area() - hole.area() - 0.24).abs() <= 2.4 * SPACING);
    for s in hole.segments() {
        assert!(outer.contains_point(s.curve.start()));
    }
    assert!(!hole.contains_point(outer.segments()[0].curve.start()));
    assert!((outer.clearance_to(&hole, TOL).distance_mm - 0.2).abs() <= 2.0 * SPACING);
}

#[test]
fn joints_within_the_tolerance_do_not_change_the_area_with_the_place() {
    // Each side starts 0.0005 mm from where the one before it ends.
    let loose = |o: DVec2| {
        let c = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        let side = |i: usize| {
            let (a, b) = (c[i], c[(i + 1) % 4]);
            Curve2::Line { from: at(o, a.0 + 0.0005, a.1), to: at(o, b.0, b.1) }
        };
        Profile::new(named((0..4).map(side).collect()), TOL).unwrap().signed_area()
    };
    assert!((loose(DVec2::ZERO) - 100.0).abs() < 0.02, "{}", loose(DVec2::ZERO));
    assert!((loose(FAR) - loose(DVec2::ZERO)).abs() <= 40.0 * SPACING, "{} there", loose(FAR));
}

#[test]
fn an_arc_with_both_ends_and_its_joint_off_by_the_tolerance_is_measured() {
    // One end 0.9 of the tolerance outside the circle, the other as far inside, and the next side starts lower.
    let off = 0.9 * TOL;
    let (a, b) = (DVec2::new(-off, 0.0), DVec2::new(20.0 - off, 0.0));
    let arc = Curve2::Arc { from: b, to: a, center: DVec2::new(10.0, 0.0), radius: 10.0, ccw: true };
    let base = Curve2::Line { from: a - DVec2::new(0.0, off), to: b };
    let p = Profile::new(named(vec![base, arc]), TOL).unwrap();
    assert!((p.area() - 50.0 * std::f64::consts::PI).abs() < 20.0 * TOL, "{}", p.area());
}

#[test]
fn a_boundary_without_area_is_still_refused_far_out() {
    let (a, b, c) = (at(FAR, 0.0, 0.0), at(FAR, 10.0, 0.0), at(FAR, 20.0, 0.0));
    let lines = [(a, b), (b, c), (c, a)].map(|(from, to)| Curve2::Line { from, to });
    let refused = Profile::new(named(lines.to_vec()), TOL).unwrap_err();
    assert!(matches!(refused, ProfileError::SelfIntersection { .. } | ProfileError::ZeroArea { .. }), "{refused}");
}

type Edge = (bool, DVec2, DVec2, DVec2, Option<f64>);

/// A profile's boundary as a kernel reports a section: ends, middle and radius.
fn cut(curves: &[Curve2]) -> Vec<Edge> {
    let edge = |c: &Curve2| {
        let r = if let Curve2::Arc { radius, .. } = *c { Some(radius) } else { None };
        (r.is_some(), c.start(), c.point_at(0.5), c.end(), r)
    };
    curves.iter().map(edge).collect()
}

fn ring(q: &Profile) -> Vec<Edge> {
    cut(&q.segments().iter().map(|s| s.curve).collect::<Vec<_>>())
}

#[test]
fn a_section_loop_has_its_area_wherever_it_lies() {
    for o in [DVec2::ZERO, FAR] {
        for side in [0.05, 0.1] {
            let is = loop_signed_area(&ring(&square(o, side))).unwrap();
            assert!((is - side * side).abs() <= 4.0 * side * SPACING, "{side} at {o}: {is}");
        }
        for (half, radius) in [(50.0, 10_000.0), (10.0, 1_000.0)] {
            let (up, must) = (cap(o, half, radius), cap_area(half, radius));
            let (is, back) = (loop_signed_area(&cut(&up)).unwrap(), loop_signed_area(&cut(&reversed(&up))).unwrap());
            assert!((is - must).abs() <= 6.0 * half * SPACING, "{half} on {radius} at {o}: {is} for {must}");
            assert!((back + must).abs() <= 6.0 * half * SPACING, "{back} for -{must}");
        }
        // More than half a circle, either way round.
        let (r, a, b) = (100.0, at(o, 0.0, 0.0), at(o, 60.0, 0.0));
        let big = [
            Curve2::Line { from: a, to: b },
            Curve2::Arc { from: b, to: a, center: at(o, 30.0, (r * r - 900.0_f64).sqrt()), radius: r, ccw: true },
        ];
        let must = std::f64::consts::PI * r * r - cap_area(30.0, r);
        assert!((loop_signed_area(&cut(&big)).unwrap() - must).abs() < 1e-5, "a major arc at {o}");
        assert!((loop_signed_area(&cut(&reversed(&big))).unwrap() + must).abs() < 1e-5, "and back");
    }
}

#[test]
fn a_section_counts_outers_apart_holes_and_islands() {
    for o in [DVec2::ZERO, FAR] {
        let q = |x: f64, y: f64, side: f64| ring(&square(at(o, x, y), side));
        let (left, hole, island) = (q(0.0, 0.0, 1.0), q(0.2, 0.2, 0.6), q(0.4, 0.4, 0.1));
        let (right, slot) = (q(5.0, 0.0, 1.0), q(5.45, 0.45, 0.1));
        let must = (1.0 - 0.36 + 0.01) + (1.0 - 0.01);
        let near = |loops: &[Vec<Edge>], must: f64| {
            let is = section_area(loops).unwrap();
            assert!((is - must).abs() <= 12.0 * SPACING, "{is} for {must} at {o}");
        };
        near(&[left.clone(), hole.clone(), island.clone(), right.clone(), slot.clone()], must);
        near(&[slot, island, right, hole.clone(), left.clone()], must);
        // A kernel's loops may run either way.
        let turned = hole.iter().rev().map(|&(c, s, m, e, r)| (c, e, m, s, r)).collect();
        near(&[left, turned], 0.64);
        // A small square in the round of a cap, and one beside it, both within the cap's box.
        let round = |x: f64, y: f64| section_area(&[cut(&cap(o, 10.0, 11.0)), q(x, y, 0.5)]).unwrap();
        assert!((round(10.0, 5.0) - (cap_area(10.0, 11.0) - 0.25)).abs() < 1e-7, "in the cap at {o}");
        assert!((round(0.2, 6.0) - (cap_area(10.0, 11.0) + 0.25)).abs() < 1e-7, "beside it at {o}");
    }
}

#[test]
fn a_section_that_cannot_be_measured_gives_no_area() {
    let mut open = ring(&square(DVec2::ZERO, 10.0));
    open.pop();
    assert_eq!(loop_signed_area(&open), None, "the last side is missing");
    assert_eq!(loop_signed_area(&[]), None);
    let arc = |change: fn(&mut Edge)| {
        let mut loop_ = cut(&cap(DVec2::ZERO, 10.0, 11.0));
        change(&mut loop_[1]);
        loop_signed_area(&loop_)
    };
    assert!(arc(|_| ()).is_some());
    assert_eq!(arc(|e| e.4 = None), None, "an arc without its radius");
    assert_eq!(arc(|e| e.4 = Some(5.0)), None, "a radius that cannot reach both ends");
    assert_eq!(arc(|e| e.2 = DVec2::new(10.0, 0.0)), None, "an arc through three points on a line");
    assert_eq!(section_area(&[]), None, "nothing was cut");
    assert_eq!(section_area(&[ring(&square(DVec2::ZERO, 10.0)), open]), None, "one bad loop, no area");
}
