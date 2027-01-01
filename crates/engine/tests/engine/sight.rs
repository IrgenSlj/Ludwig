//! What a click in 3D takes: a corner, a middle, a centre or a place on an edge, to the last digit, and nothing that a painted face hides.

use crate::linked::{Rig, add, frame, iid, p, pid, rectangle, sid};
use ludwig_book::Vec2;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::model::{Definition, How};
use ludwig_book::section::Side;
use ludwig_engine::sight::{Catch, Caught, corners};
use ludwig_engine::view::{From, View};
use ludwig_geometry::DVec3;
use ludwig_geometry::kernel::CurveKind;
use ludwig_math::tol::Tol;
use ludwig_math::vec::Point3;
use ludwig_plane::curve::{Circle, Way};
use ludwig_plane::path::{Path, Span};

const SIZE: [f64; 2] = [800.0, 600.0];
/// How far from the pointer a place is taken, px.
const REACH: f64 = 10.0;

pub fn from(r: &Rig, at: From) -> View {
    let mut view = View::new(SIZE[0], SIZE[1]);
    view.stand(at, r.solids.parts());
    view
}

/// What is caught this many px beside where a place shows.
fn beside(r: &Rig, view: &View, place: DVec3, [dx, dy]: [f64; 2]) -> Option<Caught> {
    let [x, y] = view.screen(place);
    view.caught(r.solids.parts(), [x + dx, y + dy], REACH)
}

/// A post of 200 by 200 and 3000 high, and a round one of radius 150 beside it.
pub fn posts() -> Rig {
    let mut r = Rig::new();
    let def = |id: &str, name: &str| Definition {
        name: name.into(),
        outline: iid(id),
        holes: vec![],
        how: How::Depth(3000.0),
        places: vec![Frame::plan(Default::default())].into(),
        ..frame()
    };
    let round = Circle::new(p(1000.0, 100.0), 150.0, Tol::RESOLUTION).unwrap();
    let round = Path::from_circle(round, Tol::RESOLUTION).unwrap();
    r.edit(vec![
        Edit::DeletePart { id: pid("frame") },
        add("square", rectangle(p(0.0, 0.0), p(200.0, 200.0))),
        add("round", round),
        Edit::AddPart { id: pid("square"), def: def("square", "Square") },
        Edit::AddPart { id: pid("round"), def: def("round", "Round") },
    ]);
    r
}

#[test]
fn a_corner_near_the_pointer_is_caught_to_the_last_digit() {
    let r = Rig::new();
    let corner = DVec3::new(2550.0, 0.0, 90.0);
    for at in [From::Axonometric, From::Perspective, From::Side(Side::Top)] {
        let caught = beside(&r, &from(&r, at), corner, [3.0, -2.0]);
        assert_eq!(caught, Some(Caught { what: Catch::Corner, at: corner }), "{at:?}");
    }
    let far = beside(&r, &from(&r, From::Side(Side::Top)), DVec3::new(1275.0, 725.0, 90.0), [0.0, 0.0]);
    assert_eq!(far, None, "between two frames there is nothing in reach");
}

#[test]
fn what_a_solid_hides_is_not_caught() {
    let r = posts();
    let mut view = from(&r, From::Axonometric);
    // The eye is at the front left and above: the foot at the back right is behind the post.
    let hidden = DVec3::new(200.0, 200.0, 0.0);
    view.zoom(view.screen(hidden), 4.0);
    assert_eq!(beside(&r, &view, hidden, [0.0, 0.0]), None);
    let seen = DVec3::new(0.0, 0.0, 0.0);
    assert_eq!(beside(&r, &view, seen, [1.0, 1.0]).map(|c| c.at), Some(seen));
}

/// A box of 400 by 400 by 1000 in the middle of one of 3000 by 3000 by 3000.
pub fn nested() -> Rig {
    let mut r = Rig::new();
    let def = |id: &str, height: f64, up: f64| Definition {
        name: id.into(),
        outline: iid(id),
        holes: vec![],
        how: How::Depth(height),
        places: vec![Frame::plan(Point3::new(0.0, 0.0, up))].into(),
        ..frame()
    };
    r.edit(vec![
        Edit::DeletePart { id: pid("frame") },
        add("small", rectangle(p(1300.0, 1300.0), p(1700.0, 1700.0))),
        add("large", rectangle(p(0.0, 0.0), p(3000.0, 3000.0))),
        Edit::AddPart { id: pid("small"), def: def("small", 1000.0, 1000.0) },
        Edit::AddPart { id: pid("large"), def: def("large", 3000.0, 0.0) },
    ]);
    r
}

/// The solids that a click where this place shows goes down through, in turn.
fn under(r: &Rig, view: &View, place: DVec3) -> Vec<String> {
    let all = view.under(r.solids.parts(), view.screen(place), REACH);
    all.into_iter().map(|pick| pick.part.0).collect()
}

#[test]
fn where_no_faces_are_painted_a_click_goes_through_them() {
    let r = nested();
    for at in [From::Axonometric, From::Perspective] {
        let mut view = from(&r, at);
        let edge = DVec3::new(1300.0, 1300.0, 1500.0);
        let corner = DVec3::new(1300.0, 1300.0, 2000.0);
        let inside = DVec3::new(1580.0, 1300.0, 1500.0); // no line of the back lies there
        let beside = DVec3::new(500.0, 0.0, 1500.0);
        view.zoom(view.screen(inside), 3.0); // the lines lie farther apart than the reach
        let catches = |view: &View| view.caught(r.solids.parts(), view.screen(corner), REACH);
        assert_eq!(under(&r, &view, edge), ["large"], "a face hides what lies behind it");
        assert_eq!(catches(&view), None);
        view.bare(true);
        assert_eq!(under(&r, &view, edge), ["small", "large"], "the line under the pointer comes first");
        assert_eq!(under(&r, &view, inside), ["large", "small"], "then the nearest face, and what lies behind it");
        assert_eq!(under(&r, &view, beside), ["large"], "each solid once");
        assert_eq!(catches(&view).map(|c| c.at), Some(corner), "and a hidden corner is a place");
        let line = view.straight_edge(r.solids.parts(), view.screen(edge), REACH);
        assert!(line.is_some_and(|ends| ends.iter().all(|p| p.x == 1300.0 && p.y == 1300.0)), "so is a hidden edge");
    }
}

/// What Tab goes through (V511): a face hides nothing from it.
#[test]
fn every_solid_there_is_told_the_nearest_first_whether_faces_are_painted_or_not() {
    let r = nested();
    for (at, bare) in [(From::Axonometric, false), (From::Perspective, false), (From::Axonometric, true)] {
        let mut view = from(&r, at);
        view.bare(bare);
        let through = |place: DVec3| -> Vec<String> {
            view.all_under(r.solids.parts(), view.screen(place)).into_iter().map(|pick| pick.part.0).collect()
        };
        assert_eq!(through(DVec3::new(1580.0, 1300.0, 1500.0)), ["large", "small"]);
        assert_eq!(through(DVec3::new(500.0, 0.0, 1500.0)), ["large"], "each solid once");
        assert!(through(DVec3::new(-9000.0, 0.0, 0.0)).is_empty());
    }
}

#[test]
fn from_straight_above_the_head_of_a_post_is_meant_and_not_its_foot() {
    let r = posts();
    for (x, y) in [(0.0, 0.0), (200.0, 0.0), (200.0, 200.0), (0.0, 200.0)] {
        let head = DVec3::new(x, y, 3000.0);
        assert_eq!(beside(&r, &from(&r, From::Side(Side::Top)), head, [0.0, 0.0]).map(|c| c.at), Some(head));
    }
}

#[test]
fn a_middle_and_a_centre_are_places_and_a_round_rim_has_no_corner() {
    let r = posts();
    let mut view = from(&r, From::Axonometric);
    let head = DVec3::new(1000.0, 100.0, 3000.0);
    view.zoom(view.screen(head), 6.0);
    assert_eq!(beside(&r, &view, head, [2.0, 2.0]), Some(Caught { what: Catch::Centre, at: head }));
    // Where the halves of the rim meet nothing is to be seen, so it is a place on the edge as any other.
    for (x, y) in [(850.0, 100.0), (1150.0, 100.0), (1000.0, -50.0), (1000.0, 250.0)] {
        let on = beside(&r, &view, DVec3::new(x, y, 3000.0), [0.0, 0.0]).unwrap();
        assert_eq!(on.what, Catch::Edge);
        assert!(on.at.distance(DVec3::new(x, y, 3000.0)) < 1e-3, "{on:?}");
    }
    let mut view = from(&r, From::Axonometric);
    let middle = DVec3::new(100.0, 0.0, 3000.0);
    view.zoom(view.screen(middle), 6.0);
    assert_eq!(beside(&r, &view, middle, [2.0, 1.0]), Some(Caught { what: Catch::Middle, at: middle }));
}

#[test]
fn with_no_corner_in_reach_the_nearest_place_on_the_edge_is_taken() {
    let r = posts();
    for at in [From::Axonometric, From::Perspective] {
        let view = from(&r, at);
        // A fifth up the upright edge nearest the eye.
        let place = DVec3::new(0.0, 0.0, 600.0);
        let [x, y] = view.screen(place);
        let caught = beside(&r, &view, place, [4.0, 0.0]).unwrap();
        assert_eq!((caught.what, caught.at.x, caught.at.y), (Catch::Edge, 0.0, 0.0), "{at:?}");
        let [cx, cy] = view.screen(caught.at);
        // Square to the edge as it shows: no farther than the pointer was moved, and no nearer place on it.
        let far = |z: f64| {
            let [ex, ey] = view.screen(DVec3::new(0.0, 0.0, z));
            (ex - x - 4.0).hypot(ey - y)
        };
        assert!((cx - x - 4.0).hypot(cy - y) <= 4.0 + 1e-9);
        assert!(far(caught.at.z) <= far(caught.at.z - 5.0) && far(caught.at.z) <= far(caught.at.z + 5.0), "{at:?}");
    }
}

#[test]
fn a_place_on_an_edge_tells_how_the_edge_runs() {
    let r = posts();
    let view = from(&r, From::Axonometric);
    let along = |view: &View, place: DVec3| view.caught_along(r.solids.parts(), view.screen(place), 6.0).unwrap();
    let (caught, edge) = along(&view, DVec3::new(0.0, 0.0, 600.0));
    assert_eq!(caught.what, Catch::Edge);
    let ends: Vec<_> = edge.iter().map(|p| p.map(|n| n.round() as i64)).collect();
    assert!(ends.len() == 2 && ends.contains(&[0; 3]) && ends.contains(&[0, 0, 3000]), "{ends:?}");
    let (caught, edge) = along(&view, DVec3::new(0.0, 0.0, 3000.0));
    assert_eq!((caught.what, edge.len()), (Catch::Corner, 0));
    let mut view = from(&r, From::Axonometric);
    let rim = DVec3::new(850.0, 100.0, 3000.0);
    view.zoom(view.screen(rim), 6.0);
    let (_, edge) = along(&view, rim);
    assert!(edge.len() > 20, "a round one in short pieces");
    for p in edge {
        assert!((DVec3::from_array(p).distance(DVec3::new(1000.0, 100.0, 3000.0)) - 150.0).abs() < 1e-6);
    }
}

/// Arcs stand for an ellipse in a solid: where two of them meet nobody drew a corner, nor a centre to either.
#[test]
fn the_rim_of_an_oval_is_one_curve_to_a_hand() {
    let mut r = posts();
    let oval = Way::Ellipse { center: p(1000.0, 100.0), long: Vec2::new(300.0, 0.0), ratio: 0.5, ccw: true };
    let halves = [p(700.0, 100.0), p(1300.0, 100.0)].map(|to| Span::Free { way: oval, to });
    let path = Path::new(p(1300.0, 100.0), &halves, Tol::RESOLUTION).unwrap();
    r.edit(vec![Edit::Reshape { sheet: sid("plan"), id: iid("round"), path }]);
    let head: Vec<_> = r.shape("round").edges.iter().filter(|e| e.start[2] == 3000.0).cloned().collect();
    assert!(head.len() > 40, "{}", head.len());
    let view = from(&r, From::Side(Side::Top));
    let mut corners = std::collections::BTreeSet::new();
    for end in head.iter().map(|e| DVec3::from_array(e.start)) {
        let (caught, edge) = view.caught_along(r.solids.parts(), view.screen(end), 0.4).unwrap();
        if caught.what == Catch::Corner {
            corners.insert(end.x.round() as i64);
            assert!((end.y - 100.0).abs() < 1e-6, "{end:?}");
            continue;
        }
        // The half that it is on, from one end of the oval to the other.
        assert_eq!(caught.what, Catch::Edge);
        let ends = [edge[0], edge[edge.len() - 1]];
        assert!(
            ends.iter().all(|e| (e[1] - 100.0).abs() < 1e-6) && (ends[0][0] - ends[1][0]).abs() > 599.0,
            "{ends:?}"
        );
        for pair in edge.windows(2) {
            let [a, b] = [pair[0], pair[1]].map(DVec3::from_array);
            let round = ((a.x - 1000.0) / 300.0).hypot((a.y - 100.0) / 150.0);
            assert!((round - 1.0).abs() < 1e-4 && a.distance(b) < 30.0, "{a:?} {b:?}");
        }
    }
    assert_eq!(corners.into_iter().collect::<Vec<_>>(), [700, 1300]);
    for edge in &head {
        let CurveKind::Circle { center, .. } = edge.kind else { panic!("an arc") };
        let at = view.screen(DVec3::from_array(center));
        assert!(view.caught(r.solids.parts(), at, 0.4).is_none_or(|c| c.what != Catch::Centre));
    }
}

#[test]
fn a_kind_that_is_left_out_is_not_caught_and_hides_no_other() {
    let r = posts();
    let view = from(&r, From::Axonometric);
    let caught = |place: DVec3, out: &[Catch]| {
        let out = out.iter().fold(0, |all, what| all | what.bit());
        view.caught_but(r.solids.parts(), view.screen(place), 6.0, out).map(|(c, _)| c.what)
    };
    let (corner, middle, head) =
        (DVec3::new(0.0, 0.0, 3000.0), DVec3::new(0.0, 0.0, 1500.0), DVec3::new(1000.0, 100.0, 3000.0));
    for (place, what) in [(corner, Catch::Corner), (middle, Catch::Middle)] {
        assert_eq!(caught(place, &[]), Some(what));
        assert_eq!(caught(place, &[what]), Some(Catch::Edge), "the edge that it is on is still there");
        assert_eq!(caught(place, &[what, Catch::Edge]), None);
    }
    assert_eq!(caught(head, &[]), Some(Catch::Centre));
    assert_eq!(caught(head, &[Catch::Centre]), None);
}

#[test]
fn every_point_of_a_line_of_sight_shows_where_it_was_asked() {
    let r = posts();
    for at in From::ALL {
        let view = from(&r, at);
        let sight = view.sight([250.0, 410.0]);
        assert_eq!(sight.away.is_some(), matches!(at, From::Perspective | From::EyeLevel));
        assert!((sight.eye.length() - 1.0).abs() < 1e-12);
        for along in [-5000.0, 0.0, 700.0] {
            let [x, y] = view.screen(sight.through + sight.eye * along);
            assert!((x - 250.0).abs() < 1e-6 && (y - 410.0).abs() < 1e-6, "{at:?}: {x} {y}");
        }
        assert!((sight.mm_per_px * view.px_per_mm() - 1.0).abs() < 1e-12);
    }
}

#[test]
fn an_axis_uses_the_two_exact_ends_of_a_visible_straight_edge() {
    let r = posts();
    let v = from(&r, From::Side(Side::Top));
    let at = |x| v.screen(DVec3::new(x, 0.0, 3000.0));
    let [a, b] = v.straight_edge(r.solids.parts(), at(80.0), REACH).unwrap();
    assert_eq!([a.y, a.z, b.y, b.z], [0.0, 3000.0, 0.0, 3000.0]);
    assert_eq!([a.x.min(b.x), a.x.max(b.x)], [0.0, 200.0]);
    let rim = v.screen(DVec3::new(1150.0, 100.0, 3000.0));
    assert!(v.straight_edge(r.solids.parts(), rim, REACH).is_none());
}

/// A square post turns at eight places, a round one nowhere: where its halves meet is no corner.
#[test]
fn a_solid_has_each_of_its_corners_once() {
    let r = posts();
    let count = |name: &str| {
        let (_, made) = r.solids.parts().iter().find(|(id, _)| *id == pid(name)).expect("a post");
        let made = made.as_ref().expect("a solid");
        corners(made, made.places[0].id)
    };
    let square = count("square");
    assert_eq!(square.len(), 8, "{square:?}");
    assert!(square.contains(&[0.0, 0.0, 0.0]) && square.contains(&[200.0, 200.0, 3000.0]));
    assert_eq!(count("round"), Vec::<[f64; 3]>::new());
}
