//! Tracking: guides from the last point and through rested points, their crossings with each other and with curves,
//! points along them, their rank among the snap kinds, and the one-shot kind.

use ludwig_math::tol::Tol;
use ludwig_math::vec::Point2;
use ludwig_plane::curve::{Circle, Curve, Seg};
use ludwig_plane::guide::{Guide, cross, meets};
use ludwig_plane::hit::{Hit, line_hits};
use ludwig_plane::snap::{Ask, Kind, Kinds, On, Snap, snap};
use proptest::prelude::*;

const T: Tol = Tol::RESOLUTION;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn seg(a: (f64, f64), b: (f64, f64)) -> Curve {
    Seg::new(p(a.0, a.1), p(b.0, b.1), T).unwrap().into()
}

fn circle(c: (f64, f64), r: f64) -> Curve {
    Circle::new(p(c.0, c.1), r, T).unwrap().into()
}

/// The polar set every `step` degrees from `last`, and the ortho pair through each rested point.
fn guides(last: Point2, step: u16, rested: &[Point2]) -> Vec<Guide> {
    let mut g = Guide::polar(last, step);
    rested.iter().for_each(|&r| g.extend(Guide::ortho(r)));
    g
}

fn ask(cursor: Point2, aperture: f64, last: Point2, guides: &[Guide]) -> Ask<'_> {
    Ask { cursor, aperture, kinds: Kinds::ALL, last: Some(last), grid: None, guides, tol: T }
}

fn run(a: &Ask, curves: &[Curve]) -> Option<Snap<usize>> {
    snap(a, curves.iter().enumerate())
}

#[test]
fn polar_and_ortho_sets() {
    let o = p(1.5, -2.5);
    let degs = |g: Vec<Guide>| g.iter().map(|g| g.deg).collect::<Vec<_>>();
    assert_eq!(degs(Guide::polar(o, 15)), (0..12).map(|k| 15 * k).collect::<Vec<_>>());
    assert_eq!(degs(Guide::polar(o, 90)), [0, 90]);
    assert_eq!(degs(Guide::polar(o, 7)), [] as [i32; 0], "7 does not divide 180");
    assert_eq!(degs(Guide::polar(o, 0)), [] as [i32; 0]);
    assert_eq!(Guide::ortho(o), [Guide { through: o, deg: 0 }, Guide { through: o, deg: 90 }]);
    assert_eq!(Kinds::only(Kind::Centre), Kinds::NONE.with(Kind::Centre));
}

#[test]
fn the_last_point_and_a_rested_point_line_up_exactly() {
    let (last, rested) = (p(1000.1, 2000.3), p(3456.789, -12.34));
    let g = guides(last, 90, &[rested]);
    let s = run(&ask(p(3457.0, 2000.1), 1.0, last, &g), &[]).unwrap();
    assert_eq!((s.kind(), s.at), (Kind::Track, p(3456.789, 2000.3)), "the rested x and the last y, to the bit");
    assert_eq!(s.on, On::Guides { a: g[0], b: g[3] });
    assert_eq!(s.on.locate(|_: usize| None, None, T), Some(s.at));
}

#[test]
fn along_a_guide() {
    let last = p(0.0, 0.0);
    let g = guides(last, 15, &[]);
    let s = run(&ask(p(500.3, 0.4), 1.0, last, &g), &[]).unwrap();
    assert_eq!((s.kind(), s.at), (Kind::Along, p(500.3, 0.0)), "a horizontal guide keeps its y");
    let s = run(&ask(p(866.2, 499.9), 1.0, last, &g), &[]).unwrap();
    let On::Along { guide, .. } = s.on else { panic!("{s:?}") };
    assert_eq!(guide.deg, 30);
    assert!(guide.distance(s.at) <= 1e-12);
    assert_eq!(s.on.locate(|_: usize| None, None, T), Some(s.at));
}

#[test]
fn guides_through_one_point_do_not_snap_to_it() {
    let last = p(10.0, 10.0);
    let g = guides(last, 15, &[]);
    assert_eq!(cross(&g[0], &g[1], T), None);
    assert_eq!(run(&Ask { kinds: Kinds::only(Kind::Track), ..ask(p(10.1, 10.1), 1.0, last, &g) }, &[]), None);
}

#[test]
fn a_guide_meets_a_curve_and_follows_it() {
    let last = p(0.0, 0.0);
    let g = guides(last, 90, &[]);
    let mut c = vec![circle((100.0, 30.0), 50.0)];
    let s = run(&ask(p(60.2, 0.3), 1.0, last, &g), &c).unwrap();
    assert_eq!(s.kind(), Kind::Track);
    assert!(matches!(s.on, On::GuideCurve { curve: 0, .. }), "{s:?}");
    assert_eq!(s.at.y, 0.0, "on the horizontal guide, exactly");
    assert!(s.at.distance(p(60.0, 0.0)) <= 1e-12, "{s:?}");
    assert_eq!(s.on.locate(|k| c.get(k), None, T), Some(s.at));
    c[0] = circle((100.0, 40.0), 50.0);
    assert!(s.on.locate(|k| c.get(k), None, T).unwrap().distance(p(70.0, 0.0)) <= 1e-12, "the nearer crossing");
}

#[test]
fn a_guide_along_a_segment_overlaps_it_and_an_end_on_a_guide_is_that_end() {
    let g = Guide { through: p(0.0, 0.0), deg: 0 };
    let along = seg((7.0, 0.0), (3.0, 0.0));
    let o = Hit::Overlap { at: [p(3.0, 0.0), p(7.0, 0.0)], t1: [3.0, 7.0], t2: [1.0, 0.0] };
    assert_eq!(line_hits(&g.line(), &along, T), [o], "by ascending distance along the line");
    assert_eq!(meets(&g, &along, T), [], "its ends are end snaps");
    let up = seg((5.0, 0.0), (5.0, 10.0));
    assert_eq!(meets(&g, &up, T), [(0.0, p(5.0, 0.0))]);
    let near = seg((5.0, 1e-7), (5.0, 10.0));
    assert_eq!(meets(&g, &near, T), [(0.0, p(5.0, 0.0))], "within the tolerance: the end, on the guide's y");
}

#[test]
fn targets_on_curves_come_first() {
    let last = p(0.0, 0.0);
    let g = guides(last, 90, &[p(10.0, 5.0)]);
    let c = [seg((10.4, 0.4), (20.0, 5.0))];
    let s = run(&ask(p(10.1, 0.1), 1.0, last, &g), &c).unwrap();
    assert_eq!((s.kind(), s.at), (Kind::End, p(10.4, 0.4)), "an end beats a nearer guide crossing");
    // A curve beside a guide, with no crossing: its nearest point beats the point along the guide.
    let c = [seg((0.0, 0.5), (100.0, 0.5))];
    let s = run(&ask(p(30.0, 0.25), 1.0, last, &g), &c).unwrap();
    assert_eq!((s.kind(), s.at), (Kind::Nearest, p(30.0, 0.5)));
    let s = run(&Ask { kinds: Kinds::ALL.without(Kind::Nearest), ..ask(p(30.0, 0.25), 1.0, last, &g) }, &c).unwrap();
    assert_eq!((s.kind(), s.at), (Kind::Along, p(30.0, 0.0)));
}

#[test]
fn a_one_shot_kind_passes_over_the_others() {
    let last = p(0.0, 0.0);
    let c = [seg((0.0, 0.0), (10.0, 0.0)), circle((10.0, 6.0), 5.0)];
    let a = Ask { kinds: Kinds::only(Kind::Centre), ..ask(p(10.0, 0.5), 7.0, last, &[]) };
    assert_eq!(run(&a, &c).unwrap().on, On::Centre { curve: 1 });
    let a = Ask { kinds: Kinds::only(Kind::Tangent), ..ask(p(3.0, -3.0), 1.0, last, &[]) };
    assert_eq!(run(&a, &c), None, "no tangent there: the host refuses the pick");
}

proptest! {
    /// Horizontal from the last point, vertical through a rested point: their crossing has the rested x and the last
    /// y exactly, wherever they are.
    #[test]
    fn axis_guides_cross_exactly(
        x0 in -1e7..1e7f64, y0 in -1e7..1e7f64, x1 in -1e7..1e7f64, y1 in -1e7..1e7f64,
        dx in -0.5..0.5f64, dy in -0.5..0.5f64,
    ) {
        prop_assume!((x1 - x0).abs() > 2.0 && (y1 - y0).abs() > 2.0);
        let (last, rested) = (p(x0, y0), p(x1, y1));
        let g = guides(last, 90, &[rested]);
        let a = Ask { kinds: Kinds::only(Kind::Track), ..ask(p(x1 + dx, y0 + dy), 1.0, last, &g) };
        let s = run(&a, &[]).unwrap();
        prop_assert_eq!(s.at, p(x1, y0));
        prop_assert_eq!(s.on.locate(|_: usize| None, None, T), Some(s.at));
    }
}
