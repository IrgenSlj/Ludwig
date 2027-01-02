//! Outlines turned about a line: what they measure, how far they reach, what made each face, and what is refused.

use crate::rig::{Round, arc, circle, prism, rect, straight};
use ludwig_kernel::{Body, Counts, Drawing, Fault, Fineness, Join, Source, Sweep, Unturned, join, sweep, turn};
use ludwig_math::area::{Moments, Span, loop_moments};
use ludwig_math::tol::Tol;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point2, Point3, Vec3};
use proptest::prelude::*;
use std::f64::consts::PI;

const T: Tol = Tol::RESOLUTION;

pub fn ring(r: &Round) -> Vec<(Point2, Span)> {
    r.iter().map(|((x, y), s)| (Point2::new(*x, *y), *s)).collect()
}

/// The rings turned about the drawing's y axis, on a drawing that lies in the ground plane.
pub fn about_y(rings: &[Round], angle: Option<f64>) -> Result<Sweep, Unturned> {
    let rings: Vec<_> = rings.iter().map(ring).collect();
    let frame = Frame::new(Point3::ORIGIN, Dir3::Z, Some(Dir3::X));
    turn(&rings, &frame, [Point2::ORIGIN, Point2::new(0.0, 1.0)], angle, T)
}

fn close(a: f64, b: f64, within: f64) {
    assert!((a - b).abs() <= within * b.abs().max(1.0), "{a} for {b}");
}

/// Half a disc on the axis, its middle at height `y`.
pub fn half(r: f64, y: f64) -> Round {
    vec![((0.0, y - r), arc(0.0, y, true)), ((0.0, y + r), Span::Line)]
}

/// Both its corners lie on the axis, so only its bow says on which side of that it is.
#[test]
fn half_a_disc_is_a_ball_on_either_side_of_a_line_that_runs_either_way() {
    let left = vec![((0.0, 7.0), arc(0.0, 2.0, true)), ((0.0, -3.0), Span::Line)];
    for (side, rings) in [("right", half(5.0, 2.0)), ("left", left)] {
        for to in [1.0, -1.0] {
            let frame = Frame::new(Point3::ORIGIN, Dir3::Z, Some(Dir3::X));
            let made = turn(&[ring(&rings)], &frame, [Point2::ORIGIN, Point2::new(0.0, to)], None, T);
            let ball = made.unwrap_or_else(|why| panic!("{side}, {to}: {why}")).body;
            close(ball.measures().volume, 500.0 * PI / 3.0, 1e-14);
        }
    }
}

#[test]
fn a_ball_a_cone_and_a_ring_measure_by_their_formulas() {
    let ball = about_y(&[half(5.0, 2.0)], None).unwrap().body;
    assert_eq!(ball.counts(), Counts { vertices: 2, edges: 2, faces: 2, holes: 0, shells: 1 });
    let m = ball.measures();
    close(m.volume, 500.0 * PI / 3.0, 1e-14);
    close(m.area, 100.0 * PI, 1e-14);
    assert!(m.centroid.distance(Point3::new(0.0, 2.0, 0.0)) < 1e-14, "{:?}", m.centroid);
    let b = ball.bounds();
    assert!(
        b.min.distance(Point3::new(-5.0, -3.0, -5.0)) < 1e-14 && b.max.distance(Point3::new(5.0, 7.0, 5.0)) < 1e-14
    );

    let cone = about_y(&[straight(&vec![(0.0, 0.0), (3.0, 0.0), (0.0, 4.0)])], None).unwrap().body;
    assert_eq!(cone.counts(), Counts { vertices: 3, edges: 4, faces: 3, holes: 0, shells: 1 });
    let m = cone.measures();
    close(m.volume, 12.0 * PI, 1e-14);
    close(m.area, 24.0 * PI, 1e-14);
    assert!(m.centroid.distance(Point3::new(0.0, 1.0, 0.0)) < 1e-14);

    // A ring of round section, and one with a round way through all along.
    let torus = about_y(&[circle(10.0, 1.0, 3.0)], None).unwrap().body;
    assert_eq!((torus.genus(), torus.counts().shells), (1, 1));
    close(torus.measures().volume, 180.0 * PI * PI, 1e-14);
    close(torus.measures().area, 120.0 * PI * PI, 1e-14);
    let b = torus.bounds();
    assert!(
        b.min.distance(Point3::new(-13.0, -2.0, -13.0)) < 1e-13 && b.max.distance(Point3::new(13.0, 4.0, 13.0)) < 1e-13
    );
    let tube = about_y(&[circle(10.0, 1.0, 3.0), circle(10.5, 1.0, 1.0)], None).unwrap().body;
    assert_eq!(tube.counts().shells, 2);
    close(tube.measures().volume, (180.0 - 21.0) * PI * PI, 1e-14);
}

#[test]
fn a_part_of_a_turn_has_two_flat_ends() {
    // A quarter of a ball: two half discs that meet on the axis, and one round face.
    let quarter = about_y(&[half(6.0, 0.0)], Some(0.5 * PI)).unwrap();
    assert_eq!(quarter.body.counts(), Counts { vertices: 2, edges: 3, faces: 3, holes: 0, shells: 1 });
    let m = quarter.body.measures();
    close(m.volume, 72.0 * PI, 1e-14);
    close(m.area, 36.0 * PI + 36.0 * PI, 1e-14);
    // Turned from x towards −z, right-handed about y: the middle of a quarter lies 3r/8 along both.
    assert!(m.centroid.distance(Point3::new(2.25, 0.0, -2.25)) < 1e-14, "{:?}", m.centroid);
    assert_eq!(quarter.sources, [Source::Side { ring: 0, span: 0 }, Source::Start, Source::End]);
    // Three quarters and a half; the ends of a half lie in one plane.
    for (angle, share) in [(1.5 * PI, 0.75), (PI, 0.5)] {
        let part = about_y(&[circle(10.0, 0.0, 3.0)], Some(angle)).unwrap().body;
        assert_eq!((part.genus(), part.counts().faces), (0, 4));
        close(part.measures().volume, share * 180.0 * PI * PI, 1e-14);
        close(part.measures().area, share * 120.0 * PI * PI + 18.0 * PI, 1e-14);
    }
}

#[test]
fn every_face_says_what_it_was_turned_from() {
    // A baluster's foot: a flat, an upright, a slant, a hollow and a top, with the axis as its last side.
    let foot: Round = vec![
        ((0.0, 0.0), Span::Line),
        ((60.0, 0.0), Span::Line),
        ((60.0, 20.0), Span::Line),
        ((50.0, 30.0), arc(50.0, 50.0, false)),
        ((30.0, 50.0), Span::Line),
        ((0.0, 50.0), Span::Line),
    ];
    let made = about_y(std::slice::from_ref(&foot), None).unwrap();
    let mut sources = made.sources.clone();
    ludwig_math::sorted::sort_by(&mut sources, |a, b| a.cmp(b));
    let side = |span| Source::Side { ring: 0, span };
    let back = |span| Source::Back { ring: 0, span };
    assert_eq!(sources, [side(0), side(1), side(2), side(3), side(4), back(1), back(2), back(3)]);
    let area = |s: Source| made.body.face_area(made.sources.iter().position(|x| *x == s).unwrap()).unwrap();
    close(area(side(0)), 3600.0 * PI, 1e-14);
    close(area(side(1)) + area(back(1)), 2400.0 * PI, 1e-14);
    close(area(side(2)), PI * 110.0 * 200.0f64.sqrt() * 0.5, 1e-14);
    // The hollow: a quarter circle of radius 20 whose middle line lies 50 − 40/π from the axis.
    close(area(back(3)), PI * (50.0 - 40.0 / PI) * 10.0 * PI, 1e-14);
    // The same outline listed the other way round, or lying to the left of the axis, is the same solid.
    let volume = made.body.measures().volume;
    let mirrored: Round = foot
        .iter()
        .map(|((x, y), s)| {
            let s = if let Span::Arc { center, ccw } = s { arc(-center.x, center.y, !ccw) } else { *s };
            ((-x, *y), s)
        })
        .collect();
    close(about_y(&[mirrored], None).unwrap().body.measures().volume, volume, 1e-14);
}

#[test]
fn what_would_touch_itself_on_the_axis_is_refused() {
    let faults = |r: Result<Sweep, Unturned>| r.unwrap_err();
    let far = straight(&rect(-2.0, 0.0, 3.0, 4.0));
    assert_eq!(faults(about_y(&[far], None)), Unturned::Crosses { ring: 0, span: 0 });
    // A circle that touches the axis in the middle of an arc, and one that bulges over it.
    let touching: Round = vec![((3.0, -3.0), arc(3.0, 0.0, false)), ((3.0, 3.0), Span::Line)];
    assert_eq!(faults(about_y(&[touching], None)), Unturned::Touches { ring: 0, span: 0 });
    let over: Round = vec![((3.0, -4.0), arc(3.0, 0.0, false)), ((3.0, 4.0), Span::Line)];
    assert_eq!(faults(about_y(&[over], None)), Unturned::Crosses { ring: 0, span: 0 });
    // Two cones tip to tip.
    let tips = straight(&vec![(0.0, 0.0), (3.0, -2.0), (3.0, 2.0)]);
    let Unturned::Unsound(why) = faults(about_y(&[tips], None)) else { panic!("refused for its shape") };
    assert!(matches!(why[..], [Fault::Pinched { fans: 2, .. }]), "{why:?}");
    assert_eq!(faults(about_y(&[straight(&rect(1.0, 0.0, 2.0, 1.0))], Some(7.0))), Unturned::Angle);
    let line = [Point2::ORIGIN; 2];
    let frame = Frame::new(Point3::ORIGIN, Dir3::Z, None);
    assert_eq!(turn(&[ring(&circle(5.0, 0.0, 1.0))], &frame, line, None, T).unwrap_err(), Unturned::Axis);
    // A ring that crosses itself, by the parts that meet.
    let bow = straight(&vec![(1.0, 0.0), (3.0, 2.0), (3.0, 0.0), (1.0, 2.0)]);
    assert!(matches!(faults(about_y(&[bow], None)), Unturned::Unsound(_)));
}

#[test]
fn a_ball_is_cut_out_of_a_box_and_out_of_its_side() {
    let block = Body::new(prism(&rect(-10.0, -10.0, 10.0, 10.0), &[], -10.0, 20.0)).unwrap();
    let ball = about_y(&[half(5.0, 0.0)], None).unwrap().body;
    let hollow = join(&block, &ball, Join::Cut).unwrap().body;
    assert_eq!(hollow.counts().shells, 2);
    close(hollow.measures().volume, 8000.0 - 500.0 * PI / 3.0, 1e-14);
    assert_eq!(
        [0.0, 4.9, 5.1].map(|x| hollow.contains(Point3::new(x, 0.1, 0.2))),
        [Some(false), Some(false), Some(true)]
    );
    let aside = ball.placed(&Transform::translation(Vec3::new(8.0, 0.0, 0.0))).unwrap();
    let bitten = join(&block, &aside, Join::Cut).unwrap().body;
    // All but a cap 3 high.
    close(bitten.measures().volume, 8000.0 - 500.0 * PI / 3.0 + PI * 9.0 * 12.0 / 3.0, 1e-13);
}

/// A closed outline on the right of the axis, from pairs of a radius and a step up, its corners joined by lines or arcs.
pub fn outline() -> impl Strategy<Value = Round> {
    let step = (5.0..200.0f64, 1.0..50.0f64, 0usize..3);
    (proptest::collection::vec(step, 2..8), any::<bool>()).prop_map(|(steps, solid)| {
        let mut all: Round = vec![];
        let mut y = 0.0;
        if solid {
            all.push(((0.0, 0.0), Span::Line));
        }
        for (i, (r, up, how)) in steps.iter().enumerate() {
            let next = steps.get(i + 1);
            // Shallow arcs, either way: their middle far out on the line square to the chord.
            let span = match (how, next) {
                (1 | 2, Some((q, ..))) => {
                    let (dx, dy) = (q - r, *up);
                    let side = if *how == 1 { 4.0 } else { -4.0 };
                    let middle = (0.5 * (r + q) - side * dy, y + 0.5 * dy + side * dx);
                    // Too near the axis or its neighbours is for the refusals.
                    if dx.abs() < 2.0 * dy { arc(middle.0, middle.1, *how == 1) } else { Span::Line }
                }
                _ => Span::Line,
            };
            all.push(((*r, y), span));
            y += up;
        }
        let top = y - steps[steps.len() - 1].1;
        if solid {
            all.push(((0.0, top), Span::Line));
        } else {
            all.push(((2.0, top), Span::Line));
            all.push(((2.0, 0.0), Span::Line));
        }
        all
    })
}

/// Pappus: the area times the way its middle goes; for part of a turn the ends' area on top.
pub fn moments(r: &Round) -> Moments {
    let (p, s): (Vec<Point2>, Vec<Span>) = ring(r).into_iter().unzip();
    loop_moments(&p, &s, T).unwrap()
}

/// The volume its triangles go round: every side of one has another on it, and all look the way their face does.
pub fn closed(drawn: &Drawing) -> f64 {
    let mut volume = 0.0;
    let mut open = std::collections::BTreeMap::new();
    let key = |p: Point3| [p.x, p.y, p.z].map(|x| (x * 1e5).round() as i64);
    for f in &drawn.faces {
        for t in &f.triangles {
            let [a, b, c] = t.map(|i| f.points[i]);
            volume += a.to_vec().dot(b.to_vec().cross(c.to_vec())) / 6.0;
            let front = (b - a).cross(c - a);
            // One between points on a straight side has no size, and may look anywhere.
            let looks = t.iter().all(|i| front.dot(f.normals[*i].vec()) > 0.0) || front.length() < 1e-6;
            assert!(looks, "a triangle looks the way its face does");
            for (a, b) in [(a, b), (b, c), (c, a)].map(|(a, b)| (key(a), key(b))) {
                *open.entry((a.min(b), a.max(b))).or_insert(0) += if a < b { 1 } else { -1 };
            }
        }
    }
    assert!(open.values().all(|n| *n == 0), "every side has another triangle on it");
    volume
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn any_outline_turned_measures_as_its_middle_goes_round(r in outline(), angle in 0.1..6.2f64, whole in any::<bool>()) {
        let m = moments(&r);
        let (area, out) = (m.area.abs(), m.centroid().unwrap().x);
        let way = if whole { 2.0 * PI } else { angle };
        let made = about_y(&[r], (!whole).then_some(angle));
        let body = made.unwrap().body;
        let volume = body.measures().volume;
        prop_assert!((volume - area * out * way).abs() <= 1e-12 * volume, "{volume} for {}", area * out * way);
        // Turned and moved 8 km off it holds as much, and a mirror does not turn it inside out.
        let away = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(1.0, 2.0, 3.0)).unwrap(), 40.0)
            .then(&Transform::translation(Vec3::new(8e6, -8e6, 100.0)));
        for t in [away, Transform::mirror(Point3::ORIGIN, Dir3::X)] {
            let there = body.placed(&t).unwrap().measures().volume;
            prop_assert!((there - volume).abs() <= 1e-7 * volume, "{there} for {volume}");
        }
    }
}

/// Corners at random on the right of the axis, some of its sides bent: most of them cross themselves.
fn scribble() -> impl Strategy<Value = Round> {
    let corner = (1u8..12, 0u8..12, 0u8..4);
    proptest::collection::vec(corner, 3..7).prop_map(|all| {
        let at = |i: usize| (f64::from(all[i].0) * 10.0, f64::from(all[i].1) * 10.0);
        let side = |i: usize| {
            let ((x, y), (u, v)) = (at(i), at((i + 1) % all.len()));
            let bend = [0.0, 0.0, 1.5, -1.5][usize::from(all[i].2)];
            let middle = (0.5 * (x + u) - bend * (v - y), 0.5 * (y + v) + bend * (u - x));
            (at(i), if bend == 0.0 || (x, y) == (u, v) { Span::Line } else { arc(middle.0, middle.1, bend > 0.0) })
        };
        (0..all.len()).map(side).collect()
    })
}

proptest! {
    #![proptest_config(ProptestConfig { max_global_rejects: 20_000, ..ProptestConfig::with_cases(3000) })]

    /// The prism on the same outline is checked by rules of its own, with an outline that stays clear of the axis.
    #[test]
    fn an_outline_turns_exactly_when_it_sweeps(r in scribble(), hole in scribble(), holed in any::<bool>(), angle in 0.1..6.2f64) {
        let small: Round = hole.iter().map(|((x, y), s)| {
            let by = |p: f64| 40.0 + 0.1 * p;
            let s = if let Span::Arc { center, ccw } = s { arc(by(center.x), by(center.y), *ccw) } else { *s };
            ((by(*x), by(*y)), s)
        }).collect();
        let rings = if holed { vec![r, small] } else { vec![r] };
        let clear = |r: &Round| {
            let (p, s): (Vec<Point2>, Vec<Span>) = ring(r).into_iter().unzip();
            ludwig_math::area::loop_extent(&p, &s, -ludwig_math::vec::Dir2::X).is_some_and(|(_, near)| near < -0.5)
        };
        prop_assume!(rings.iter().all(clear));
        let flat: Vec<_> = rings.iter().map(ring).collect();
        let swept = sweep(&flat, &Frame::new(Point3::ORIGIN, Dir3::Z, Some(Dir3::X)), 10.0, T);
        for angle in [None, Some(angle)] {
            let turned = about_y(&rings, angle);
            prop_assert_eq!(turned.is_ok(), swept.is_ok(), "{:?} but {:?}", turned.err(), swept.as_ref().err());
        }
    }

    #[test]
    fn a_point_is_inside_as_it_is_in_the_outline(r in outline(), x in 0.0..210.0f64, y in -5.0..200.0f64, at in 0.0..6.25f64, angle in 0.1..6.2f64) {
        let flat = sweep(&[ring(&r)], &Frame::new(Point3::ORIGIN, Dir3::Z, Some(Dir3::X)), 10.0, T).unwrap().body;
        let within = flat.contains(Point3::new(x, y, 5.0));
        prop_assume!(within.is_some());
        let p = Point3::new(x * at.cos(), y, -x * at.sin());
        for (angle, there) in [(None, true), (Some(angle), at < angle)] {
            prop_assume!((at - angle.unwrap_or(9.0)).abs() * x > 1e-3 && at * x > 1e-3);
            let found = about_y(std::slice::from_ref(&r), angle).unwrap().body.contains(p);
            prop_assert_eq!(found, within.map(|w| w && there), "{:?}", angle);
        }
    }

    #[test]
    fn a_turned_body_is_drawn_closed_and_near(r in outline(), angle in 0.1..6.2f64, whole in any::<bool>(), bow in 0.02..5.0f64) {
        let body = about_y(&[r], (!whole).then_some(angle)).unwrap().body;
        let drawn = body.draw(Fineness { bow, turn: 0.5 }).unwrap();
        let volume = closed(&drawn);
        let m = body.measures();
        prop_assert!((volume - m.volume).abs() <= 2.0 * bow * m.area, "{volume} for {}", m.volume);
    }
}

/// Two sides of this outline are parallel, but for a rounding once they are turned: where they would pass each other was
/// noise, and they were said to meet. Found by `an_outline_turns_exactly_when_it_sweeps`.
#[test]
fn an_outline_with_parallel_sides_turns() {
    let r = straight(&vec![(60.0, 60.0), (20.0, 100.0), (10.0, 60.0), (50.0, 20.0)]);
    let (m, angle) = (moments(&r), 3.4890806088919737);
    let body = about_y(&[r], Some(angle)).unwrap().body;
    close(body.measures().volume, m.area.abs() * m.centroid().unwrap().x * angle, 1e-13);
}

/// The edges of this ring are nearer than their chords bow, and get one part more or less: drawn as coarsely as asked, a
/// triangle looked the wrong way. Found by the case above, about once in 57,000 shapes.
#[test]
fn a_shallow_ring_is_drawn_finer_where_its_chords_would_cross() {
    let r = vec![
        ((167.30719316348976, 0.0), Span::Line),
        ((165.75801038850176, 1.0), Span::Line),
        ((2.0, 1.0), Span::Line),
        ((2.0, 0.0), Span::Line),
    ];
    let body = about_y(&[r], Some(2.960899054062883)).unwrap().body;
    let drawn = body.draw(Fineness { bow: 3.693843723263473, turn: 0.5 }).unwrap();
    for f in &drawn.faces {
        for t in &f.triangles {
            let [a, b, c] = t.map(|i| f.points[i]);
            let front = (b - a).cross(c - a);
            assert!(t.iter().all(|i| front.dot(f.normals[*i].vec()) > 0.0), "{a:?} {b:?} {c:?}");
        }
    }
}

/// A ring a hair from a ball, and a cone a hair from flat or from upright: a ray must not take their far side for a graze.
#[test]
fn a_point_is_told_inside_a_shape_a_hair_from_a_simpler_one() {
    for k in 1..12 {
        let by = 10f64.powi(-k);
        for by in [by, -by] {
            let nearly = [
                vec![
                    ((0.0, 0.0), Span::Line),
                    ((50.0, by), Span::Line),
                    ((50.0, 40.0), Span::Line),
                    ((0.0, 40.0), Span::Line),
                ],
                vec![
                    ((0.0, 0.0), Span::Line),
                    ((50.0, 0.0), Span::Line),
                    ((50.0 + by, 40.0), Span::Line),
                    ((0.0, 40.0), Span::Line),
                ],
                vec![
                    ((0.0, 0.0), Span::Line),
                    ((50.0, 0.0), arc(by, 0.0, true)),
                    ((by, 50.0 - by), Span::Line),
                    ((0.0, 50.0 - by), Span::Line),
                ],
            ];
            for r in &nearly[usize::from(by < 0.0)..if by < 0.0 { 2 } else { 3 }] {
                let body = about_y(std::slice::from_ref(r), None).unwrap().body;
                for i in 0..60 {
                    let (x, y, at) = (f64::from(i), f64::from(i * 7 % 60) - 5.5, f64::from(i));
                    let inside =
                        x < 49.0 && y > 0.2 && if r[1].1 == Span::Line { y < 39.0 } else { x * x + y * y < 2490.0 };
                    if inside || x > 51.0 || !(-0.2..=50.5).contains(&y) {
                        let found = body.contains(Point3::new(x * at.cos(), y, x * at.sin()));
                        assert_eq!(found, Some(inside), "{by}: {x} {y} in {r:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn a_giant_ball_is_drawn_coarser_and_measured_exactly() {
    let drawn = |radius: f64| {
        let ball = about_y(&[half(radius, 0.0)], None).unwrap().body;
        let fine = Fineness { bow: 0.05, turn: 0.25 };
        let eased = ball.eased(fine);
        let volume = 4.0 / 3.0 * std::f64::consts::PI * radius.powi(3);
        assert!((ball.measures().volume / volume - 1.0).abs() < 1e-9);
        let count: usize = ball.draw(eased).unwrap().faces.iter().map(|f| f.triangles.len()).sum();
        (count, eased == fine)
    };
    assert!(drawn(5.0).1 && drawn(3_500.0).1);
    // 1 km: 100 million triangles as asked.
    let (count, as_asked) = drawn(1e6);
    assert!(!as_asked && (250_000..1_100_000).contains(&count), "{count}");
}

/// A ball is as round to the eye at any size, and no heavier for it; what is small, or bends one way alone, is drawn as finely as asked.
#[test]
fn a_ball_is_looked_at_with_a_few_thousand_triangles() {
    let fine = Fineness { bow: 0.05, turn: 0.25 };
    for radius in [60.0, 2_200.0, 1e6] {
        let ball = about_y(&[half(radius, 0.0)], None).unwrap().body;
        let eased = ball.looked_at(fine);
        let count: usize = ball.draw(eased).unwrap().faces.iter().map(|f| f.triangles.len()).sum();
        assert!((1_000..9_000).contains(&count), "{radius}: {count}");
        assert!(eased.bow <= fine.bow.max(radius / 1_500.0) + 1e-9, "{radius}: {eased:?}");
    }
    let small = about_y(&[half(5.0, 0.0)], None).unwrap().body;
    assert_eq!(small.looked_at(fine), fine);
}
