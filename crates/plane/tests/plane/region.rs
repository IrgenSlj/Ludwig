//! The region under a point (`docs/PLANE.md` 11.4, 11.4a): the face's loops and moments, and the same answer read
//! back from the bytes that carry it between the page's two modules, to the bit.

use ludwig_math::tol::Tol;
use ludwig_math::vec::Point2;
use ludwig_plane::curve::{Arc, Circle, Curve, Refusal as CurveRefusal, Seg};
use ludwig_plane::graph::{Refusal, arrange};
use ludwig_plane::region::{Cache, Miss, Region, answer, ask, bridges, find, serve};

const T: Tol = Tol::RESOLUTION;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn seg(a: (f64, f64), b: (f64, f64)) -> Curve {
    Seg::new(p(a.0, a.1), p(b.0, b.1), T).unwrap().into()
}

/// The invented arched frame: three sides open at the top, the arch over them, and the opening as a rectangle.
fn frame() -> Vec<Curve> {
    let corners = [(0.0, 1450.0), (0.0, 0.0), (1200.0, 0.0), (1200.0, 1450.0)];
    let opening = [(110.0, 200.0), (1090.0, 200.0), (1090.0, 1380.0), (110.0, 1380.0), (110.0, 200.0)];
    let arch = Arc::new(p(600.0, 325.0), p(1200.0, 1450.0), p(0.0, 1450.0), true, T).unwrap();
    let sides = corners.windows(2).chain(opening.windows(2)).map(|w| seg(w[0], w[1]));
    sides.chain([arch.into()]).collect()
}

/// The answer as the other module reads it.
fn across(curves: &[Curve], at: Point2) -> Result<Region, Miss> {
    answer(&serve(&ask(curves, at, T)), T).expect("an answer from this build")
}

/// Debug text tells every pair of distinct finite numbers apart, signed zeros included.
fn bits<T: std::fmt::Debug>(x: &T) -> String {
    format!("{x:?}")
}

#[test]
fn the_arched_frames_region_crosses_the_bytes_to_the_bit() {
    let curves = frame();
    let region = find(&curves, p(50.0, 50.0), T).expect("the frame closes around the point");
    assert_eq!(region.loops.len(), 2, "the outline and the opening");
    assert!(region.loops.iter().all(|l| l.closed()));
    assert_eq!(region.loops[1].curves().len(), 4);
    assert!((region.moments.length - 9_669.391_181_947_007).abs() < 1e-9, "{}", region.moments.length);
    assert_eq!(bits(&across(&curves, p(50.0, 50.0))), bits(&Ok::<_, Miss>(region)));

    // Inside the opening the face is the rectangle alone; a reversed arch and a circle cross as they are stored.
    let mut more = frame();
    let Curve::Arc(arch) = more.pop().unwrap() else { unreachable!() };
    more.push(arch.reversed().into());
    more.push(Circle::new(p(600.0, 800.0), 100.0, T).unwrap().into());
    let inner = find(&more, p(200.0, 300.0), T).unwrap();
    assert_eq!(inner.loops.len(), 2, "the opening and the circle in it");
    assert_eq!(bits(&across(&more, p(200.0, 300.0))), bits(&Ok::<_, Miss>(inner)));
}

#[test]
fn misses_cross_with_their_open_ends_and_refusals() {
    let u: Vec<Curve> =
        [(0.0, 100.0), (0.0, 0.0), (100.0, 0.0), (100.0, 100.0)].windows(2).map(|w| seg(w[0], w[1])).collect();
    let open = find(&u, p(50.0, 50.0), T).unwrap_err();
    assert_eq!(open, Miss::Open(vec![p(0.0, 100.0), p(100.0, 100.0)]));
    assert_eq!(across(&u, p(50.0, 50.0)).unwrap_err(), open);

    let end = p(7.5e-7, 0.0);
    let arc = Arc::new(p(7.5e-7, -5.0), end, p(-5.0 + 7.5e-7, -5.0), true, T).unwrap();
    let crowded = [seg((0.0, 0.0), (0.0, 10.0)), seg((1.5e-6, 0.0), (10.0, -3.0)), arc.into()];
    let refused = Miss::Arrange(Refusal::Crowded { at: end, near: [p(0.0, 0.0), p(1.5e-6, 0.0)] });
    assert_eq!(find(&crowded, p(1.0, 1.0), T).unwrap_err(), refused);
    assert_eq!(across(&crowded, p(1.0, 1.0)).unwrap_err(), refused);
}

#[test]
fn a_shifted_semicircle_diameter_reports_an_unwritable_loop() {
    let arc: Curve = Arc::new(p(0.0, 0.0), p(10.0, 0.0), p(-10.0, 0.0), true, T).unwrap().into();
    let at = p(0.0, 5.0);
    let diameter = seg((10.0, 0.0), (-10.0, 0.0));
    let graph = arrange(&[arc, diameter], T).unwrap();
    assert_eq!(graph.vertices.len() + graph.faces.len() + graph.outside.len(), graph.edges.len() + 2);
    let exact = find(&[arc, diameter], at, T).unwrap();
    assert_eq!(exact.loops.len(), 1);
    assert!(exact.loops[0].closed());
    let pi = std::f64::consts::PI;
    assert!((exact.moments.area - 50.0 * pi).abs() < 1e-12);
    assert!((exact.moments.length - (20.0 + 10.0 * pi)).abs() < 1e-12);

    let offset = 0.8e-6;
    let shifted = seg((10.0 - offset, 0.0), (-10.0 - offset, 0.0));
    let expected = Miss::InvalidLoop { at: p(-10.0 - offset, 0.0), why: CurveRefusal::OffCircle };
    for arc in [arc, arc.reversed()] {
        for line in [shifted, shifted.reversed()] {
            for curves in [[arc, line], [line, arc]] {
                assert_eq!(bits(&find(&curves, at, T).unwrap_err()), bits(&expected));
                assert_eq!(bits(&across(&curves, at).unwrap_err()), bits(&expected));
            }
        }
    }
    let open = seg((10.0 - 1.2e-6, 0.0), (-10.0 - 1.2e-6, 0.0));
    assert!(matches!(find(&[arc, open], at, T), Err(Miss::Open(_))));
}

#[test]
fn bytes_from_another_build_get_no_answer() {
    let question = ask(&frame(), p(50.0, 50.0), T);
    let mut other = question.clone();
    other[0] += 1;
    assert!(serve(&other).is_empty(), "another version");
    assert!(serve(&question[..question.len() - 1]).is_empty(), "cut short");
    let reply = serve(&question);
    assert!(answer(&[], T).is_none());
    assert!(answer(&reply[..reply.len() - 1], T).is_none(), "cut short");
    assert!(answer(&[reply.as_slice(), &[0]].concat(), T).is_none(), "a byte too many");
}

#[test]
fn cached_picks_agree_with_fresh_arrangements_after_edits_and_undo() {
    let original = frame();
    let mut edited = original.clone();
    edited.push(Circle::new(p(600.0, 800.0), 100.0, T).unwrap().into());
    let inside_opening = p(600.0, 800.0);
    let outside = p(-50.0, 800.0);
    let arch = p(600.0, 1530.0);
    let mut cache = Cache::default();
    let original_reply = serve(&ask(&original, inside_opening, T));
    let edited_reply = serve(&ask(&edited, inside_opening, T));
    assert_ne!(original_reply, edited_reply);
    for curves in [&original, &edited, &original] {
        for at in [inside_opening, arch, outside, p(600.0, 900.0), p(0.0, 0.0)] {
            let question = ask(curves, at, T);
            assert_eq!(cache.serve(&question), serve(&question), "{at:?}");
            assert!(cache.serve(&question[..question.len() - 1]).is_empty());
        }
    }
}

/// The area round `at` once the gaps no wider than `gap` are closed.
fn bridged(curves: &[Curve], at: Point2, gap: f64) -> Option<f64> {
    let Err(Miss::Open(ends)) = find(curves, at, T) else { panic!("it is open") };
    let more = bridges(curves, &ends, gap, T).into_iter().map(Curve::from);
    let all: Vec<Curve> = curves.iter().copied().chain(more).collect();
    find(&all, at, T).ok().map(|r| r.moments.area)
}

#[test]
fn gaps_between_ends_and_short_of_a_curve_are_closed_up_to_a_width() {
    // One corner of a square is 3 short on one side; the next side stops 2 below the top, which runs on past it.
    let room = [
        seg((0.0, 0.0), (100.0, 0.0)),
        seg((100.0, 0.0), (100.0, 98.0)),
        seg((120.0, 100.0), (0.0, 100.0)),
        seg((0.0, 100.0), (0.0, 3.0)),
    ];
    let at = p(50.0, 50.0);
    let area = bridged(&room, at, 3.5).expect("both are closed");
    assert!((area - 10_000.0).abs() < 1e-9, "{area}");
    assert_eq!(bridged(&room, at, 2.5), None, "one is wider than that");
}

#[test]
fn a_line_that_runs_past_another_and_a_stray_one_cut_nothing_off() {
    // The left side runs 2 past the bottom at a slant, a stray line stands in the room, and only the top has a gap.
    let room = [
        seg((-0.5, -2.0), (25.0, 100.0)),
        seg((-20.0, 0.0), (100.0, 0.0)),
        seg((100.0, 0.0), (100.0, 100.0)),
        seg((100.0, 100.0), (27.0, 100.0)),
        seg((60.0, 40.0), (60.0, 60.0)),
    ];
    let Err(Miss::Open(ends)) = find(&room, p(50.0, 50.0), T) else { panic!("it is open") };
    assert_eq!(bridges(&room, &ends, 3.0, T), [Seg::new(p(27.0, 100.0), p(25.0, 100.0), T).unwrap()]);
}

#[test]
fn an_arc_that_nearly_closes_is_closed_from_end_to_end() {
    let (c, a) = (p(0.0, 0.0), 0.02_f64);
    let arc = Arc::new(c, p(50.0, 0.0), p(50.0 * a.cos(), -50.0 * a.sin()), true, T).unwrap();
    let area = bridged(&[arc.into()], c, 1.5).expect("closed");
    assert!((area - 2500.0 * std::f64::consts::PI).abs() < 0.01, "{area}");
}
