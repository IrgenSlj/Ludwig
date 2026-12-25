//! Outlines carried along a flat path: what they measure in corners and bends, what made each face, and what is refused.

use crate::rig::{Round, arc, circle, rect, straight};
use crate::round_cuts::closed_but;
use crate::turns::ring;
use ludwig_kernel::{Fault, Fineness, Join, Source, Sweep, Uncarried, along, join, sweep, turn};
use ludwig_math::area::Span;
use ludwig_math::tol::Tol;
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir3, Point2, Point3};
use std::f64::consts::PI;

const T: Tol = Tol::RESOLUTION;

fn ground() -> Frame {
    Frame::new(Point3::ORIGIN, Dir3::Z, Some(Dir3::X))
}

fn carried(rings: &[Round], path: &Round, end: Option<(f64, f64)>) -> Result<Sweep, Uncarried> {
    let rings: Vec<_> = rings.iter().map(ring).collect();
    along(&rings, &ring(path), end.map(|(x, y)| Point2::new(x, y)), &ground(), T)
}

fn made(rings: &[Round], path: &Round, end: Option<(f64, f64)>) -> Sweep {
    carried(rings, path, end).unwrap_or_else(|e| panic!("{e}"))
}

fn close(a: f64, b: f64, within: f64) {
    assert!((a - b).abs() <= within * b.abs().max(1.0), "{a} for {b}");
}

/// Out along x, a quarter to the left round a middle at (1000, 200), then up along y.
fn bend() -> Round {
    vec![((0.0, 0.0), Span::Line), ((1000.0, 0.0), arc(1000.0, 200.0, true)), ((1200.0, 200.0), Span::Line)]
}

#[test]
fn a_line_draws_a_region_out_with_its_right_side_to_the_right() {
    let block = made(&[straight(&rect(10.0, 5.0, 40.0, 25.0))], &straight(&vec![(0.0, 0.0)]), Some((0.0, 100.0)));
    let b = block.body.bounds();
    assert!(
        b.min.distance(Point3::new(10.0, 0.0, 5.0)) < 1e-12 && b.max.distance(Point3::new(40.0, 100.0, 25.0)) < 1e-12
    );
    close(block.body.measures().volume, 60_000.0, 1e-14);
    assert!(block.sources.contains(&Source::Start) && block.sources.contains(&Source::End));
}

#[test]
fn a_frame_round_a_rectangle_is_mitred_and_has_one_top() {
    // An outline round 2,000 × 1,000, by a region that lies 100 to its right: outside, as it goes round to the left.
    let path = straight(&rect(0.0, 0.0, 2000.0, 1000.0));
    let frame = made(&[straight(&rect(0.0, 0.0, 100.0, 50.0))], &path, None);
    let c = frame.body.counts();
    assert_eq!((c.vertices, c.edges, c.faces, frame.body.genus()), (16, 24, 10, 1));
    close(frame.body.measures().volume, (2200.0 * 1200.0 - 2000.0 * 1000.0) * 50.0, 1e-14);
    // The way round that is listed first makes no difference but for the side: to the right is then inside.
    let mut back = path.clone();
    back.reverse();
    let inside = made(&[straight(&rect(0.0, 0.0, 100.0, 50.0))], &back, None);
    close(inside.body.measures().volume, (2000.0 * 1000.0 - 1800.0 * 800.0) * 50.0, 1e-14);
    // Level sides are one face, the upright ones one for each piece.
    let of = |s: Source| frame.sources.iter().filter(|x| **x == s).count();
    assert_eq!((of(Source::Side { ring: 0, span: 0 }), of(Source::Side { ring: 0, span: 2 })), (1, 1));
    assert!((0..4).all(|piece| of(Source::Along { ring: 0, span: 1, piece }) == 1));
    // A point half way along a side changes nothing.
    let mut more = path.clone();
    more.insert(1, ((700.0, 0.0), Span::Line));
    let same = made(&[straight(&rect(0.0, 0.0, 100.0, 50.0))], &more, None);
    assert_eq!(same.body.counts(), c);
    // Nor does it when the path starts there.
    more.rotate_left(1);
    assert_eq!(made(&[straight(&rect(0.0, 0.0, 100.0, 50.0))], &more, None).body.counts(), c);
}

#[test]
fn a_round_rail_goes_round_bends_and_corners() {
    let rail = circle(0.0, 900.0, 20.0);
    let area = 400.0 * PI;
    // Its volume is its area times the way its middle goes, in a bend and in a corner.
    let bent = made(std::slice::from_ref(&rail), &bend(), Some((1200.0, 900.0)));
    close(bent.body.measures().volume, area * (1000.0 + 100.0 * PI + 700.0), 1e-13);
    close(bent.body.measures().area, 40.0 * PI * (1700.0 + 100.0 * PI) + 2.0 * area, 1e-13);
    let corner = made(std::slice::from_ref(&rail), &straight(&vec![(0.0, 0.0), (1000.0, 0.0)]), Some((1300.0, 700.0)));
    close(corner.body.measures().volume, area * (1000.0 + 300.0f64.hypot(700.0)), 1e-12);
    // A pipe, the same less its hole.
    let pipe = made(&[rail.clone(), circle(0.0, 900.0, 15.0)], &bend(), Some((1200.0, 900.0)));
    close(pipe.body.measures().volume, 175.0 * PI * (1700.0 + 100.0 * PI), 1e-12);
    // To the left and to the right in turn, as an S.
    let s: Round = vec![((0.0, 0.0), arc(0.0, 100.0, true)), ((100.0, 100.0), arc(200.0, 100.0, false))];
    let s = made(std::slice::from_ref(&rail), &s, Some((200.0, 200.0)));
    close(s.body.measures().volume, area * 100.0 * PI, 1e-13);
}

#[test]
fn a_slanting_profile_is_a_plane_and_a_cone_by_turns() {
    // A gutter's side leans out: 30 wide below and 60 above, all to the right of the path.
    let lean: Round = straight(&vec![(0.0, 0.0), (30.0, 0.0), (60.0, 40.0), (0.0, 40.0)]);
    let one = made(std::slice::from_ref(&lean), &bend(), Some((1200.0, 900.0)));
    let (area, middle) = (1800.0, (30.0 * 40.0 * 15.0 + 600.0 * 40.0) / 1800.0);
    close(one.body.measures().volume, area * (1700.0 + (200.0 + middle) * 0.5 * PI), 1e-13);
    // The other way round the bend it lies inside.
    let back: Round =
        vec![((1200.0, 900.0), Span::Line), ((1200.0, 200.0), arc(1000.0, 200.0, false)), ((1000.0, 0.0), Span::Line)];
    let inside = made(std::slice::from_ref(&lean), &back, Some((0.0, 0.0)));
    close(inside.body.measures().volume, area * (1700.0 + (200.0 - middle) * 0.5 * PI), 1e-13);
}

#[test]
fn round_a_whole_circle_it_is_the_turned_ring() {
    let path = circle(0.0, 0.0, 500.0);
    for region in [circle(20.0, 100.0, 30.0), straight(&vec![(-20.0, 0.0), (20.0, 0.0), (0.0, 30.0)])] {
        let one = made(std::slice::from_ref(&region), &path, None);
        let moved: Round = region
            .iter()
            .map(|((x, y), s)| {
                let s = if let Span::Arc { center, ccw } = s { arc(center.x + 500.0, center.y, *ccw) } else { *s };
                ((x + 500.0, *y), s)
            })
            .collect();
        let up = [Point2::ORIGIN, Point2::new(0.0, 1.0)];
        let other = turn(&[ring(&moved)], &ground(), up, None, T).unwrap();
        close(one.body.measures().volume, other.body.measures().volume, 1e-13);
        close(one.body.measures().area, other.body.measures().area, 1e-13);
    }
}

#[test]
fn its_pieces_can_be_cut_seen_and_drawn_as_any_body() {
    let rail = made(&[circle(0.0, 900.0, 20.0)], &straight(&vec![(0.0, 0.0), (1000.0, 0.0)]), Some((1000.0, 800.0)));
    // Triangles without a gap between its pieces, and as much in them.
    let measures = rail.body.measures();
    let volume = measures.volume;
    let drawing = rail.body.draw(Fineness { bow: 0.05, turn: 0.2 }).expect("a rail that can be drawn");
    let told = closed_but(&drawing, 0.05);
    assert!((told - volume).abs() < 0.05 * measures.area, "{told} for {volume}");
    // A level cut through its middle: one loop, as wide as the rail.
    let plane = ludwig_math::curve::Plane::new(Point3::new(0.0, 0.0, 900.0), Dir3::Z);
    let cut = rail.body.section(&plane).unwrap();
    assert_eq!(cut.loops.len(), 1);
    // A block over its free end takes that away.
    let block = sweep(&[ring(&straight(&rect(-50.0, -50.0, 200.0, 50.0)))], &ground(), 2000.0, T).unwrap();
    let left = join(&rail.body, &block.body, Join::Cut).unwrap().body;
    close(left.measures().volume, volume - 200.0 * 400.0 * PI, 1e-12);
}

#[test]
fn what_has_no_shape_along_a_path_is_refused_by_name() {
    let square = straight(&rect(-50.0, 0.0, 50.0, 100.0));
    let no = |path: &Round, end| carried(std::slice::from_ref(&square), path, end).map(|_| ()).unwrap_err();
    assert_eq!(no(&straight(&vec![(0.0, 0.0)]), Some((0.0, 0.0))), Uncarried::Short { piece: 0 });
    // A corner at an arc.
    let bent: Round = vec![((0.0, 0.0), Span::Line), ((1000.0, 0.0), arc(1200.0, 0.0, true))];
    assert_eq!(no(&bent, Some((1200.0, -200.0))), Uncarried::Bent { corner: 1 });
    // There and back.
    assert_eq!(no(&straight(&vec![(0.0, 0.0), (500.0, 0.0)]), Some((100.0, 0.0))), Uncarried::Back { corner: 1 });
    // An arc of a radius no wider than the region reaches inwards.
    let tight: Round = vec![((0.0, 0.0), arc(0.0, 50.0, true))];
    assert_eq!(no(&tight, Some((50.0, 50.0))), Uncarried::Wide { piece: 0, radius: 50.0 });
    // A step so short that the corners at its ends cut it away.
    let step = straight(&vec![(0.0, 0.0), (500.0, 0.0), (500.0, 40.0), (0.0, 40.0)]);
    assert_eq!(no(&step, None), Uncarried::Cut { piece: 1 });
    // A path that comes back over itself.
    let over = straight(&vec![(0.0, 0.0), (1000.0, 0.0), (1000.0, 1000.0), (500.0, 1000.0)]);
    let Uncarried::Unsound(why) = no(&over, Some((500.0, -1000.0))) else { panic!("it runs into itself") };
    assert!(why.iter().all(|f| matches!(f, Fault::Meet { .. })), "{why:?}");
}
