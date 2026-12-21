//! Where a loop of lines and arcs crosses a line (M11.3): on the circle in closed form, even in count, the same bits
//! either way round, alternating with the winding, and the extent reaching an arc's turn.
#![allow(clippy::disallowed_methods)] // tests never reach the page modules: the standard sorts are fine here

use ludwig_math::area::{Span, loop_crossings, loop_extent, loop_winding};
use ludwig_math::vec::{Dir2, Point2 as P2, Vec2};

fn crossings(v: &[P2], s: &[Span], d: Dir2, c: f64) -> Vec<f64> {
    let mut out = Vec::new();
    loop_crossings(v, s, d, c, &mut out);
    out.sort_by(f64::total_cmp);
    out
}

fn x() -> Dir2 {
    Dir2::new(Vec2::new(1.0, 0.0)).unwrap()
}

/// The fixture's outer profile: 1200 × 1450 with an R1275 arch about (600, 325).
fn arched() -> (Vec<P2>, Vec<Span>) {
    let v = vec![P2::new(0.0, 0.0), P2::new(1200.0, 0.0), P2::new(1200.0, 1450.0), P2::new(0.0, 1450.0)];
    let arch = Span::Arc { center: P2::new(600.0, 325.0), ccw: true };
    (v, vec![Span::Line, Span::Line, arch, Span::Line])
}

/// The same loop the other way round: vertices reversed, each span on the edge it bounded, arcs turning back.
fn reversed(v: &[P2], s: &[Span]) -> (Vec<P2>, Vec<Span>) {
    let n = v.len();
    let rv = (0..n).map(|i| v[(n - i) % n]).collect();
    let rs = (0..n)
        .map(|i| match s[(2 * n - 1 - i) % n] {
            Span::Arc { center, ccw } => Span::Arc { center, ccw: !ccw },
            Span::Line => Span::Line,
        })
        .collect();
    (rv, rs)
}

#[test]
fn a_circle_is_crossed_at_its_closed_form() {
    // A full circle: one vertex, its arc back to itself. r = 5 about (3, 4); the line y = 7 meets it at x = 3 ± 4.
    let v = [P2::new(8.0, 4.0)];
    for ccw in [true, false] {
        let s = [Span::Arc { center: P2::new(3.0, 4.0), ccw }];
        assert_eq!(crossings(&v, &s, x(), 7.0), vec![-1.0, 7.0]);
        assert_eq!(crossings(&v, &s, x(), 1.0), vec![-1.0, 7.0]);
        assert!(crossings(&v, &s, x(), 9.5).is_empty());
        // Tangent at the top: not crossed; at the bottom: touched twice at one place, so pairs stay even.
        assert!(crossings(&v, &s, x(), 9.0).is_empty());
        assert_eq!(crossings(&v, &s, x(), -1.0), vec![3.0, 3.0]);
        assert_eq!(loop_extent(&v, &s, x()), Some((-1.0, 9.0)));
    }
}

#[test]
fn an_arc_loop_crosses_the_same_bits_either_way_round() {
    // A lens of two arcs crossed on a slant: no straight edge, so reversal must keep every bit.
    // Chord (−4, 0)–(4, 0); r = 5 about (0, 3) below it, about (0, −3) above it.
    let v = [P2::new(-4.0, 0.0), P2::new(4.0, 0.0)];
    let s = [Span::Arc { center: P2::new(0.0, 3.0), ccw: true }, Span::Arc { center: P2::new(0.0, -3.0), ccw: true }];
    let (rv, rs) = reversed(&v, &s);
    let d = Dir2::new(Vec2::new(3.0, 4.0)).unwrap();
    for k in -40..=40 {
        let c = 0.173 * k as f64;
        let ahead = crossings(&v, &s, d, c);
        assert_eq!(ahead.len() % 2, 0, "c = {c}");
        assert_eq!(ahead, crossings(&rv, &rs, d, c), "c = {c}");
    }
    assert_eq!(loop_extent(&v, &s, d), loop_extent(&rv, &rs, d));
}

#[test]
fn crossings_alternate_with_the_winding() {
    let (v, s) = arched();
    for d in [x(), Dir2::new(Vec2::new(1.0, 1.0)).unwrap(), Dir2::new(Vec2::new(-2.0, 7.0)).unwrap()] {
        let (n, (lo, hi)) = (d.perp().vec(), loop_extent(&v, &s, d).unwrap());
        for k in 1..60 {
            let c = lo + (hi - lo) * (k as f64 + 0.37) / 60.0;
            let cuts = crossings(&v, &s, d, c);
            assert_eq!(cuts.len() % 2, 0);
            let at = |t: f64| P2::ORIGIN + n * c + d.vec() * t;
            for (i, w) in cuts.windows(2).enumerate() {
                if w[1] - w[0] > 1e-6 {
                    let inside = loop_winding(&v, &s, at(0.5 * (w[0] + w[1]))) != 0;
                    assert_eq!(inside, i % 2 == 0, "d = {d:?}, c = {c}, gap {i}");
                }
            }
            // Each crossing lies on the loop: on an edge's line or on the arch's circle.
            for &t in &cuts {
                let p = at(t);
                let on_arch = (p.distance(P2::new(600.0, 325.0)) - 1275.0).abs() < 1e-9;
                let on_side = p.x.abs() < 1e-9 || (p.x - 1200.0).abs() < 1e-9 || p.y.abs() < 1e-9;
                assert!(on_arch || on_side, "{p:?}");
            }
        }
    }
}

#[test]
fn the_extent_reaches_the_arch_top() {
    let (v, s) = arched();
    assert_eq!(loop_extent(&v, &s, x()), Some((0.0, 1600.0)));
    // Across y, the arch passes neither side's turn: its ends bound it.
    let y = Dir2::new(Vec2::new(0.0, 1.0)).unwrap();
    assert_eq!(loop_extent(&v, &s, y), Some((-1200.0, 0.0)));
}

#[test]
fn a_loop_of_the_wrong_shape_crosses_nothing() {
    let v = [P2::new(0.0, 0.0), P2::new(1.0, 1.0)];
    assert!(crossings(&v, &[Span::Line], x(), 0.5).is_empty());
    assert!(crossings(&[], &[], x(), 0.5).is_empty());
    assert_eq!(loop_extent(&v, &[Span::Line], x()), None);
}
