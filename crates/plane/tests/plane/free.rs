//! What the plane does with pieces of ellipses and cubics: meetings against a walk along the curve, then cuts, offsets,
//! faces, snaps and moves.

use ludwig_math::num::{cos, sin};
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Vec2};
use ludwig_plane::corner::{self, Pick, chamfer, fillet};
use ludwig_plane::curve::{Circle, Curve, Free, Seg, Way};
use ludwig_plane::cut::{self, End};
use ludwig_plane::edge;
use ludwig_plane::graph::arrange;
use ludwig_plane::hit::{Hit, hits};
use ludwig_plane::offset::{self, Join};
use ludwig_plane::parts;
use ludwig_plane::path::{Path, Span};
use ludwig_plane::place::Motion;
use ludwig_plane::region;
use ludwig_plane::snap::{Kind, Kinds, On};
use proptest::prelude::*;
use std::f64::consts::{PI, TAU};

const T: Tol = Tol::RESOLUTION;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn seg(a: Point2, b: Point2) -> Curve {
    Seg::new(a, b, T).unwrap().into()
}

fn ellipse(center: Point2, long: Vec2, ratio: f64, from: f64, sweep: f64) -> Free {
    let at = |a: f64| center + long * cos(a) + long.perp() * (ratio * sin(a));
    Free::new(at(from), Way::Ellipse { center, long, ratio, ccw: sweep > 0.0 }, at(from + sweep), T).unwrap()
}

fn cubic(points: [Point2; 4]) -> Free {
    Free::new(points[0], Way::Cubic { a: points[1], b: points[2] }, points[3], T).unwrap()
}

/// An ellipse of 50 and 30 about the origin, as two halves.
fn whole() -> Path {
    let way = Way::Ellipse { center: p(0.0, 0.0), long: Vec2::new(50.0, 0.0), ratio: 0.6, ccw: true };
    Path::new(p(50.0, 0.0), &[Span::Free { way, to: p(-50.0, 0.0) }, Span::Free { way, to: p(50.0, 0.0) }], T).unwrap()
}

fn any_point() -> impl Strategy<Value = Point2> {
    (-1000.0..1000.0, -1000.0..1000.0).prop_map(|(x, y)| p(x, y))
}

fn any_free() -> impl Strategy<Value = Free> {
    let round = (any_point(), any_point(), 0.05..1.0f64, 0.0..TAU, 0.05..6.2f64, any::<bool>())
        .prop_filter("an axis has a length", |(_, long, ..)| long.to_vec().length() > 1.0)
        .prop_map(|(center, long, ratio, from, sweep, ccw)| {
            ellipse(center, long.to_vec(), ratio, from, if ccw { sweep } else { -sweep })
        });
    let bent = [any_point(), any_point(), any_point(), any_point()]
        .prop_filter("its ends lie apart", |q| q[0].distance(q[3]) > 1.0)
        .prop_map(cubic);
    prop_oneof![round, bent]
}

fn any_other() -> impl Strategy<Value = Curve> {
    prop_oneof![
        (any_point(), any_point()).prop_filter_map("long", |(a, b)| Seg::new(a, b, T).ok().map(Curve::from)),
        (any_point(), 1.0..800.0f64).prop_map(|(c, r)| Circle::new(c, r, T).unwrap().into()),
        any_free().prop_map(Curve::from),
    ]
}

fn at(hit: &Hit) -> (Point2, f64, f64) {
    match *hit {
        Hit::Cross { at, t1, t2 } | Hit::Touch { at, t1, t2 } => (at, t1, t2),
        Hit::Overlap { at, t1, t2 } => (at[0], t1[0], t2[0]),
    }
}

/// How far off `other` a point is, below 0 on its right.
fn side(other: &Curve, q: Point2) -> f64 {
    let (t, at) = other.nearest(q).unwrap();
    at.distance(q).copysign(other.tangent(t).vec().cross(q - at))
}

#[test]
fn a_line_meets_an_ellipse_where_it_says() {
    let half: Curve = ellipse(p(0.0, 0.0), Vec2::new(50.0, 0.0), 0.6, 0.0, PI).into();
    // At x = 30 the ellipse of 50 and 30 is 24 high.
    let found = hits(&half, &seg(p(30.0, -10.0), p(30.0, 100.0)), T);
    assert!(matches!(found[..], [Hit::Cross { at, .. }] if at.distance(p(30.0, 24.0)) < 1e-9), "{found:?}");
    let found = hits(&seg(p(-100.0, 30.0), p(100.0, 30.0)), &half, T);
    assert!(
        matches!(found[..], [Hit::Touch { at, t1, .. }] if at.distance(p(0.0, 30.0)) < 1e-6 && (t1 - 0.5).abs() < 1e-8),
        "{found:?}"
    );
    // Along the long axis: both its ends.
    assert_eq!(hits(&half, &seg(p(-100.0, 0.0), p(100.0, 0.0)), T).len(), 2);
    assert_eq!(hits(&half, &seg(p(-100.0, 30.1), p(100.0, 30.1)), T), []);
}

#[test]
fn an_s_meets_its_chord_three_times() {
    let s = cubic([p(0.0, 0.0), p(10.0, 30.0), p(20.0, -30.0), p(30.0, 0.0)]);
    let found = hits(&s.into(), &seg(p(0.0, 0.0), p(30.0, 0.0)), T);
    let xs: Vec<f64> = found.iter().map(|h| at(h).0.x).collect();
    assert!(xs.len() == 3 && (xs[1] - 15.0).abs() < 1e-9, "{found:?}");
    assert!(found.iter().all(|h| matches!(h, Hit::Cross { .. })), "{found:?}");
}

#[test]
fn two_meetings_close_beside_a_narrow_bend_are_both_found() {
    // The cubic passes close beside itself, and the ellipse crosses both its ways within one stretch.
    let bent = cubic([p(433.98, 692.18), p(0.0, 0.0), p(380.99, 0.0), p(272.06, 540.05)]);
    let start = p(396.8083099219119, -355.53398994315876);
    let long = Vec2::new(-353.96145477389257, -843.9394846424813);
    let way = Way::Ellipse { center: p(328.89923378953426, 0.0), long, ratio: 0.2316282170909578, ccw: false };
    let round = Free::new(start, way, p(528.2807524263897, 762.1171512412859), Tol::new(1e-5).unwrap()).unwrap();
    assert_eq!(hits(&bent.into(), &round.into(), T).len(), 2);
    assert_eq!(hits(&round.into(), &bent.into(), T).len(), 2);
}

/// They cross at three degrees, so for a hundredth of a millimetre each lies within the tolerance of the other.
#[test]
fn a_crossing_at_a_small_angle_is_one_meeting_either_way_round() {
    let c = cubic([
        p(569.6077286353676, 724.5609550415463),
        p(785.5449993394257, 755.4673253356046),
        p(859.7313798216296, -667.3902950344113),
        p(77.17930906682808, -421.4379798007923),
    ]);
    let d = cubic([
        p(610.9914188817568, 673.2286067632164),
        p(971.3571598285757, 56.62929406995047),
        p(192.56753423360718, 945.1112155404098),
        p(-404.5940602365778, 0.0),
    ]);
    assert_eq!(hits(&c.into(), &d.into(), T).len(), 2);
    assert_eq!(hits(&d.into(), &c.into(), T).len(), 2);
}

#[test]
fn pieces_of_one_curve_run_together_as_far_as_both_go() {
    for whole in [
        ellipse(p(3.0, 4.0), Vec2::new(40.0, 30.0), 0.4, 1.0, 4.0),
        cubic([p(0.0, 0.0), p(10.0, 60.0), p(80.0, 50.0), p(90.0, -10.0)]),
    ] {
        let (first, _) = whole.split(0.7, T).unwrap();
        let (_, second) = whole.split(0.4, T).unwrap();
        for (one, two) in [(first, second), (first, second.reversed()), (first.reversed(), second)] {
            let found = hits(&one.into(), &two.into(), T);
            let [Hit::Overlap { at, t1, t2 }] = found[..] else { panic!("{found:?}") };
            assert!(at[0].distance(at[1]) > 1.0 && t1[0] < t1[1]);
            for k in 0..2 {
                assert!(one.at(t1[k]).distance(at[k]) < 1e-9 && two.at(t2[k]).distance(at[k]) < 1e-9);
            }
        }
        // End to end they only touch.
        let (a, b) = whole.split(0.5, T).unwrap();
        assert!(matches!(hits(&a.into(), &b.into(), T)[..], [Hit::Touch { t1: 1.0, t2: 0.0, .. }]));
    }
}

#[test]
fn an_ellipse_is_trimmed_and_grown_again() {
    let half: Curve = ellipse(p(0.0, 0.0), Vec2::new(50.0, 0.0), 0.6, 0.0, PI).into();
    let wall = seg(p(30.0, -100.0), p(30.0, 100.0));
    let trimmed = cut::trim(&half, p(48.0, 5.0), [wall], T).unwrap();
    let left = trimmed.after.unwrap();
    assert!(trimmed.before.is_none() && left.ends().unwrap().0.distance(p(30.0, 24.0)) < 1e-9);
    let grown = cut::extend(&left, End::Start, [seg(p(0.0, 0.0), p(100.0, 0.0))], T).unwrap();
    assert!(grown.ends().unwrap().0.distance(p(50.0, 0.0)) < 1e-9);
    // Past its own start it goes on below, as far as the wall there.
    let grown = cut::extend(&half, End::Start, [wall], T).unwrap();
    assert!(grown.ends().unwrap().0.distance(p(30.0, -24.0)) < 1e-9);
    let bent: Curve = cubic([p(0.0, 0.0), p(1.0, 5.0), p(9.0, 5.0), p(10.0, 0.0)]).into();
    assert_eq!(cut::extend(&bent, End::Finish, [seg(p(0.0, -5.0), p(20.0, -5.0))], T), Err(cut::Fault::NoEnd));
}

#[test]
fn a_face_under_an_ellipse_is_found_and_measured() {
    let mut curves = whole().curves().to_vec();
    curves.push(seg(p(-60.0, 0.0), p(60.0, 0.0)));
    let found = region::find(&curves, p(0.0, 10.0), T).unwrap();
    assert!((found.moments.area - PI * 50.0 * 30.0 / 2.0).abs() < 1e-8, "{}", found.moments.area);
    let question = region::ask(&curves, p(0.0, 10.0), T);
    assert_eq!(region::answer(&region::serve(&question), T), Some(Ok(found)));
}

#[test]
fn a_looped_cubic_has_its_loop_as_a_face() {
    let c = cubic([p(0.0, 0.0), p(20.0, 10.0), p(-10.0, 10.0), p(10.0, 0.0)]);
    let g = arrange(&[c.into()], T).unwrap();
    assert_eq!((g.faces.len(), g.edges.len()), (1, 4));
    let [s, t] = c.crossing().unwrap();
    let mid = 0.5 * (s + t);
    let halves = [[s, mid], [mid, t]].map(|[a, b]| c.piece([a, b], c.at(a), c.at(b)).cap().0);
    assert!((g.faces[0].area - (halves[0] + halves[1]).abs()).abs() < 1e-9);
}

#[test]
fn an_offset_of_an_ellipse_keeps_its_distance() {
    for d in [-20.0, 5.0, 12.0] {
        let made = offset::path(&whole(), d, Join::Round, T).unwrap();
        assert_eq!(made.len(), 1);
        for c in made[0].curves() {
            for k in 0..=10 {
                let q = c.at(f64::from(k) / 10.0);
                let near =
                    whole().curves().iter().map(|e| e.nearest(q).unwrap().1.distance(q)).fold(f64::MAX, f64::min);
                assert!((near - f64::abs(d)).abs() < 0.011, "{near} for {d}");
            }
        }
    }
}

/// The upper half of an ellipse of 50 and 30, and a line down from where it ends.
fn hood() -> Path {
    let way = Way::Ellipse { center: p(0.0, 0.0), long: Vec2::new(50.0, 0.0), ratio: 0.6, ccw: true };
    Path::new(p(50.0, 0.0), &[Span::Free { way, to: p(-50.0, 0.0) }, Span::Line { to: p(-50.0, -40.0) }], T).unwrap()
}

#[test]
fn a_corner_at_an_ellipse_is_cut_along_it_and_not_rounded() {
    let flat = Path::new(p(50.0, 0.0), &[hood().spans().next().unwrap(), Span::Line { to: p(0.0, 0.0) }], T).unwrap();
    let [oval, line] = [flat.curves()[0], flat.curves()[1]];
    let picks = [Pick { curve: oval, near: p(0.0, 30.0) }, Pick { curve: line, near: p(-10.0, 0.0) }];
    let made = chamfer(picks, [7.0, 5.0], T).unwrap();
    let kept = made.sides[0].kept.unwrap();
    assert!((kept.length() - (oval.length() - 7.0)).abs() < 1e-9 && made.sides[1].contact == p(-45.0, 0.0));
    assert_eq!(fillet(picks, 3.0, T), Err(corner::Fault::NoFillet));
}

#[test]
fn equal_parts_of_an_ellipse_are_equally_long() {
    let path = hood();
    let made = parts::cut(&path, &parts::even(&path, 5)[1..], T).unwrap();
    let total: f64 = path.curves().iter().map(Curve::length).sum();
    let mut long = 0.0;
    for piece in &made.pieces {
        long += piece.curve.length();
        let fifths = long / total * 5.0;
        let at_a_joint = piece.span == 0 && piece.till == 1.0;
        assert!(at_a_joint || (fifths - fifths.round()).abs() < 1e-9, "{fifths}");
    }
    assert!((long - total).abs() < 1e-9);
}

#[test]
fn an_end_that_is_pulled_takes_its_curve_along() {
    let by = Vec2::new(-10.0, 20.0);
    let moved = edge::pulled(&hood(), |q| q.x < 0.0, by, T).unwrap().unwrap();
    assert_eq!((moved.start(), moved.end()), (p(50.0, 0.0), p(-60.0, -20.0)));
    let Curve::Free(oval) = moved.curves()[0] else { panic!("it is an ellipse still") };
    assert!(oval.end() == p(-60.0, 20.0) && (oval.length() / hood().curves()[0].length() - 1.0).abs() < 0.2);
    let bend = Way::Cubic { a: p(0.0, 10.0), b: p(20.0, 10.0) };
    let path = Path::new(p(0.0, 0.0), &[Span::Free { way: bend, to: p(20.0, 0.0) }], T).unwrap();
    let moved = edge::pulled(&path, |q| q.x > 10.0, by, T).unwrap().unwrap();
    let way = Way::Cubic { a: p(0.0, 10.0), b: p(10.0, 30.0) };
    assert_eq!(moved.spans().collect::<Vec<_>>(), [Span::Free { way, to: p(10.0, 20.0) }]);
    // Its own edge does not move beside itself.
    assert!(edge::moved(&hood(), &[1.0, 0.0], T).is_err() && edge::moved(&hood(), &[0.0, 1.0], T).is_err());
}

#[test]
fn an_ellipse_offers_its_centre_its_axes_and_its_feet() {
    let half: Curve = ellipse(p(5.0, 5.0), Vec2::new(30.0, 40.0), 0.5, 0.1, 3.0).into();
    let locate = |on: On<()>| on.locate(|()| Some(&half), None, T);
    assert_eq!(locate(On::Centre { curve: () }), Some(p(5.0, 5.0)));
    assert!(locate(On::Quadrant { curve: (), quarter: 1 }).unwrap().distance(p(-15.0, 20.0)) < 1e-9);
    assert_eq!(locate(On::Quadrant { curve: (), quarter: 3 }), None);
    let from = p(-40.0, 90.0);
    let foot = locate(On::Perpendicular { curve: (), from, t: 0.5 }).unwrap();
    let t = half.point_on(foot, T).unwrap();
    assert!((foot - from).dot(half.tangent(t).vec()).abs() < 1e-7);
    let touch = locate(On::Tangent { curve: (), from, t: 0.5 }).unwrap();
    let t = half.point_on(touch, T).unwrap();
    assert!((touch - from).cross(half.tangent(t).vec()).abs() < 1e-7);
    let middle = locate(On::Middle { curve: () }).unwrap();
    assert!((half.between(0.0, half.point_on(middle, T).unwrap()) - half.length() / 2.0).abs() < 1e-7);
    assert!(Kinds::ALL.has(Kind::Quadrant));
}

proptest! {
    #[test]
    fn a_meeting_lies_on_both_and_none_is_missed(c in any_free(), other in any_other()) {
        let one = Curve::from(c);
        let found = hits(&one, &other, T);
        for hit in &found {
            let (q, t1, t2) = at(hit);
            prop_assert!(one.at(t1).distance(q) <= 1.1e-6 && other.at(t2).distance(q) <= 1.1e-6, "{hit:?}");
        }
        prop_assert!(found.windows(2).all(|w| w[0].t1() <= w[1].t1()));
        // A step of the walk that changes sides close to the other curve, away from its ends, has a hit in it.
        let steps = 500u32;
        let ts: Vec<f64> = (0..=steps).map(|k| f64::from(k) / f64::from(steps)).collect();
        for w in ts.windows(2) {
            let (a, b) = (c.at(w[0]), c.at(w[1]));
            let step = a.distance(b);
            let ends = other.ends().map_or(f64::MAX, |(s, e)| s.distance(a).min(e.distance(a)));
            let bend = (0..=4).map(|k| c.bend(w[0] + (w[1] - w[0]) * f64::from(k) / 4.0).abs()).fold(0.0, f64::max);
            let (s, e) = (side(&other, a), side(&other, b));
            // The side also changes where another place of the other curve comes nearest, also on a branch close by.
            let (from, to) = (other.nearest(a).unwrap().0, other.nearest(b).unwrap().0);
            let way = other.between(from, to).abs();
            let moved = if other.ends().is_none() { way.min(other.length() - way) } else { way };
            if s * e < 0.0 && s.abs() + e.abs() + moved <= 2.0 * step && ends > 4.0 * step && bend * step < 0.1 {
                let there = found.iter().any(|h| (w[0] - 1e-9..=w[1] + 1e-9).contains(&at(h).1));
                prop_assert!(there, "{} to {}: {s} and {e}, {found:?}", w[0], w[1]);
            }
        }
        // The other way round it is the same.
        prop_assert_eq!(hits(&other, &one, T).len(), found.len());
    }

    #[test]
    fn a_piece_is_found_on_its_whole(c in any_free(), s in 0.05..0.45f64, e in 0.55..0.95f64) {
        let new = c.piece([s, e], c.at(s), c.at(e));
        let (from, till) = parts::stretch(&c.into(), &new.into(), T).unwrap();
        prop_assert!(c.at(from).distance(c.at(s)) < 1e-5 && c.at(till).distance(c.at(e)) < 1e-5);
    }

    /// Only the lengths that can be nearest are searched, and the answer is that of a search of all, to the bit.
    #[test]
    fn the_nearest_place_is_that_of_a_search_of_the_whole(c in any_free(), q in any_point()) {
        let feet = c.square_from(q).into_iter().chain([1.0]).map(|t| (t, c.at(t)));
        let all = feet.fold((0.0, c.start()), |best, foot| if foot.1.distance(q) < best.1.distance(q) { foot } else { best });
        prop_assert_eq!(c.nearest(q), all);
    }

    #[test]
    fn it_moves_with_the_page(c in any_free(), by in any_point(), turn in 0.0..TAU, t in 0.0..1.0f64) {
        let motion = Motion::similar(cos(turn) * 2.0, sin(turn) * 2.0, by.to_vec()).unwrap();
        let moved = motion.curve(&c.into(), Tol::new(1e-5).unwrap()).unwrap();
        prop_assert!(moved.at(t).distance(motion.point(c.at(t))) < 1e-7);
        prop_assert!((moved.length() - 2.0 * c.length()).abs() < 1e-6 * c.length());
    }
}

/// A curve that goes in through one branch of a narrow loop and out through the other is on the same side before and after:
/// both meetings are found, whichever of the two is searched.
#[test]
fn a_narrow_loop_is_met_going_in_and_out() {
    let bend = cubic([p(882.8703, -219.9446), p(-556.6045, 788.3946), p(-857.642, 787.6863), p(0.0, 417.9861)]);
    let round = ellipse(p(454.6386, 413.7594), Vec2::new(-772.3708, 0.0), 0.781791, -2.937422, -4.453908);
    let bow = cubic([p(0.0, 0.0), p(-993.6573, -253.9275), p(0.0, 786.6597), p(0.0, -260.8674)]);
    let hook = cubic([p(757.1043, -364.406), p(0.0, 127.3596), p(-413.8448, 79.6614), p(434.0336, -290.8145)]);
    for (one, other, times) in [(bend, round, 3), (bow, hook, 4)] {
        let (one, other) = (Curve::from(one), Curve::from(other));
        assert_eq!([hits(&one, &other, T).len(), hits(&other, &one, T).len()], [times, times]);
    }
}

/// Two curves that touch, come close to it or run beside each other are searched at once: a touch once took a minute.
#[test]
fn curves_that_touch_are_met_at_once() {
    let round = |x: f64, y: f64, a: f64, b: f64| {
        [0.0, PI].map(|from| Curve::from(ellipse(p(x, y), Vec2::new(a, 0.0), b / a, from, PI)))
    };
    let met = |a: &[Curve; 2], b: &[Curve; 2]| {
        let began = std::time::Instant::now();
        let mut at: Vec<Point2> = Vec::new();
        for hit in a.iter().flat_map(|a| b.iter().flat_map(|b| hits(a, b, T))) {
            let (Hit::Cross { at: q, .. } | Hit::Touch { at: q, .. }) = hit else { panic!("{hit:?}") };
            if at.iter().all(|p| p.distance(q) > 0.1) {
                at.push(q);
            }
        }
        // 0.3 s at most on a quiet desk; the search this replaced took a minute.
        assert!(began.elapsed().as_secs() < 5, "{:?} for {a:?} and {b:?}", began.elapsed());
        at
    };
    // Side by side, and one inside the other: the drawings it was found on.
    let (tall, small) = (round(2900.0, 0.0, 2100.0, 5200.0), round(0.0, 0.0, 800.0, 500.0));
    let (long, short) = (round(4300.0, 0.0, 3500.0, 500.0), round(1900.0, 0.0, 1100.0, 500.0));
    for (a, b, many) in [(&tall, &small, 1), (&long, &short, 3)] {
        for at in [met(a, b), met(b, a)] {
            assert!(at.len() == many && at.iter().any(|q| q.distance(p(800.0, 0.0)) < 1e-6), "{at:?}");
        }
    }
    // As near to a touch as can be told, away from the ends of the halves too.
    for k in 0..14 {
        for side in [-1.0, 1.0] {
            let gap = T.mm() * (1.0 + side * 10f64.powi(-k));
            let above = round(0.0, 700.0 + gap, 300.0, 200.0);
            let at = met(&small, &above);
            let back = met(&above, &small);
            // Past a millionth of the tolerance the places themselves are rounded: then only the time counts.
            if k <= 6 {
                assert!(at.len() == usize::from(side < 0.0), "a gap of {gap}: {at:?}");
                assert_eq!(back.len(), at.len());
            }
        }
    }
    // The circle that hugs the tip of an ellipse closest, and an ellipse just out of another's reach.
    let tip = 500.0 * 500.0 / 800.0;
    met(&small, &round(800.0 - tip, 0.0, tip, tip));
    for out in [1.001, 1.1, 3.0].map(|k| k * T.mm()) {
        let round = met(&small, &round(0.0, 0.0, 800.0 + out, 500.0 + out));
        assert!(round.is_empty() || out < 1.1 * T.mm(), "{out} out: {round:?}");
    }
}
