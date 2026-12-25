use ludwig_math::tol::Tol;
use ludwig_math::vec::Point2;
use ludwig_plane::corner::{Corner, Fault, Pick, chamfer, fillet};
use ludwig_plane::curve::{Arc, Curve, Seg};

const TOL: Tol = Tol::RESOLUTION;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn line(a: Point2, b: Point2, near: Point2) -> Pick {
    Pick { curve: Seg::new(a, b, TOL).unwrap().into(), near }
}

fn arc(center: Point2, a: Point2, b: Point2, ccw: bool, near: Point2) -> Pick {
    Pick { curve: Arc::new(center, a, b, ccw, TOL).unwrap().into(), near }
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= TOL.mm(), "{a} ≠ {b}");
}

fn verify_fillet(result: Corner, picks: [Pick; 2], radius: f64) -> Arc {
    close(result.radius, radius);
    let Some(Curve::Arc(bridge)) = result.bridge else { panic!("expected a circular bridge") };
    close(bridge.radius(), radius);
    assert_eq!([bridge.start(), bridge.end()], result.sides.map(|s| s.contact));
    for (i, pick) in picks.iter().enumerate() {
        let side = result.sides[i];
        let t = pick.curve.point_on(side.contact, TOL).unwrap();
        let outward = if side.keeps_start { -pick.curve.tangent(t) } else { pick.curve.tangent(t) };
        let connector = if i == 0 { -bridge.tangent(0.0) } else { bridge.tangent(1.0) };
        assert!((outward.vec() - connector.vec()).length() <= 1e-7);
        if let Some(kept) = side.kept {
            assert_eq!(kept.at(0.0), side.contact);
            assert_eq!(kept.at(1.0), pick.curve.at(if side.keeps_start { 0.0 } else { 1.0 }));
        }
    }
    bridge
}

#[test]
fn right_corner_is_exact_in_model_mm_and_clamps_at_the_shorter_edge() {
    for s in [p(0.0, 0.0), p(8_500_000.0, -4_000_000.0)] {
        let at = |x, y| p(s.x + x, s.y + y);
        let a = line(at(-20.0, 0.0), s, at(-12.0, 0.0));
        let b = line(s, at(0.0, 10.0), at(0.0, 6.0));
        let picks = [a, b];
        let r = fillet(picks, 3.0, TOL).unwrap();
        let bridge = verify_fillet(r, picks, 3.0);
        assert_eq!(bridge.center(), at(-3.0, 3.0));
        assert_eq!(r.sides.map(|s| s.contact), [at(-3.0, 0.0), at(0.0, 3.0)]);
        let reversed = fillet([b, a], 3.0, TOL).unwrap();
        assert_eq!(reversed.sides, [r.sides[1], r.sides[0]]);
        assert_eq!(reversed.bridge, r.bridge.map(|c| c.reversed()));
        let full = fillet(picks, 1000.0, TOL).unwrap();
        verify_fillet(full, picks, 10.0);
        assert_eq!(full.sides[1].kept, None);
        let sharp = fillet(picks, 0.0, TOL).unwrap();
        assert_eq!(sharp.sides.map(|side| side.contact), [s; 2]);
        assert_eq!(sharp.bridge, None);
    }
}

#[test]
fn line_arc_fillet_follows_the_local_branch_to_its_offset_tangency() {
    let a = line(p(0.0, 0.0), p(20.0, 0.0), p(12.0, 0.0));
    let b = arc(p(10.0, 0.0), p(0.0, 0.0), p(10.0, 10.0), false, p(2.0, 6.0));
    verify_fillet(fillet([a, b], 2.0, TOL).unwrap(), [a, b], 2.0);
    let capped = fillet([a, b], 40.0, TOL).unwrap();
    let bridge = verify_fillet(capped, [a, b], 5.0);
    assert_eq!(bridge.center(), p(10.0, 5.0));
    assert!(capped.sides[1].kept.is_none());
}

#[test]
fn the_finite_arc_can_limit_a_fillet_before_the_carrier_tangency() {
    let a = line(p(0.0, 0.0), p(20.0, 0.0), p(12.0, 0.0));
    let b = arc(p(10.0, 0.0), p(0.0, 0.0), p(2.0, 6.0), false, p(0.5, 3.0));
    let capped = fillet([a, b], 40.0, TOL).unwrap();
    let bridge = verify_fillet(capped, [a, b], 3.75);
    assert!(bridge.center().distance(p(5.0, 3.75)) < TOL.mm());
    assert_eq!(capped.sides[1].contact, p(2.0, 6.0));
    assert!(capped.sides[1].kept.is_none());
}

#[test]
fn two_arcs_have_analytic_contacts_and_a_closed_form_cap() {
    let a = arc(p(0.0, 10.0), p(0.0, 0.0), p(10.0, 10.0), true, p(6.0, 2.0));
    let b = arc(p(10.0, 0.0), p(0.0, 0.0), p(10.0, 10.0), false, p(2.0, 6.0));
    let result = fillet([a, b], 100.0, TOL).unwrap();
    let bridge = verify_fillet(result, [a, b], 10.0 - 50.0_f64.sqrt());
    assert!(bridge.center().distance(p(5.0, 5.0)) < TOL.mm());
    let reversed = fillet([b, a], 100.0, TOL).unwrap();
    assert_eq!(reversed.sides, [result.sides[1], result.sides[0]]);
    assert_eq!(reversed.bridge, result.bridge.map(|c| c.reversed()));
}

#[test]
fn chamfer_measures_along_an_arc_and_refuses_overlong_setbacks() {
    let a = line(p(0.0, 0.0), p(20.0, 0.0), p(12.0, 0.0));
    let b = arc(p(10.0, 0.0), p(0.0, 0.0), p(10.0, 10.0), false, p(2.0, 6.0));
    let d = [4.0, b.curve.length() * 0.5];
    let r = chamfer([a, b], d, TOL).unwrap();
    assert_eq!(r.sides.map(|s| s.contact), [p(4.0, 0.0), b.curve.at(0.5)]);
    assert_eq!(r.bridge.unwrap().ends(), Some((p(4.0, 0.0), b.curve.at(0.5))));
    assert_eq!(chamfer([b, a], [d[1], d[0]], TOL).unwrap().sides, [r.sides[1], r.sides[0]]);
    assert_eq!(chamfer([a, b], [4.0, b.curve.length() + 0.001], TOL), Err(Fault::SetbackTooLong));
    assert_eq!(chamfer([a, b], [4.0, -1.0], TOL), Err(Fault::InvalidValue));
}

#[test]
fn picks_resolve_crossing_sides_and_refuse_overlap_or_an_unresolved_corner() {
    let a = line(p(-10.0, 0.0), p(10.0, 0.0), p(3.0, 0.0));
    let b = line(p(0.0, -10.0), p(0.0, 10.0), p(0.0, -3.0));
    let bridge = verify_fillet(fillet([a, b], 1.0, TOL).unwrap(), [a, b], 1.0);
    assert_eq!(bridge.center(), p(1.0, -1.0));
    assert_eq!(fillet([a, Pick { near: p(0.0, 0.0), ..b }], 1.0, TOL), Err(Fault::InvalidPick));
    let same = line(p(1.0, 0.0), p(8.0, 0.0), p(3.0, 0.0));
    assert_eq!(fillet([a, same], 0.0, TOL), Err(Fault::Overlap));
    let beside = line(p(-10.0, 5.0), p(10.0, 5.0), p(3.0, 5.0));
    assert_eq!(fillet([a, beside], 1.0, TOL), Err(Fault::NoCorner));
}

#[test]
fn spans_that_end_short_of_each_other_run_on_to_their_corner() {
    // Both short, only one, and one past the corner it is cut back to.
    let up = |from: f64, to: f64| line(p(25.0, from), p(25.0, to), p(25.0, 20.0));
    for (a, b) in [
        (line(p(0.0, 0.0), p(20.0, 0.0), p(15.0, 0.0)), up(5.0, 30.0)),
        (line(p(20.0, 0.0), p(0.0, 0.0), p(1.0, 0.0)), up(5.0, 30.0)),
        (line(p(0.0, 0.0), p(20.0, 0.0), p(15.0, 0.0)), up(-7.0, 30.0)),
        (line(p(0.0, 0.0), p(40.0, 0.0), p(15.0, 0.0)), up(5.0, 30.0)),
    ] {
        let sharp = fillet([a, b], 0.0, TOL).unwrap();
        assert_eq!(sharp.sides.map(|s| s.contact), [p(25.0, 0.0); 2]);
        assert_eq!(sharp.sides.map(|s| s.kept.unwrap().at(1.0)), [p(0.0, 0.0), p(25.0, 30.0)]);
        let round = fillet([a, b], 3.0, TOL).unwrap();
        assert_eq!(round.sides.map(|s| s.contact), [p(22.0, 0.0), p(25.0, 3.0)]);
        let Some(Curve::Arc(bridge)) = round.bridge else { panic!("a round corner") };
        assert_eq!((bridge.center(), bridge.radius()), (p(22.0, 3.0), 3.0));
        let turned = fillet([b, a], 3.0, TOL).unwrap();
        assert_eq!(turned.sides, [round.sides[1], round.sides[0]]);
        let cut = chamfer([a, b], [2.0, 4.0], TOL).unwrap();
        assert_eq!(cut.sides.map(|s| s.contact), [p(23.0, 0.0), p(25.0, 4.0)]);
    }
}

#[test]
fn an_arc_runs_on_round_its_own_centre() {
    // A quarter from the east to the north about the origin, and a line that crosses the circle in the west.
    let a = arc(p(0.0, 0.0), p(10.0, 0.0), p(0.0, 10.0), true, p(6.0, 8.0));
    let b = line(p(-30.0, 0.0), p(-14.0, 0.0), p(-20.0, 0.0));
    let sharp = fillet([a, b], 0.0, TOL).unwrap();
    let [round, straight] = sharp.sides;
    assert!(round.contact.distance(p(-10.0, 0.0)) <= TOL.mm() && straight.contact.distance(round.contact) <= TOL.mm());
    let Some(Curve::Arc(kept)) = round.kept else { panic!("the arc stays one") };
    close(kept.sweep().abs(), std::f64::consts::PI);
    assert_eq!(kept.end(), p(10.0, 0.0));
}
