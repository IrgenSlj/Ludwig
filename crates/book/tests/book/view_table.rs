//! The one table of views (V425): what the page, the engine and a program read of it.

use ludwig_book::frame::Frame;
use ludwig_book::json::to_string;
use ludwig_book::views::{From, VIEWS};
use ludwig_book::{Point3, Vec3};
use ludwig_math::angle::direction;

/// A view that has a drawing looks at the solids the way the drawing's plane lies: its x goes to the right as the eye sees it, and its
/// z is up, or from above its y. So a front in 3D and the front that is drawn on show the same side.
#[test]
fn a_view_looks_square_at_the_plane_of_its_drawing() {
    let mut drawn = 0;
    for view in VIEWS {
        let Some((side, seen)) = view.stands() else { continue };
        drawn += 1;
        let frame = side.plane(seen, [Point3::new(0.0, 0.0, 0.0), Point3::new(4000.0, 3000.0, 2500.0)]);
        let Frame::Plane { u, v, .. } = frame else { panic!("{}: {frame:?}", view.id) };
        let (turn, tilt) = view.from.way();
        // The eye stands that way; what it has on its right is a quarter turn on.
        let right = direction(turn).unwrap().perp().vec();
        let (up, over) = if tilt == 90.0 {
            (Vec3::new(0.0, 1.0, 0.0), view.id == "top")
        } else {
            (Vec3::new(0.0, 0.0, 1.0), tilt == 0.0)
        };
        assert_eq!((u, v), (Vec3::new(right.x, right.y, 0.0), up), "{}", view.id);
        assert!(over && !view.from.perspective(), "{}", view.id);
    }
    assert_eq!(drawn, 7, "Top, four elevations and two sections");
}

/// A set-up of the window is kept in the browser with the number of its place, so a number never means another place.
#[test]
fn the_places_of_3d_keep_their_numbers() {
    let places = From::ALL.map(|from| VIEWS.iter().find(|v| v.from == from).unwrap().id);
    assert_eq!(places, ["top", "front", "right", "axonometric", "perspective", "eye_level"]);
}

/// What the page reads: a place of 3D says its number, and a view with a drawing what its sheet says too.
#[test]
fn the_page_is_told_what_each_view_is() {
    let told = |id: &str| to_string(VIEWS.iter().find(|v| v.id == id).unwrap());
    assert_eq!(told("front"), r#"{"id":"front","name":"Front","seen":"elevation","stands":"front","place":1}"#);
    assert_eq!(told("top"), r#"{"id":"top","name":"Top","seen":"plan","stands":"top","place":0}"#);
    assert_eq!(told("back"), r#"{"id":"back","name":"Back","seen":"elevation","stands":"back"}"#);
    assert_eq!(
        told("section_front"),
        r#"{"id":"section_front","name":"Section, front","seen":"section","stands":"front"}"#
    );
    assert_eq!(told("eye_level"), r#"{"id":"eye_level","name":"Eye level","place":5}"#);
    let ids: std::collections::BTreeSet<_> = VIEWS.iter().map(|v| v.id).collect();
    assert_eq!(ids.len(), VIEWS.len(), "no id is given twice");
}
