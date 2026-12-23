//! Edges rounded and cut off, against the volumes and areas their shapes have by formula.

use crate::rig::{circle, prism, rect, round_prism};
use crate::round_booleans::place;
use crate::turns::{about_y, half};
use ludwig_kernel::{Body, Ease, Eased, EasedFrom, Join, Uneased, join};
use ludwig_math::vec::Point3;
use proptest::prelude::*;
use std::f64::consts::PI;

fn block(a: f64, b: f64, c: f64) -> Body {
    Body::new(prism(&rect(0.0, 0.0, a, b), &[], 0.0, c)).unwrap()
}

fn all(b: &Body) -> Vec<usize> {
    (0..b.joints().count()).collect()
}

/// The edges whose middle, between their ends, is where the test says.
fn at(b: &Body, on: impl Fn(Point3) -> bool) -> Vec<usize> {
    let ends = |j: [usize; 2]| j.map(|v| b.vertex(v).unwrap().at);
    b.joints().enumerate().filter(|(_, j)| ends(j.ends).iter().all(|p| on(*p))).map(|(i, _)| i).collect()
}

fn near(what: &str, got: f64, want: f64) {
    assert!((got - want).abs() <= 1e-9 * want.abs().max(1.0), "{what}: {got} for {want}");
}

fn has(what: &str, made: &Eased, volume: f64, area: f64) {
    let m = made.body.measures();
    near(what, m.volume, volume);
    near(what, m.area, area);
}

/// The inner box carried out by a ball: Steiner's formula.
fn rounded([a, b, c]: [f64; 3], r: f64) -> (f64, f64) {
    let [a, b, c] = [a, b, c].map(|l| l - 2.0 * r);
    let (faces, edges) = (2.0 * (a * b + b * c + c * a), 4.0 * (a + b + c));
    (
        a * b * c + faces * r + edges * PI * r * r / 4.0 + 4.0 / 3.0 * PI * r.powi(3),
        faces + edges * PI * r / 2.0 + 4.0 * PI * r * r,
    )
}

#[test]
fn a_box_rounded_all_over_is_a_smaller_one_and_a_ball() {
    let b = block(100.0, 60.0, 40.0);
    let made = b.with_edges_eased(&all(&b), Ease::Round(7.0)).unwrap();
    let (volume, area) = rounded([100.0, 60.0, 40.0], 7.0);
    has("all over", &made, volume, area);
    let count = |of: fn(&EasedFrom) -> bool| made.sources.iter().filter(|s| of(s)).count();
    assert_eq!(count(|s| matches!(s, EasedFrom::Edge(_))), 12);
    assert_eq!(count(|s| matches!(s, EasedFrom::Corner(_))), 8);
    assert_eq!(made.sources[..6], [0, 1, 2, 3, 4, 5].map(EasedFrom::Face));
}

#[test]
fn a_box_cut_off_all_over() {
    let ([a, b, c], d) = ([100.0, 60.0, 40.0], 7.0);
    let body = block(a, b, c);
    let made = body.with_edges_eased(&all(&body), Ease::Cut(d)).unwrap();
    // Each edge loses a prism on its triangle, and at a corner three of those share all but this much.
    let lost = d * d / 2.0 * 4.0 * (a + b + c) - 8.0 * 0.75 * d.powi(3);
    near("cut all over", made.body.measures().volume, a * b * c - lost);
}

#[test]
fn one_edge_and_two_that_are_apart() {
    let b = block(100.0, 60.0, 40.0);
    let r = 9.0;
    let quarter = (1.0 - PI / 4.0) * r * r;
    let upright = at(&b, |p| p.x == 0.0 && p.y == 0.0);
    assert_eq!(upright.len(), 1);
    let made = b.with_edges_eased(&upright, Ease::Round(r)).unwrap();
    let area = 2.0 * (6000.0 + 4000.0 + 2400.0);
    has("one", &made, 240_000.0 - quarter * 40.0, area - 2.0 * quarter - (2.0 - PI / 2.0) * r * 40.0);
    let uprights = at(&b, |p| p.x == 0.0 && p.y == 0.0);
    let more = at(&b, |p| p.x == 100.0 && p.y == 60.0);
    let made = b.with_edges_eased(&[uprights, more].concat(), Ease::Round(r)).unwrap();
    near("two", made.body.measures().volume, 240_000.0 - 2.0 * quarter * 40.0);
}

#[test]
fn a_column_has_its_rim_rounded_or_cut_off() {
    let (r, h, e) = (50.0, 300.0, 8.0);
    let column = Body::new(round_prism(&circle(20.0, -30.0, r), &[], 0.0, h)).unwrap();
    let rim = at(&column, |p| p.z == h);
    assert_eq!(rim.len(), 2);
    let whole = PI * r * r * h;
    // Pappus: the area lost, times the way of its middle.
    let quarter = (1.0 - PI / 4.0) * e * e;
    let middle = e * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI);
    let made = column.with_edges_eased(&rim, Ease::Round(e)).unwrap();
    near("round", made.body.measures().volume, whole - quarter * 2.0 * PI * (r - middle));
    let made = column.with_edges_eased(&rim, Ease::Cut(e)).unwrap();
    near("cut", made.body.measures().volume, whole - e * e / 2.0 * 2.0 * PI * (r - e / 3.0));
    // A hole's rim opens outwards.
    let slab = Body::new(round_prism(&rect_round(200.0), &[circle(100.0, 100.0, r)], 0.0, h)).unwrap();
    let rim = at(&slab, |p| p.z == h && (p.distance(Point3::new(100.0, 100.0, h)) - r).abs() < 1e-6);
    let before = slab.measures().volume;
    let made = slab.with_edges_eased(&rim, Ease::Round(e)).unwrap();
    near("sunk", made.body.measures().volume, before - quarter * 2.0 * PI * (r + middle));
}

fn rect_round(side: f64) -> crate::rig::Round {
    crate::rig::straight(&rect(0.0, 0.0, side, side))
}

#[test]
fn a_plate_with_rounded_corners_is_rounded_all_along_its_top() {
    let (a, b, c, r, e) = (300.0, 200.0, 50.0, 40.0, 12.0);
    let plate = block(a, b, c);
    let uprights: Vec<usize> = (0..12)
        .filter(|i| {
            let j = plate.joints().nth(*i).unwrap().ends.map(|v| plate.vertex(v).unwrap().at);
            j[0].x == j[1].x && j[0].y == j[1].y
        })
        .collect();
    let round = plate.with_edges_eased(&uprights, Ease::Round(r)).unwrap().body;
    let corners = (4.0 - PI) * r * r;
    near("the plan", round.measures().volume, (a * b - corners) * c);
    let top = at(&round, |p| (p.z - c).abs() < 1e-9);
    assert_eq!(top.len(), 8);
    // Its outline goes in by s where the round has come up so far: the area falls by the way round times s, less pi s².
    let way = 2.0 * (a + b) - 8.0 * r + 2.0 * PI * r;
    let lost = way * e * e * (1.0 - PI / 4.0) - PI * e.powi(3) * (5.0 / 3.0 - PI / 2.0);
    let made = round.with_edges_eased(&top, Ease::Round(e)).unwrap();
    near("the rim", made.body.measures().volume, round.measures().volume - lost);
    let made = round.with_edges_eased(&top, Ease::Cut(e)).unwrap();
    let lost = way * e * e / 2.0 - PI * e.powi(3) / 3.0;
    near("the slope", made.body.measures().volume, round.measures().volume - lost);
}

#[test]
fn an_inner_corner_is_filled() {
    let step = [(0.0, 0.0), (90.0, 0.0), (90.0, 40.0), (50.0, 40.0), (50.0, 80.0), (0.0, 80.0)];
    let b = Body::new(prism(&step.to_vec(), &[], 0.0, 30.0)).unwrap();
    let inner = at(&b, |p| p.x == 50.0 && p.y == 40.0);
    let made = b.with_edges_eased(&inner, Ease::Round(10.0)).unwrap();
    near("filled", made.body.measures().volume, b.measures().volume + (1.0 - PI / 4.0) * 100.0 * 30.0);
    // The rim of its top turns the inner corner and the outer ones as a slope.
    let made = b.with_edges_eased(&at(&b, |p| p.z == 30.0), Ease::Cut(6.0)).unwrap();
    let way = 2.0 * (90.0 + 80.0);
    // Five corners out and one in: each takes s² off what the way round would lose.
    near("mitred", made.body.measures().volume, b.measures().volume - way * 18.0 + 4.0 * 72.0);
}

#[test]
fn what_it_does_not_take_is_named() {
    let b = block(100.0, 60.0, 40.0);
    let top = at(&b, |p| p.z == 40.0);
    // Two rounds would meet in part of an ellipse at each corner.
    assert!(matches!(b.with_edges_eased(&top, Ease::Round(5.0)), Err(Uneased::Corner { .. })));
    assert!(b.with_edges_eased(&top, Ease::Cut(5.0)).is_ok());
    assert!(matches!(b.with_edges_eased(&all(&b), Ease::Round(20.0)), Err(Uneased::Gone(_))));
    assert!(b.with_edges_eased(&top, Ease::Cut(41.0)).is_err());
    assert_eq!(b.with_edges_eased(&[99], Ease::Cut(5.0)), Err(Uneased::Edge(99)));
    assert_eq!(b.with_edges_eased(&top, Ease::Cut(-1.0)), Err(Uneased::Size));
    let column = Body::new(round_prism(&circle(0.0, 0.0, 50.0), &[], 0.0, 90.0)).unwrap();
    let seam = column.joints().position(|j| j.arc.is_none()).unwrap();
    assert!(matches!(column.with_edges_eased(&[seam], Ease::Round(5.0)), Err(Uneased::Smooth { .. })));
    // A ball bends across its edge with the flat side.
    let bowl = about_y(&[half(30.0, 0.0)], Some(PI)).unwrap().body;
    assert!(matches!(bowl.with_edges_eased(&[0], Ease::Round(5.0)), Err(Uneased::Bent { .. })));
    // A hole that the round would run into.
    let holed = Body::new(prism(&rect(0.0, 0.0, 100.0, 60.0), &[rect(4.0, 20.0, 40.0, 40.0)], 0.0, 40.0)).unwrap();
    let left = at(&holed, |p| p.x == 0.0 && p.z == 40.0);
    assert!(matches!(holed.with_edges_eased(&left, Ease::Round(5.0)), Err(Uneased::Unsound(_))));
    assert!(holed.with_edges_eased(&left, Ease::Round(3.0)).is_ok());
}

proptest! {
    #[test]
    fn rounded_boxes_anywhere(size in prop::array::uniform3(20.0..400.0f64), r in 0.01..0.48f64, place in place()) {
        let r = r * size.iter().copied().fold(f64::MAX, f64::min);
        let b = block(size[0], size[1], size[2]).placed(&place).unwrap();
        let made = b.with_edges_eased(&all(&b), Ease::Round(r)).unwrap();
        let (volume, area) = rounded(size, r);
        let m = made.body.measures();
        prop_assert!((m.volume - volume).abs() <= 1e-7 * volume, "{} for {volume}", m.volume);
        prop_assert!((m.area - area).abs() <= 1e-7 * area, "{} for {area}", m.area);
    }

    /// Cut off by the edge's own wedge, taken out of the body by the other way there is.
    #[test]
    fn slopes_are_what_a_cut_leaves(size in prop::array::uniform3(20.0..400.0f64), d in 0.05..0.9f64) {
        let b = block(size[0], size[1], size[2]);
        let d = d * size[0].min(size[1]);
        let edge = at(&b, |p| p.x == 0.0 && p.y == 0.0);
        let made = b.with_edges_eased(&edge, Ease::Cut(d)).unwrap();
        let corner = [(-d, -d), (2.0 * d, -d), (-d, 2.0 * d)];
        let wedge = Body::new(prism(&corner.to_vec(), &[], -5.0, size[2] + 10.0)).unwrap();
        let cut = join(&b, &wedge, Join::Cut).unwrap().body.measures();
        let m = made.body.measures();
        prop_assert!((m.volume - cut.volume).abs() <= 1e-9 * cut.volume && (m.area - cut.area).abs() <= 1e-9 * cut.area);
    }

    /// Plates of three to seven corners at any angle, first those rounded, then both rims: the outline goes in by s where the
    /// round has come up so far.
    #[test]
    fn plates_of_any_angle_are_rounded_along_both_rims(
        turns in prop::collection::vec(0.3..1.0f64, 3..8), tight in 0.05..0.9f64, e in 0.05..0.95f64, place in place(),
    ) {
        let whole: f64 = turns.iter().sum();
        let mut angle = 0.0;
        let corners: Vec<(f64, f64)> = turns.iter().map(|t| {
            angle += t / whole * 2.0 * PI;
            (200.0 * angle.cos(), 200.0 * angle.sin())
        }).collect();
        let n = corners.len();
        // The largest radius that leaves something of every side.
        let side = |i: usize| {
            let (p, q) = (corners[i % n], corners[(i + 1) % n]);
            (q.0 - p.0, q.1 - p.1)
        };
        let turn = |i: usize| {
            let (a, b) = (side(i + n - 1), side(i));
            (a.0 * b.1 - a.1 * b.0).atan2(a.0 * b.0 + a.1 * b.1)
        };
        let room = (0..n).map(|i| side(i).0.hypot(side(i).1) / ((turn(i) / 2.0).tan() + (turn(i + 1) / 2.0).tan()));
        let r = tight * room.fold(f64::MAX, f64::min);
        let e = e * r.min(60.0);
        let plate = Body::new(prism(&corners, &[], 0.0, 130.0)).unwrap();
        let uprights = plate.joints().map(|j| j.ends.map(|v| plate.vertex(v).unwrap().at));
        let uprights: Vec<usize> = uprights.enumerate().filter(|(_, [p, q])| p.z != q.z).map(|(i, _)| i).collect();
        let round = plate.with_edges_eased(&uprights, Ease::Round(r)).unwrap().body;
        let rims = [at(&round, |p| p.z == 0.0), at(&round, |p| p.z == 130.0)].concat();
        prop_assert_eq!(rims.len(), 4 * n);
        let way = (0..n).map(|i| side(i).0.hypot(side(i).1) - 2.0 * r * (turn(i) / 2.0).tan()).sum::<f64>() + 2.0 * PI * r;
        let before = round.measures().volume;
        let round = round.placed(&place).unwrap();
        for (ease, lost) in [
            (Ease::Round(e), way * e * e * (1.0 - PI / 4.0) - PI * e.powi(3) * (5.0 / 3.0 - PI / 2.0)),
            (Ease::Cut(e), way * e * e / 2.0 - PI * e.powi(3) / 3.0),
        ] {
            let made = round.with_edges_eased(&rims, ease);
            let Ok(made) = made else { return Err(TestCaseError::fail(format!("{ease:?}: {}", made.unwrap_err()))) };
            let (got, want) = (made.body.measures().volume, before - 2.0 * lost);
            prop_assert!((got - want).abs() <= 1e-7 * want, "{ease:?}: {got} for {want}");
        }
    }
}
