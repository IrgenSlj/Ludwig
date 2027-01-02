//! Ground between heights (4.16): plots whose volume a formula says, and many others by what all ground must be.

use ludwig_math::area::polygon_area;
use ludwig_math::sorted::sort_by;
use ludwig_math::vec::Point2;
use ludwig_plane::terrain::{MOST_HEIGHTS, Terrain, Ungrounded, terrain};
use proptest::prelude::*;
use std::collections::BTreeMap;

fn ring(points: &[(f64, f64)]) -> Vec<Point2> {
    points.iter().map(|(x, y)| Point2::new(*x, *y)).collect()
}

fn heights(all: &[(f64, f64, f64)]) -> Vec<(Point2, f64)> {
    all.iter().map(|(x, y, z)| (Point2::new(*x, *y), *z)).collect()
}

const PLOT: [(f64, f64); 4] = [(0., 0.), (40000., 0.), (40000., 30000.), (0., 30000.)];
const L: [(f64, f64); 6] = [(0., 0.), (12000., 0.), (12000., 5000.), (5000., 5000.), (5000., 12000.), (0., 12000.)];

/// The room between it and the plane of its outline, by triangles.
fn volume(t: &Terrain) -> f64 {
    let prism = |f: &Vec<usize>, k: usize| {
        let [a, b, c] = [f[0], f[k], f[k + 1]].map(|k| t.corners[k]);
        polygon_area(&[a.0, b.0, c.0]) * (a.1 + b.1 + c.1) / 3.0
    };
    t.faces.iter().flat_map(|f| (1..f.len() - 1).map(move |k| prism(f, k))).sum()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

/// What is wrong with it, if anything: each edge is one of two faces or of the outline, each face is flat, and together they cover
/// the plot once.
fn fault(outline: &[Point2], t: &Terrain) -> Option<String> {
    let mut edges: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for f in &t.faces {
        for (a, b) in f.iter().zip(f.iter().cycle().skip(1)) {
            *edges.entry((*a, *b)).or_default() += 1;
        }
        let at: Vec<Point2> = f.iter().map(|k| t.corners[*k].0).collect();
        if polygon_area(&at) <= 0.0 {
            return Some(format!("face {f:?} is turned over"));
        }
    }
    if edges.values().any(|n| *n > 1) {
        return Some("an edge is used twice the same way".into());
    }
    let rim: Vec<usize> = t.sides.concat();
    let forward = polygon_area(outline) > 0.0;
    let mut round: Vec<(usize, usize)> = rim.iter().copied().zip(rim.iter().copied().cycle().skip(1)).collect();
    round.iter_mut().for_each(|e| {
        if !forward {
            *e = (e.1, e.0)
        }
    });
    let mut open: Vec<(usize, usize)> = edges.keys().copied().filter(|(a, b)| !edges.contains_key(&(*b, *a))).collect();
    sort_by(&mut round, Ord::cmp);
    sort_by(&mut open, Ord::cmp);
    if round != open {
        return Some(format!("its edge is {open:?}, its sides say {round:?}"));
    }
    let plan: f64 = t.faces.iter().map(|f| polygon_area(&f.iter().map(|k| t.corners[*k].0).collect::<Vec<_>>())).sum();
    (!close(plan, polygon_area(outline).abs())).then(|| format!("it covers {plan}"))
}

fn sound(outline: &[(f64, f64)], all: &[(f64, f64, f64)]) -> Terrain {
    let outline = ring(outline);
    let t = terrain(&outline, &heights(all)).unwrap();
    assert_eq!(fault(&outline, &t), None, "{t:?}");
    t
}

#[test]
fn one_height_is_level_ground() {
    let t = sound(&PLOT, &[(7000., 9000., 250.)]);
    assert_eq!(t.faces.len(), 1);
    assert_eq!(t.corners.len(), 4, "a height inside a flat face is no corner");
    assert!(close(volume(&t), 40000. * 30000. * 250.));
}

#[test]
fn between_two_heights_it_slopes_and_beyond_them_it_is_level() {
    // At the two ends it is one plane.
    let t = sound(&PLOT, &[(0., 0., 0.), (40000., 0., 2000.)]);
    assert_eq!(t.faces.len(), 1);
    assert!(close(volume(&t), 40000. * 30000. * 1000.));
    // Short of them the corners keep the nearest height.
    let t = sound(&PLOT, &[(10000., 15000., 100.), (30000., 15000., 2100.)]);
    let corner = |k: usize| t.corners[k].1;
    assert_eq!([0, 1, 2, 3].map(corner), [100., 2100., 2100., 100.]);
}

#[test]
fn heights_in_one_plane_make_one_face() {
    let tilt = |x: f64, y: f64| (x, y, -1138.6 + 0.018969 * (x + y));
    let all = [
        tilt(0., 0.),
        tilt(40000., 0.),
        tilt(40000., 30000.),
        tilt(0., 30000.),
        tilt(13000., 21000.),
        tilt(20000., 0.),
    ];
    let t = sound(&PLOT, &all);
    assert_eq!(t.faces.len(), 1, "{t:?}");
    // The height on the side stays a corner of it, the one inside goes.
    assert_eq!(t.corners.len(), 5);
    assert_eq!(t.sides, [vec![0, 4], vec![1], vec![2], vec![3]]);
    let mean = -1138.6 + 0.018969 * (20000. + 15000.);
    assert!(close(volume(&t), 40000. * 30000. * mean), "{}", volume(&t));
}

#[test]
fn a_hill_has_the_volume_of_a_pyramid() {
    let t = sound(
        &PLOT,
        &[(0., 0., 0.), (40000., 0., 0.), (40000., 30000., 0.), (0., 30000., 0.), (20000., 15000., 3000.)],
    );
    assert_eq!(t.faces.len(), 4);
    assert!(close(volume(&t), 40000. * 30000. * 3000. / 3.));
}

#[test]
fn a_height_beyond_the_plot_counts_and_one_by_its_side_lies_on_it() {
    let t = sound(&PLOT, &[(0., 0., 0.), (80000., 0., 4000.)]);
    assert_eq!(t.corners[1].1, 2000.);
    let t = sound(&PLOT, &[(0., 0., 0.), (20000., 0.4, 900.), (40000., 0., 0.)]);
    assert_eq!(t.sides[0], [0, 4]);
    assert_eq!(t.corners[4], (Point2::new(20000., 0.), 900.));
}

#[test]
fn an_outline_may_run_either_way_turn_inward_and_go_straight_on() {
    let all = [(0., 0., 0.), (12000., 0., 600.), (0., 12000., 1200.), (3000., 3000., 2500.)];
    let t = sound(&L, &all);
    let back: Vec<(f64, f64)> = L.iter().rev().copied().collect();
    assert!(close(volume(&sound(&back, &all)), volume(&t)));
    let straight = [(0., 0.), (15000., 0.), (25000., 0.), (40000., 0.), (40000., 30000.), (0., 30000.)];
    let t = sound(&straight, &[(0., 0., 0.), (40000., 0., 800.)]);
    assert_eq!(t.corners[1].1, 300.);
    assert_eq!(t.sides.len(), 6);
}

#[test]
fn what_makes_no_ground_says_why() {
    let plot = ring(&PLOT);
    let why = |outline: &[Point2], all: &[(f64, f64, f64)]| terrain(outline, &heights(all)).unwrap_err();
    assert_eq!(why(&plot, &[]), Ungrounded::Bare);
    assert_eq!(why(&plot, &[(0., 0., 0.), (5., 5., 1.), (5.5, 5., 2.)]), Ungrounded::Twice(1, 2));
    assert_eq!(why(&plot, &vec![(0., 0., 0.); MOST_HEIGHTS + 1]), Ungrounded::Many);
    let line = ring(&[(0., 0.), (10., 0.), (20., 0.)]);
    assert_eq!(why(&line, &[(0., 0., 0.)]), Ungrounded::Unclear);
    // The same height said again is no fault.
    assert!(terrain(&plot, &heights(&[(5., 5., 2.), (5., 5., 2.)])).is_ok());
}

proptest! {
    #[test]
    fn any_heights_cover_the_plot_once(all in prop::collection::vec((-5i32..45, -5i32..35, -20i32..20), 1..60), inward in any::<bool>()) {
        // On a coarse lattice, so that many lie in line, on a side, on one circle or in one place.
        let mut seen = BTreeMap::new();
        for (x, y, z) in all {
            seen.entry((x, y)).or_insert(z);
        }
        let all: Vec<_> = seen.iter().map(|((x, y), z)| (f64::from(*x) * 1000., f64::from(*y) * 1000., f64::from(*z) * 100.)).collect();
        let outline = if inward {
            ring(&[(0., 0.), (40000., 0.), (40000., 30000.), (22000., 30000.), (22000., 11000.), (18000., 11000.), (18000., 30000.), (0., 30000.)])
        } else {
            ring(&PLOT)
        };
        let t = terrain(&outline, &heights(&all)).unwrap();
        prop_assert_eq!(fault(&outline, &t), None);
        let [low, most] = all.iter().fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], h| [a.min(h.2), b.max(h.2)]);
        prop_assert!(t.corners.iter().all(|c| (low - 1e-6..=most + 1e-6).contains(&c.1)));
        // Every height on the plot is a corner, or lies in a flat face.
        for (x, y, z) in &all {
            if let Some(c) = t.corners.iter().find(|c| c.0.distance(Point2::new(*x, *y)) < 1e-6) {
                prop_assert_eq!(c.1, *z);
            }
        }
    }
}
