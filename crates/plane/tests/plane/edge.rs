//! Moving edges: closed-form corners, the same bits whichever way the path runs, and each refusal by the span's name.

use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Vec2};
use ludwig_plane::curve::{Circle, Curve, Refusal};
use ludwig_plane::edge::{Fault, moved, opposite, outside, stretched};
use ludwig_plane::path::{Path, Refused, Span};

const TOL: Tol = Tol::RESOLUTION;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn lines(points: &[(f64, f64)]) -> Path {
    let spans: Vec<Span> = points[1..].iter().map(|&(x, y)| Span::Line { to: p(x, y) }).collect();
    Path::new(p(points[0].0, points[0].1), &spans, TOL).unwrap()
}

fn points(path: &Path) -> Vec<(f64, f64)> {
    let ends = path.spans().map(|s| (s.to().x, s.to().y));
    std::iter::once((path.start().x, path.start().y)).chain(ends).collect()
}

fn reversed(path: &Path) -> Path {
    let mut ends = points(path);
    ends.reverse();
    lines(&ends)
}

/// The flat frame's opening, 980 × 1,180 mm, counter-clockwise from its lower left: the inside lies to the left, so a
/// distance below zero widens it.
const OPENING: [(f64, f64); 5] = [(110.0, 200.0), (1090.0, 200.0), (1090.0, 1380.0), (110.0, 1380.0), (110.0, 200.0)];

#[test]
fn an_opening_widens_about_its_centre_exactly() {
    let wide = moved(&lines(&OPENING), &[0.0, -10.0, 0.0, -10.0], TOL).unwrap();
    assert_eq!(points(&wide), [(100.0, 200.0), (1100.0, 200.0), (1100.0, 1380.0), (100.0, 1380.0), (100.0, 200.0)]);
    let back = moved(&wide, &[0.0, 10.0, 0.0, 10.0], TOL).unwrap();
    assert_eq!(back, lines(&OPENING));
    assert_eq!(moved(&back, &[0.0; 4], TOL), Ok(back));
}

#[test]
fn the_edges_beside_it_slide_on_their_own_lines() {
    // A trapezoid whose legs rise 4 for 3: the top, moved up by 4, loses 3 at each end.
    let shape = lines(&[(0.0, 0.0), (20.0, 0.0), (14.0, 8.0), (6.0, 8.0), (0.0, 0.0)]);
    let up = moved(&shape, &[0.0, 0.0, -4.0, 0.0], TOL).unwrap();
    for (got, want) in points(&up).iter().zip([(0.0, 0.0), (20.0, 0.0), (11.0, 12.0), (9.0, 12.0), (0.0, 0.0)]) {
        assert!(p(got.0, got.1).distance(p(want.0, want.1)) < 1e-12, "{got:?} for {want:?}");
    }
    assert_eq!((up.start(), up.spans().next().unwrap().to()), (p(0.0, 0.0), p(20.0, 0.0)), "the base is not touched");
    // The free ends of an open path go straight out with their edge.
    let hook = lines(&[(0.0, 0.0), (10.0, 0.0), (10.0, 5.0)]);
    assert_eq!(points(&moved(&hook, &[2.0, 0.0], TOL).unwrap()), [(0.0, 2.0), (10.0, 2.0), (10.0, 5.0)]);
    assert_eq!(points(&moved(&hook, &[2.0, 3.0], TOL).unwrap()), [(0.0, 2.0), (7.0, 2.0), (7.0, 5.0)]);
}

#[test]
fn a_shape_that_would_fold_or_run_into_itself_is_refused_by_the_edge() {
    let opening = lines(&OPENING);
    // Past the other jamb, and just onto it: the sill turns over, or is gone.
    for d in [981.0, 980.0] {
        assert_eq!(moved(&opening, &[0.0, d, 0.0, 0.0], TOL), Err(Fault::Folds { span: 0 }), "{d}");
    }
    assert!(moved(&opening, &[0.0, 979.0, 0.0, 0.0], TOL).is_ok());
    // A slot 10 deep in a plate 30 high: its floor may go down 19, not through the plate's lower edge.
    let plate = lines(&[
        (0.0, 0.0),
        (90.0, 0.0),
        (90.0, 30.0),
        (60.0, 30.0),
        (60.0, 20.0),
        (30.0, 20.0),
        (30.0, 30.0),
        (0.0, 30.0),
        (0.0, 0.0),
    ]);
    let floor = |d: f64| moved(&plate, &[0.0, 0.0, 0.0, 0.0, d, 0.0, 0.0, 0.0], TOL);
    assert!(floor(19.0).is_ok());
    for d in [20.0, 25.0] {
        assert!(matches!(floor(d), Err(Fault::Meets { other: 0, .. })), "{d}: {:?}", floor(d));
    }
}

#[test]
fn an_edge_in_line_with_the_next_or_smooth_with_an_arc_says_which() {
    let wall = lines(&[(0.0, 0.0), (10.0, 0.0), (30.0, 0.0), (30.0, 20.0), (0.0, 20.0), (0.0, 0.0)]);
    assert_eq!(moved(&wall, &[1.0, 0.0, 0.0, 0.0, 0.0], TOL), Err(Fault::InLine { span: 1 }));
    assert_eq!(moved(&wall, &[0.0, 1.0, 0.0, 0.0, 0.0], TOL), Err(Fault::InLine { span: 0 }));
    let both = moved(&wall, &[1.0, 1.0, 0.0, 0.0, 0.0], TOL).unwrap();
    assert_eq!(points(&both)[..3], [(0.0, 1.0), (10.0, 1.0), (30.0, 1.0)]);
    let turn = Span::Arc { center: p(10.0, 5.0), to: p(15.0, 5.0), ccw: true };
    let hook = Path::new(p(0.0, 0.0), &[Span::Line { to: p(10.0, 0.0) }, turn, Span::Line { to: p(15.0, 30.0) }], TOL);
    let hook = hook.unwrap();
    for (by, span) in [([1.0, 0.0, 0.0], 1), ([0.0, 1.0, 0.0], 0), ([0.0, 0.0, 1.0], 1), ([1.0, 1.0, 0.0], 2)] {
        assert_eq!(moved(&hook, &by, TOL), Err(Fault::InLine { span }));
    }
    let round = moved(&hook, &[1.0, 1.0, 1.0], TOL).unwrap();
    assert_eq!(
        points(&round),
        [(0.0, 1.0), (10.0, 1.0), (14.0, 5.0), (14.0, 30.0)],
        "all three, about the same centre"
    );
    let refused = Err(Fault::Refused(Refused { span: 0, why: Refusal::OutOfSpace }));
    assert_eq!(moved(&wall, &[1.0, 0.0], TOL), refused, "a distance is missing");
    assert_eq!(moved(&wall, &[f64::NAN, 0.0, 0.0, 0.0, 0.0], TOL), refused);
}

#[test]
fn arcs_go_about_their_centres_and_what_is_beside_them_slides() {
    // A door's swing, 900 to 1,000: its free ends go straight out.
    let swing = |r: f64, ccw: bool| {
        let (a, b) = if ccw { (p(r, 0.0), p(0.0, r)) } else { (p(0.0, r), p(r, 0.0)) };
        Path::new(a, &[Span::Arc { center: p(0.0, 0.0), to: b, ccw }], TOL).unwrap()
    };
    for (ccw, left) in [(true, -100.0), (false, 100.0)] {
        assert_eq!(moved(&swing(900.0, ccw), &[left], TOL).unwrap(), swing(1000.0, ccw));
        assert_eq!(moved(&swing(900.0, ccw), &[-left * 9.0], TOL), Err(Fault::Folds { span: 0 }), "to its centre");
    }
    // A window with a round top, counter-clockwise: both sides and the top go out by 100, and the top stays round.
    let window = |half: f64| {
        let top = Span::Arc { center: p(0.0, 1000.0), to: p(-half, 1000.0), ccw: true };
        let down = Span::Line { to: p(-half, 0.0) };
        let spans = [Span::Line { to: p(half, 0.0) }, Span::Line { to: p(half, 1000.0) }, top, down];
        Path::new(p(-half, 0.0), &spans, TOL).unwrap()
    };
    assert_eq!(moved(&window(500.0), &[0.0, -100.0, -100.0, -100.0], TOL).unwrap(), window(600.0));
    assert_eq!(moved(&window(500.0), &[0.0, -100.0, 0.0, -100.0], TOL), Err(Fault::InLine { span: 2 }));

    // A flat top of radius 1,300 over sides 1,000 apart: a side moved slides along the arc, and the arc on the sides.
    let flat = |half: f64, r: f64| {
        let high = (r * r - half * half).sqrt();
        let top = Span::Arc { center: p(0.0, 0.0), to: p(-half, high), ccw: true };
        let down = Span::Line { to: p(-half, 0.0) };
        let spans = [Span::Line { to: p(half, 0.0) }, Span::Line { to: p(half, high) }, top, down];
        Path::new(p(-half, 0.0), &spans, TOL).unwrap()
    };
    for (by, want) in [([0.0, -20.0, 0.0, -20.0], flat(520.0, 1300.0)), ([0.0, 0.0, -65.0, 0.0], flat(500.0, 1365.0))] {
        let got = moved(&flat(500.0, 1300.0), &by, TOL).unwrap();
        for (got, want) in points(&got).iter().zip(points(&want)) {
            assert!(p(got.0, got.1).distance(p(want.0, want.1)) < 1e-9, "{got:?} for {want:?}");
        }
    }
    // Drawn the other way round, with each distance to the other side, it is the same shape.
    let back = flat(500.0, 1300.0);
    let [Curve::Seg(base), Curve::Seg(up), Curve::Arc(top), Curve::Seg(_)] = back.curves() else { panic!() };
    let top = Span::Arc { center: top.center(), to: up.b(), ccw: false };
    let spans = [Span::Line { to: p(-500.0, up.b().y) }, top, Span::Line { to: base.b() }, Span::Line { to: base.a() }];
    let back = Path::new(base.a(), &spans, TOL).unwrap();
    let got = moved(&back, &[0.0, 65.0, 0.0, 0.0], TOL).unwrap();
    assert!((got.spans().nth(1).unwrap().to().distance(p(0.0, 0.0)) - 1365.0).abs() < 1e-9, "{got:?}");
    // Two legs under an arc, pushed past each other: the arc would come round the other way.
    let legs = [Span::Line { to: p(60.0, 80.0) }, Span::Arc { center: p(0.0, 0.0), to: p(-60.0, 80.0), ccw: true }];
    let legs = Path::new(p(60.0, -90.0), &[legs[0], legs[1], Span::Line { to: p(-60.0, -90.0) }], TOL).unwrap();
    assert!(moved(&legs, &[50.0, 0.0, 50.0], TOL).is_ok());
    assert_eq!(moved(&legs, &[70.0, 0.0, 70.0], TOL), Err(Fault::Folds { span: 1 }));
    // Pulled out of the arc's reach, a side has nothing to meet.
    let far = moved(&flat(500.0, 1300.0), &[0.0, -900.0, 0.0, 0.0], TOL);
    assert_eq!(far, Err(Fault::Parts { span: 1 }));

    // Two arcs that meet in a point, as a pointed arch has: each about its own centre.
    let arch = |r: f64| {
        let high = (r * r - 250_000.0f64).sqrt();
        let left = Span::Arc { center: p(500.0, 0.0), to: p(500.0 - r, 0.0), ccw: true };
        let right = Span::Arc { center: p(-500.0, 0.0), to: p(0.0, high), ccw: true };
        Path::new(p(r - 500.0, 0.0), &[right, left], TOL).unwrap()
    };
    let wide = moved(&arch(1000.0), &[-50.0, -50.0], TOL).unwrap();
    for (got, want) in points(&wide).iter().zip(points(&arch(1050.0))) {
        assert!(p(got.0, got.1).distance(p(want.0, want.1)) < 1e-9, "{got:?} for {want:?}");
    }
    let tip = moved(&arch(1000.0), &[-50.0, -80.0], TOL).unwrap().spans().next().unwrap().to();
    let off = [(p(-500.0, 0.0), 1050.0), (p(500.0, 0.0), 1080.0)].map(|(c, r)| tip.distance(c) - r);
    assert!(off.iter().all(|d| d.abs() < 1e-9) && tip.y > 0.0, "{off:?}");
    // A circle, drawn as its two halves, stays one.
    let round = |r: f64| Path::from_circle(Circle::new(p(3.0, 4.0), r, TOL).unwrap(), TOL).unwrap();
    assert_eq!(moved(&round(10.0), &[-2.0, -2.0], TOL).unwrap(), round(12.0));
    assert_eq!(moved(&round(10.0), &[-2.0, 0.0], TOL), Err(Fault::InLine { span: 1 }));
    assert_eq!(moved(&round(10.0), &[10.0, 10.0], TOL), Err(Fault::Folds { span: 0 }));
    assert_eq!(outside(&round(10.0)), -1.0);
}

#[test]
fn a_free_end_goes_where_it_is_sent_and_its_line_keeps_its_way() {
    let hook = lines(&[(0.0, 0.0), (10.0, 0.0), (10.0, 5.0)]);
    let got = stretched(&hook, Vec2::new(-3.0, 0.0), Vec2::new(0.0, 2.0), TOL).unwrap();
    assert_eq!(points(&got), [(-3.0, 0.0), (10.0, 0.0), (10.0, 7.0)]);
    let one = lines(&[(0.0, 0.0), (10.0, 0.0)]);
    assert_eq!(
        points(&stretched(&one, Vec2::new(2.0, 0.0), Vec2::new(5.0, 0.0), TOL).unwrap()),
        [(2.0, 0.0), (15.0, 0.0)]
    );
    assert_eq!(stretched(&one, Vec2::new(12.0, 0.0), Vec2::ZERO, TOL), Err(Fault::Folds { span: 0 }));
    assert_eq!(stretched(&hook, Vec2::ZERO, Vec2::new(0.0, -5.0), TOL), Err(Fault::Folds { span: 1 }));
    assert_eq!(stretched(&lines(&OPENING), Vec2::new(1.0, 0.0), Vec2::ZERO, TOL), Err(Fault::Folds { span: 0 }));
    let arc = Path::new(p(1.0, 0.0), &[Span::Arc { center: p(0.0, 0.0), to: p(0.0, 1.0), ccw: true }], TOL).unwrap();
    let round = Err(Fault::Refused(Refused { span: 0, why: Refusal::OffCircle }));
    assert_eq!(stretched(&arc, Vec2::ZERO, Vec2::new(1.0, 0.0), TOL), round);
}

/// Shapes with no round number in them: run backwards, with each distance on the other side, the same bits; each
/// moved edge lies at its distance, and a corner between two still edges is not touched.
#[test]
fn the_way_the_path_runs_changes_no_bit() {
    let mut seed = 7_u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1_u64 << 53) as f64
    };
    let mut kept = 0;
    for round in 0..400 {
        let n = 3 + round % 6;
        let mut ends: Vec<(f64, f64)> = (0..n)
            .map(|k| {
                let turn = (k as f64 + 0.6 * next()) / n as f64 * std::f64::consts::TAU;
                let r = 700.0 + 400.0 * next();
                (r * ludwig_math::num::cos(turn) + 3.7, r * ludwig_math::num::sin(turn) - 1.3)
            })
            .collect();
        ends.push(ends[0]);
        let shape = lines(&ends);
        let by: Vec<f64> = (0..n).map(|_| if next() < 0.4 { 60.0 * (next() - 0.5) } else { 0.0 }).collect();
        let back: Vec<f64> = by.iter().rev().map(|d| -d).collect();
        let (one, other) = (moved(&shape, &by, TOL), moved(&reversed(&shape), &back, TOL));
        assert_eq!(one.is_ok(), other.is_ok());
        let (Ok(one), Ok(other)) = (one, other) else { continue };
        kept += 1;
        assert_eq!(points(&one), points(&reversed(&other)));
        for (k, d) in by.iter().enumerate() {
            let (a, b) = shape.curves()[k].ends().unwrap();
            let (c, e) = one.curves()[k].ends().unwrap();
            let normal = (b - a).perp() * (1.0 / a.distance(b));
            assert!(((c - a).dot(normal) - d).abs() < 1e-9 && ((e - a).dot(normal) - d).abs() < 1e-9);
            if *d == 0.0 && by[(k + n - 1) % n] == 0.0 {
                assert_eq!(c, a);
            }
        }
    }
    assert!(kept > 300, "{kept} of 400 shapes could move");
}

#[test]
fn out_of_a_closed_path_and_the_edge_opposite_do_not_depend_on_how_it_was_drawn() {
    let opening = lines(&OPENING);
    assert_eq!((outside(&opening), outside(&reversed(&opening))), (-1.0, 1.0));
    assert_eq!(outside(&lines(&OPENING[..4])), 1.0, "an open path has no inside");
    // A half disc: its area is all in the bow of its arc.
    let bow = |ccw| [Span::Arc { center: p(0.0, 0.0), to: p(-5.0, 0.0), ccw }, Span::Line { to: p(5.0, 0.0) }];
    assert_eq!([true, false].map(|ccw| outside(&Path::new(p(5.0, 0.0), &bow(ccw), TOL).unwrap())), [-1.0, 1.0]);
    assert_eq!([0, 1, 2, 3].map(|k| opposite(&opening, k)), [Some(2), Some(3), Some(0), Some(1)]);
    // Two edges face the long side of an L, and a triangle has none.
    let ell = lines(&[(0.0, 0.0), (9.0, 0.0), (9.0, 4.0), (4.0, 4.0), (4.0, 9.0), (0.0, 9.0), (0.0, 0.0)]);
    assert_eq!((opposite(&ell, 0), opposite(&ell, 2)), (None, Some(0)));
    assert_eq!(opposite(&lines(&[(0.0, 0.0), (9.0, 0.0), (4.0, 7.0), (0.0, 0.0)]), 0), None);
}

#[test]
fn corners_in_a_window_go_and_an_arc_between_keeps_its_angle() {
    use ludwig_plane::edge::pulled;
    let p = Point2::new;
    let half = Span::Arc { center: p(100.0, 10.0), to: p(100.0, 20.0), ccw: true };
    let hook = Path::new(p(0.0, 0.0), &[Span::Line { to: p(100.0, 0.0) }, half], TOL).unwrap();
    let by = Vec2::new(0.0, 10.0);
    let up = pulled(&hook, |q| q.y > 15.0, by, TOL).unwrap().unwrap();
    let Curve::Arc(a) = up.curves()[1] else { panic!("an arc") };
    assert!(a.center().distance(p(100.0, 15.0)) < 1e-9 && (a.radius() - 15.0).abs() < 1e-9, "{a:?}");
    let all = pulled(&hook, |_| true, by, TOL).unwrap().unwrap();
    assert_eq!((all.start(), all.end()), (p(0.0, 10.0), p(100.0, 30.0)));
    assert_eq!(pulled(&hook, |q| q.y > 50.0, by, TOL), Ok(None));
    assert!(pulled(&hook, |q| q.x < 1.0, Vec2::new(100.0, 0.0), TOL).is_err(), "nothing is left of the line");
}
