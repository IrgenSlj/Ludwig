use ludwig_math::tol::Tol;
use ludwig_math::vec::Point2;
use ludwig_plane::curve::{Arc, Circle, Curve, Seg};
use ludwig_plane::cut::{End, Fault, extend, lengthen, picked_end, trim};

const TOL: Tol = Tol::RESOLUTION;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn line(a: (f64, f64), b: (f64, f64)) -> Curve {
    Seg::new(p(a.0, a.1), p(b.0, b.1), TOL).unwrap().into()
}

fn fence(x: f64) -> Curve {
    line((x, -20.0), (x, 20.0))
}

#[test]
fn trim_removes_only_the_picked_interval_and_is_order_independent() {
    let edge = line((0.0, 0.0), (100.0, 0.0));
    let (a, b) = (fence(20.0), fence(80.0));
    let mid = trim(&edge, p(50.0, 0.5), [a, b], TOL).unwrap();
    assert_eq!(mid, trim(&edge, p(50.0, 0.5), [b, a, b], TOL).unwrap());
    assert_eq!(mid.before.unwrap().ends(), Some((p(0.0, 0.0), p(20.0, 0.0))));
    assert_eq!(mid.after.unwrap().ends(), Some((p(80.0, 0.0), p(100.0, 0.0))));
    let near_start = trim(&edge, p(10.0, 0.0), [a, b], TOL).unwrap();
    assert!(near_start.before.is_none());
    assert_eq!(near_start.after.unwrap().ends(), Some((p(20.0, 0.0), p(100.0, 0.0))));
    assert_eq!(trim(&edge, p(20.0, 0.0), [a, b], TOL), Err(Fault::PickAtCut));
    assert_eq!(trim(&edge, p(10.0, 0.0), [fence(0.0), fence(100.0)], TOL), Err(Fault::NoBoundary));
    let overlap = line((10.0, 0.0), (30.0, 0.0));
    assert_eq!(trim(&edge, p(50.0, 0.0), [a, overlap], TOL), Err(Fault::Overlap));
}

#[test]
fn a_circle_uses_its_cyclic_intervals_without_an_artificial_seam() {
    let centre = p(8_500_000.0, -6_000_000.0);
    let circle = Circle::new(centre, 10.0, TOL).unwrap();
    let boundary = line((centre.x + 6.0, centre.y - 20.0), (centre.x + 6.0, centre.y + 20.0));
    let result = trim(&circle.into(), circle.at(0.0), [boundary], TOL).unwrap();
    assert!(result.before.is_none());
    let Some(Curve::Arc(arc)) = result.after else { panic!("trim opens the authored circle") };
    assert!(arc.sweep() > std::f64::consts::PI);
    assert_eq!(arc.center(), centre);
    assert!(arc.start().distance(p(centre.x + 6.0, centre.y + 8.0)) < TOL.mm());
    assert!(arc.end().distance(p(centre.x + 6.0, centre.y - 8.0)) < TOL.mm());
    assert_eq!(picked_end(&circle.into(), circle.at(0.0), TOL), Err(Fault::NoEnd));

    let tangent = fence(10.0);
    let origin_circle = Circle::new(Point2::ORIGIN, 10.0, TOL).unwrap();
    assert_eq!(trim(&origin_circle.into(), p(-10.0, 0.0), [tangent], TOL), Err(Fault::NoBoundary));
}

#[test]
fn straight_extension_uses_finite_edges_and_finds_the_first_forward_hit() {
    let edge = line((0.0, 0.0), (10.0, 0.0));
    let miss = line((12.0, 1.0), (12.0, 3.0));
    let fences = [fence(-8.0), fence(25.0), miss, fence(16.0), fence(10.0)];
    assert_eq!(picked_end(&edge, p(7.0, 1.0), TOL), Ok(End::Finish));
    assert_eq!(picked_end(&edge, p(5.0, 1.0), TOL), Err(Fault::InvalidPick));
    assert_eq!(extend(&edge, End::Finish, fences, TOL).unwrap(), line((0.0, 0.0), (16.0, 0.0)));
    assert_eq!(extend(&edge, End::Start, fences, TOL).unwrap(), line((-8.0, 0.0), (10.0, 0.0)));
    assert_eq!(extend(&edge, End::Finish, [miss, fence(10.0), fence(5.0)], TOL), Err(Fault::NoBoundary));
    let forward_overlap = line((12.0, 0.0), (15.0, 0.0));
    assert_eq!(extend(&edge, End::Finish, [forward_overlap], TOL), Err(Fault::Overlap));
}

#[test]
fn arc_extension_stays_on_the_carrier_in_both_directions() {
    let arc = Arc::new(Point2::ORIGIN, p(10.0, 0.0), p(0.0, 10.0), true, TOL).unwrap();
    let boundary = line((-12.0, 0.0), (-8.0, 0.0));
    let end = extend(&arc.into(), End::Finish, [boundary], TOL).unwrap();
    let start = extend(&arc.reversed().into(), End::Start, [boundary], TOL).unwrap();
    assert_eq!(start, end.reversed());
    assert_eq!(end.ends(), Some((p(10.0, 0.0), p(-10.0, 0.0))));
    assert_eq!(end.length(), std::f64::consts::PI * 10.0);
    assert_eq!(
        extend(&arc.into(), End::Finish, [fence(0.0), fence(-6.0)], TOL).unwrap().ends().unwrap().1,
        p(-6.0, 8.0)
    );

    let partial = Arc::new(Point2::ORIGIN, p(10.0, 0.0), p(6.0, 8.0), true, TOL).unwrap();
    assert_eq!(extend(&arc.into(), End::Finish, [partial.into(), boundary], TOL).unwrap(), end);
    let overlap = Arc::new(Point2::ORIGIN, p(0.0, 10.0), p(-10.0, 0.0), true, TOL).unwrap();
    assert_eq!(extend(&arc.into(), End::Finish, [overlap.into()], TOL), Err(Fault::Overlap));
    assert_eq!(extend(&arc.into(), End::Finish, [line((6.0, 7.0), (6.0, 9.0))], TOL), Err(Fault::NoBoundary));
}

#[test]
fn a_line_and_an_arc_grow_by_the_length_asked_at_the_end_asked() {
    let edge = line((0.0, 0.0), (30.0, 40.0));
    assert_eq!(lengthen(&edge, End::Finish, 50.0, TOL).unwrap().ends(), Some((p(0.0, 0.0), p(60.0, 80.0))));
    assert_eq!(lengthen(&edge, End::Start, 50.0, TOL).unwrap().ends(), Some((p(-30.0, -40.0), p(30.0, 40.0))));
    for ccw in [true, false] {
        let end = if ccw { p(0.0, 100.0) } else { p(0.0, -100.0) };
        let quarter: Curve = Arc::new(p(0.0, 0.0), p(100.0, 0.0), end, ccw, TOL).unwrap().into();
        for at in [End::Start, End::Finish] {
            let longer = lengthen(&quarter, at, 75.0, TOL).unwrap();
            assert!((longer.length() - quarter.length() - 75.0).abs() < 1e-9);
            let (was, now) = (quarter.ends().unwrap(), longer.ends().unwrap());
            assert_eq!(if at == End::Start { was.1 } else { was.0 }, if at == End::Start { now.1 } else { now.0 });
        }
        assert_eq!(lengthen(&quarter, End::Finish, 480.0, TOL), Err(Fault::NoBoundary), "no more than once round");
    }
    let round = Circle::new(p(0.0, 0.0), 10.0, TOL).unwrap().into();
    assert_eq!(lengthen(&round, End::Finish, 5.0, TOL), Err(Fault::NoEnd));
}
