//! M11.3: the hatch clipped to rings with arc edges (D8). A disc's lines end on its circle and sweep its closed-form
//! area; a ring's dashes skip its hole; straight spans given beside the vertices change no bit.

use ludwig_material::catalogue::Material;
use ludwig_material::hatch::{Mark, Placement, Ring, hatch, hatch_rings};
use ludwig_math::area::Span;
use ludwig_math::vec::Point2 as P2;
use std::f64::consts::PI;

const C: P2 = P2::new(500.0, 300.0);

/// A full circle about `C`: one vertex, its arc back to itself.
fn circle(r: f64) -> ([P2; 1], [Span; 1]) {
    ([P2::new(C.x + r, C.y)], [Span::Arc { center: C, ccw: true }])
}

fn dashes(marks: &[Mark]) -> impl Iterator<Item = (usize, P2, P2)> + '_ {
    marks.iter().filter_map(|m| match *m {
        Mark::Dash { family, a, b } => Some((family, a, b)),
        Mark::Dot { .. } => None,
    })
}

#[test]
fn a_discs_lines_end_on_its_circle_and_sweep_its_area() {
    let r = 400.0;
    let (v, s) = circle(r);
    let disc = [Ring { vertices: &v, spans: Some(&s) }];
    for m in Material::ALL {
        let p = m.pattern();
        let place = Placement::of(&p, 20.0, 1.0);
        let marks = hatch_rings(&p, &disc, &place).unwrap();
        for (k, f) in p.families.iter().enumerate() {
            let pitch = f.pitch.abs() * place.mm_per_unit;
            let mut swept = 0.0;
            for (_, a, b) in dashes(&marks).filter(|d| d.0 == k) {
                for e in [a, b] {
                    assert!(e.distance(C) <= r + 1e-9, "{m:?} family {k}: {e:?} outside");
                    if f.dashes.is_empty() {
                        assert!((e.distance(C) - r).abs() < 1e-9, "{m:?} family {k}: {e:?} not on the circle");
                    }
                }
                swept += a.distance(b) * pitch;
            }
            if f.dashes.is_empty() {
                // Each line stands for a band one pitch wide: off the area by at most a pitch along each chord's
                // two ends.
                assert!((swept - PI * r * r).abs() <= 2.0 * pitch * 2.0 * r, "{m:?} family {k}: {swept}");
            }
        }
        for mark in &marks {
            if let Mark::Dot { at, .. } = *mark {
                assert!(at.distance(C) <= r + 1e-9);
            }
        }
    }
}

#[test]
fn a_rings_dashes_skip_its_hole() {
    let (outer, inner) = ((400.0, circle(400.0)), (150.0, circle(150.0)));
    let rings = [
        Ring { vertices: &outer.1.0, spans: Some(&outer.1.1) },
        Ring { vertices: &inner.1.0, spans: Some(&inner.1.1) },
    ];
    for m in Material::ALL {
        let p = m.pattern();
        let marks = hatch_rings(&p, &rings, &Placement::of(&p, 20.0, 1.0)).unwrap();
        assert!(!marks.is_empty() || p.families.is_empty(), "{m:?}");
        for (k, a, b) in dashes(&marks) {
            for q in [a, b, a.lerp(b, 0.5)] {
                let d = q.distance(C);
                assert!(d >= inner.0 - 1e-9 && d <= outer.0 + 1e-9, "{m:?} family {k}: {q:?} at {d}");
            }
            if p.families[k].dashes.is_empty() {
                for e in [a, b] {
                    let d = e.distance(C);
                    assert!((d - outer.0).abs() < 1e-9 || (d - inner.0).abs() < 1e-9, "{m:?}: {e:?}");
                }
            }
        }
    }
}

#[test]
fn straight_spans_beside_the_vertices_change_no_bit() {
    let v = [P2::new(0.0, 0.0), P2::new(1200.0, 0.0), P2::new(1200.0, 1450.0), P2::new(0.0, 1450.0)];
    let lines = [Span::Line; 4];
    for m in Material::ALL {
        let p = m.pattern();
        let place = Placement { origin: P2::new(3.3, 7.7), ..Placement::of(&p, 25.0, 0.6) };
        let plain = hatch(&p, &[v.to_vec()], &place).unwrap();
        assert_eq!(plain, hatch_rings(&p, &[Ring { vertices: &v, spans: Some(&lines) }], &place).unwrap());
    }
}

#[test]
fn spans_that_do_not_match_are_refused() {
    let p = Material::Concrete.pattern();
    let v = [P2::new(0.0, 0.0), P2::new(1.0, 0.0), P2::new(0.0, 1.0)];
    let place = Placement::of(&p, 20.0, 1.0);
    assert!(hatch_rings(&p, &[Ring { vertices: &v, spans: Some(&[Span::Line]) }], &place).is_err());
    let bad = [Span::Line, Span::Line, Span::Arc { center: P2::new(f64::NAN, 0.0), ccw: true }];
    assert!(hatch_rings(&p, &[Ring { vertices: &v, spans: Some(&bad) }], &place).is_err());
}
