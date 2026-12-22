//! Paths: spans end to end share their ends bit for bit, give back the data they were made from, and a refused span
//! is named.

use ludwig_math::tol::{EXTENT, Tol};
use ludwig_math::vec::Point2;
use ludwig_plane::curve::{Curve, Refusal};
use ludwig_plane::path::{Path, Refused, Span};
use proptest::prelude::*;

const TOL: Tol = Tol::RESOLUTION;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn bits(p: Point2) -> (u64, u64) {
    (p.x.to_bits(), p.y.to_bits())
}

/// A room's outline: three walls and a door swing back to the start, the arc's end a little off its circle.
fn room() -> (Point2, Vec<Span>) {
    let start = p(0.1 + 0.2, -0.0);
    let spans = vec![
        Span::Line { to: p(4200.0000001, 0.3) },
        Span::Line { to: p(4200.0000001, 3150.7) },
        Span::Arc { center: p(3300.0000001, 3150.7), to: p(3300.0000001, 4050.7000002), ccw: true },
        Span::Line { to: start },
    ];
    (start, spans)
}

#[test]
fn spans_share_their_ends_and_come_back_unchanged() {
    let (start, spans) = room();
    let path = Path::new(start, &spans, TOL).unwrap();
    assert_eq!(bits(path.start()), bits(start));
    assert!(path.closed());
    let back: Vec<Span> = path.spans().collect();
    assert_eq!(back, spans);
    let mut at = start;
    for (c, s) in path.curves().iter().zip(&back) {
        let (a, b) = c.ends().unwrap();
        assert_eq!(bits(a), bits(at));
        assert_eq!(bits(b), bits(s.to()));
        at = b;
    }
    let Curve::Arc(arc) = path.curves()[2] else { panic!("{:?}", path.curves()[2]) };
    assert!(arc.ccw());
    assert_eq!(arc.radius(), 900.0);
    // The arc keeps its end as given, 2e-7 off its circle.
    assert_eq!(bits(arc.end()), bits(p(3300.0000001, 4050.7000002)));
}

#[test]
fn an_open_path_is_not_closed() {
    let path = Path::new(p(0.0, 0.0), &[Span::Line { to: p(1.0, 0.0) }, Span::Line { to: p(1.0, 1.0) }], TOL).unwrap();
    assert!(!path.closed());
    assert_eq!(path.end(), p(1.0, 1.0));
}

#[test]
fn a_refused_span_is_named() {
    let refused = |start, spans: &[Span]| Path::new(start, spans, TOL).unwrap_err();
    let o = p(0.0, 0.0);
    assert_eq!(refused(o, &[]), Refused { span: 0, why: Refusal::Degenerate });
    let twice = [Span::Line { to: p(5.0, 0.0) }, Span::Line { to: p(5.0, 0.0) }];
    assert_eq!(refused(o, &twice), Refused { span: 1, why: Refusal::Degenerate });
    let off = [Span::Line { to: p(5.0, 0.0) }, Span::Arc { center: p(5.0, 5.0), to: p(10.0, 5.01), ccw: true }];
    assert_eq!(refused(o, &off), Refused { span: 1, why: Refusal::OffCircle });
    let far = [Span::Line { to: p(2.0 * EXTENT, 0.0) }];
    assert_eq!(refused(o, &far), Refused { span: 0, why: Refusal::OutOfSpace });
    let nan = [Span::Line { to: p(1.0, 1.0) }, Span::Line { to: p(f64::NAN, 1.0) }];
    assert_eq!(refused(o, &nan).span, 1);
}

proptest! {
    /// Any chain of segments and quarter-circle arcs between whole-ish points reads back as made, bit for bit.
    #[test]
    fn a_path_gives_back_its_spans(
        start in (-1e6..1e6f64, -1e6..1e6f64),
        steps in prop::collection::vec((0.5..5e3f64, 0u8..4, any::<bool>(), any::<bool>()), 1..12),
    ) {
        let mut at = p(start.0, start.1);
        let mut spans = Vec::new();
        for (len, dir, arc, ccw) in steps {
            let axis = [p(1.0, 0.0), p(0.0, 1.0), p(-1.0, 0.0), p(0.0, -1.0)][usize::from(dir)];
            let to = p(at.x + axis.x * len, at.y + axis.y * len);
            spans.push(if arc {
                // A half circle on the chord: its centre is the chord's middle.
                Span::Arc { center: p((at.x + to.x) / 2.0, (at.y + to.y) / 2.0), to, ccw }
            } else {
                Span::Line { to }
            });
            at = to;
        }
        let made = Path::new(p(start.0, start.1), &spans, TOL);
        // A half circle on an inexact middle can be refused as off its circle; anything made gives back its spans.
        if let Ok(path) = made {
            let back: Vec<Span> = path.spans().collect();
            prop_assert_eq!(back.len(), spans.len());
            for (a, b) in back.iter().zip(&spans) {
                prop_assert_eq!(bits(a.to()), bits(b.to()));
            }
            prop_assert_eq!(back, spans);
        } else {
            prop_assert_eq!(made.unwrap_err().why, Refusal::OffCircle);
        }
    }
}

#[test]
fn a_closed_path_holds_what_it_winds_round_and_an_open_one_nothing() {
    // A door: a quarter arc bowing out past the straight line between its ends.
    let quarter = Span::Arc { center: p(0.0, 0.0), to: p(0.0, 10.0), ccw: true };
    let door = [Span::Line { to: p(10.0, 0.0) }, quarter, Span::Line { to: p(0.0, 0.0) }];
    let closed = Path::new(p(0.0, 0.0), &door, TOL).unwrap();
    assert!(closed.holds(p(1.0, 1.0)) && closed.holds(p(7.0, 7.0)), "under the arc, past its chord");
    assert!(!closed.holds(p(7.2, 7.2)) && !closed.holds(p(-1.0, 1.0)));
    let other_way = [Span::Line { to: p(0.0, 10.0) }, Span::Arc { center: p(0.0, 0.0), to: p(10.0, 0.0), ccw: false }];
    let back = Path::new(p(0.0, 0.0), &[&other_way[..], &door[2..]].concat(), TOL).unwrap();
    assert!(back.holds(p(7.0, 7.0)) && !back.holds(p(7.2, 7.2)), "whichever way it runs");
    let open = Path::new(p(0.0, 0.0), &door[..2], TOL).unwrap();
    assert!(!open.holds(p(1.0, 1.0)));
}
