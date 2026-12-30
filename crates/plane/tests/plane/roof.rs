//! A roof over an outline (6.2): usual plans with their ridges known, and many others by what every roof must be.

use ludwig_math::area::polygon_area;
use ludwig_math::num;
use ludwig_math::sorted::sort_by;
use ludwig_math::vec::{Dir2, Point2};
use ludwig_plane::roof::{Roof, Unroofed, roof};
use proptest::prelude::*;
use std::collections::BTreeMap;

fn ring(points: &[(f64, f64)]) -> Vec<Point2> {
    points.iter().map(|(x, y)| Point2::new(*x, *y)).collect()
}

const BOX: [(f64, f64); 4] = [(0., 0.), (10000., 0.), (10000., 6000.), (0., 6000.)];
const L: [(f64, f64); 6] = [(0., 0.), (12000., 0.), (12000., 5000.), (5000., 5000.), (5000., 12000.), (0., 12000.)];
const T: [(f64, f64); 8] = [
    (0., 0.),
    (12000., 0.),
    (12000., 4000.),
    (8000., 4000.),
    (8000., 9000.),
    (4000., 9000.),
    (4000., 4000.),
    (0., 4000.),
];

fn top(r: &Roof) -> f64 {
    r.corners.iter().map(|c| c.1).fold(0.0, f64::max)
}

/// The volume under it: what is under each corner of each face, by triangles.
fn volume(r: &Roof) -> f64 {
    let prism = |a: usize, b: usize, c: usize| {
        let [a, b, c] = [a, b, c].map(|k| r.corners[k]);
        polygon_area(&[a.0, b.0, c.0]) * (a.1 + b.1 + c.1) / 3.0
    };
    let loops = r.faces.iter().flat_map(|f| &f.loops);
    loops.map(|l| (1..l.len() - 1).map(|k| prism(l[0], l[k], l[k + 1])).sum::<f64>()).sum()
}

/// What is wrong with a roof, if anything: each face lies in the plane of its side, each edge is one of two faces or of the outline, and
/// seen from above the faces cover the plan once.
fn fault(rings: &[Vec<Point2>], runs: &[Vec<f64>], r: &Roof) -> Option<String> {
    let mut edges: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    let mut plan = 0.0;
    for f in &r.faces {
        let (i, k) = f.side;
        let ring = &rings[i];
        let inside = if (polygon_area(ring) > 0.0) == (i == 0) { 1.0 } else { -1.0 };
        let n = Dir2::new(ring[(k + 1) % ring.len()] - ring[k]).unwrap().perp().vec() * inside;
        for at in f.loops.iter().flatten() {
            let (p, h) = r.corners[*at];
            let off = (p - ring[k]).dot(n) - h * runs[i][k];
            if off.abs() > 1e-3 {
                return Some(format!("corner {p:?} at {h} lies {off} off side {k} of ring {i}"));
            }
        }
        for l in &f.loops {
            plan += polygon_area(&l.iter().map(|k| r.corners[*k].0).collect::<Vec<_>>());
            for (a, b) in l.iter().zip(l.iter().cycle().skip(1)) {
                *edges.entry((*a, *b)).or_default() += 1;
            }
        }
    }
    for ((a, b), times) in &edges {
        let level = r.corners[*a].1 == 0.0 && r.corners[*b].1 == 0.0;
        if *times != 1 || !(level || edges.contains_key(&(*b, *a))) {
            return Some(format!("the edge from {:?} to {:?} is of one face alone", r.corners[*a], r.corners[*b]));
        }
    }
    let want = polygon_area(&rings[0]).abs() - rings[1..].iter().map(|r| polygon_area(r).abs()).sum::<f64>();
    ((plan - want).abs() > 1e-6 * want).then(|| format!("the faces cover {plan} of {want}"))
}

fn made(rings: &[Vec<Point2>], runs: &[Vec<f64>]) -> Roof {
    let r = roof(rings, runs).unwrap();
    assert_eq!(fault(rings, runs, &r), None);
    r
}

#[test]
fn a_box_has_hips_or_gables_and_the_volume_of_the_formula() {
    let hipped = made(&[ring(&BOX)], &[vec![1.0; 4]]);
    assert_eq!((hipped.faces.len(), hipped.corners.len(), top(&hipped)), (4, 6, 3000.0));
    // A ridge as long as the box is longer than wide: h b (3 a - b) / 6.
    let v = 3000.0 * 6000.0 * (3.0 * 10000.0 - 6000.0) / 6.0;
    assert!((volume(&hipped) - v).abs() < 1e-3 * v.sqrt());
    let gabled = made(&[ring(&BOX)], &[vec![1.0, 0.0, 1.0, 0.0]]);
    assert_eq!((gabled.faces.len(), gabled.corners.len(), top(&gabled)), (4, 6, 3000.0));
    assert!((volume(&gabled) - 10000.0 * 6000.0 * 3000.0 / 2.0).abs() < 1.0);
    // A shed: one side leans, and the three others stand.
    assert_eq!(roof(&[ring(&BOX)], &[vec![1.0, 0.0, 0.0, 0.0]]).map(|r| r.faces.len()), Ok(4));
    // A square ends in one point, where four events are one.
    let square = [(0., 0.), (6000., 0.), (6000., 6000.), (0., 6000.)];
    let peak = made(&[ring(&square)], &[vec![1.0; 4]]);
    assert_eq!((peak.corners.len(), top(&peak)), (5, 3000.0));
}

#[test]
fn wings_a_court_and_gables_have_one_face_a_side() {
    let both = made(&[ring(&L)], &[vec![1.0; 6]]);
    assert_eq!((both.faces.len(), top(&both)), (6, 2500.0), "both wings are as wide");
    made(&[ring(&L)], &[vec![1.0, 0.0, 1.0, 1.0, 0.0, 1.0]]);
    made(&[ring(&L)], &[vec![1.1, 0.7, 1.4, 0.9, 1.7, 1.2]]);
    assert_eq!(made(&[ring(&T)], &[vec![1.0; 8]]).faces.len(), 8);
    made(&[ring(&T)], &[vec![1.0, 0.0, 1.0, 1.0, 0.0, 1.0, 1.0, 0.0]]);
    let court = [
        ring(&[(0., 0.), (20000., 0.), (20000., 16000.), (0., 16000.)]),
        ring(&[(6000., 5000.), (6000., 11000.), (14000., 11000.), (14000., 5000.)]),
    ];
    let round = made(&court, &[vec![1.0; 4], vec![1.0; 4]]);
    assert_eq!((round.faces.len(), top(&round)), (8, 3000.0));
    made(&court, &[vec![1.0, 1.3, 0.8, 1.1], vec![0.9, 1.2, 1.0, 0.7]]);
    // A side faster than its court goes round it: its face has a hole.
    let past = made(&court, &[vec![3.0, 1.0, 1.0, 1.0], vec![1.0; 4]]);
    assert_eq!(past.faces.len(), 8);
}

#[test]
fn where_an_outline_starts_and_which_way_it_runs_changes_no_bit() {
    let runs = vec![1.1, 0.7, 1.4, 0.9, 1.7, 1.2];
    let of = |r: &Roof| {
        let mut all: Vec<_> = r.corners.iter().map(|(p, h)| [p.x, p.y, *h].map(f64::to_bits)).collect();
        sort_by(&mut all, |a, b| a.cmp(b));
        all
    };
    let first = of(&made(&[ring(&L)], std::slice::from_ref(&runs)));
    for k in 0..6 {
        let (mut points, mut w) = (ring(&L), runs.clone());
        points.rotate_left(k);
        w.rotate_left(k);
        assert_eq!(of(&made(&[points.clone()], &[w.clone()])), first);
        // Backwards the side between two corners is named by the other one.
        points.reverse();
        w.reverse();
        w.rotate_left(1);
        assert_eq!(of(&made(&[points], &[w])), first);
    }
}

/// A side that is split in two at one point leaves two rings that share it, and they part from there.
#[test]
fn two_wings_that_part_at_a_point_each_close() {
    let waist = [(0., 0.), (9000., 0.), (15000., 2500.), (21000., 0.), (30000., 0.), (30000., 8000.), (0., 8000.)];
    let r = made(&[ring(&waist)], &[vec![1.0, 1.3, 0.7, 1.0, 1.2, 0.9, 1.1]]);
    assert_eq!(r.faces.len(), 7);
}

#[test]
fn what_has_no_roof_is_refused_by_reason() {
    let r = |points: &[(f64, f64)], runs: &[f64]| roof(&[ring(points)], &[runs.to_vec()]).unwrap_err();
    assert_eq!(r(&BOX, &[0.0; 4]), Unroofed::Open);
    assert_eq!(r(&BOX, &[1.0; 3]), Unroofed::Runs);
    assert_eq!(r(&BOX, &[1.0, -1.0, 1.0, 1.0]), Unroofed::Runs);
    let five = [(0., 0.), (5000., 0.), (10000., 0.), (10000., 6000.), (0., 6000.)];
    assert_eq!(r(&five, &[1.0, 2.0, 1.0, 1.0, 1.0]), Unroofed::Bent { ring: 0, side: 0 });
    made(&[ring(&five)], &[vec![1.0; 5]]);
    let short = [(0., 0.), (10000., 0.), (10000., 0.), (0., 6000.)];
    assert_eq!(r(&short, &[1.0; 4]), Unroofed::Short { ring: 0, side: 1 });
    let many: Vec<(f64, f64)> = (0..300).map(|i| (f64::from(i), f64::from(i % 2))).collect();
    assert_eq!(r(&many, &[1.0; 300]), Unroofed::Many);
}

/// Wings beside each other on one line, each as deep as it likes: many corners of 90 degrees, and many events at one height.
fn steps() -> impl Strategy<Value = Vec<Point2>> {
    prop::collection::vec((1u8..9, 3u8..14), 2..6).prop_map(|wings| {
        let (mut x, mut far) = (0.0, vec![]);
        for (wide, deep) in wings {
            let next = x + f64::from(wide) * 1000.0;
            far.extend([Point2::new(x, f64::from(deep) * 1000.0), Point2::new(next, f64::from(deep) * 1000.0)]);
            x = next;
        }
        let mut all = vec![Point2::new(0.0, 0.0), Point2::new(x, 0.0)];
        all.extend(far.into_iter().rev());
        let mut i = 0;
        while i < all.len() {
            let (a, b, c) = (all[(i + all.len() - 1) % all.len()], all[i], all[(i + 1) % all.len()]);
            if (b - a).cross(c - b).abs() < 1.0 {
                all.remove(i);
            } else {
                i += 1
            }
        }
        all
    })
}

/// Any outline that one sees whole from its middle.
fn star() -> impl Strategy<Value = Vec<Point2>> {
    prop::collection::vec((0.5f64..1.0, 2000.0f64..9000.0), 4..14).prop_map(|all| {
        let whole: f64 = all.iter().map(|a| a.0).sum();
        let mut turn = 0.0;
        let corner = |(share, far): &(f64, f64)| {
            turn += share / whole * std::f64::consts::TAU;
            let (s, c) = (num::sin(turn), num::cos(turn));
            Point2::new(c * far, s * far)
        };
        all.iter().map(corner).collect()
    })
}

fn turned(points: Vec<Point2>, by: f64) -> Vec<Point2> {
    let (s, c) = (num::sin(by), num::cos(by));
    points.into_iter().map(|p| Point2::new(p.x * c - p.y * s + 123456.7, p.x * s + p.y * c - 7654.3)).collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(600))]

    #[test]
    fn any_plan_with_slopes_has_a_roof(points in prop_oneof![steps(), star()], by in 0.0..6.0, w in prop::collection::vec(0.4f64..2.5, 24), one: bool) {
        let points = turned(points, by);
        let runs = vec![if one { vec![1.0; points.len()] } else { w[..points.len().min(24)].to_vec() }];
        prop_assume!(runs[0].len() == points.len());
        let got = roof(std::slice::from_ref(&points), &runs);
        prop_assert!(got.is_ok(), "{got:?}");
        prop_assert_eq!(fault(&[points], &runs, &got.unwrap()), None);
    }

    /// Upright ends may never let it close, which is refused by name; what is made is a roof.
    #[test]
    fn a_plan_with_gables_has_a_roof_or_says_why(points in steps(), by in 0.0..6.0, w in prop::collection::vec(prop_oneof![Just(0.0), Just(1.0), Just(1.0), Just(1.5)], 24)) {
        let points = turned(points, by);
        let runs = vec![w[..points.len()].to_vec()];
        match roof(std::slice::from_ref(&points), &runs) {
            Ok(r) => prop_assert_eq!(fault(&[points], &runs, &r), None),
            Err(e) => prop_assert_eq!(e, Unroofed::Open),
        }
    }
}
