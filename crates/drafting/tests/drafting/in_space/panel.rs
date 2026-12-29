//! A panel by its corners in the 3D view (1.5): on what stands there, each with its height.
use super::*;

fn corners() -> [[f64; 3]; 4] {
    // On the tops of the first two posts, and on the ground before the next two.
    [[3000.0, 0.0, 500.0], [4000.0, 0.0, 500.0], [4000.0, -1000.0, 0.0], [3000.0, -1000.0, 0.0]]
}

fn started() -> Rig {
    let mut r = posts();
    run(&mut r, "panel");
    assert!(r.pad.chrome().aims);
    for at in corners() {
        corner(&mut r, at);
    }
    r
}

fn named(r: &Rig) -> Option<&Part> {
    r.pad.book().parts.iter().find(|p| !p.meta.deleted && p.def.name.starts_with("Panel"))
}

#[test]
fn four_corners_and_the_first_again_make_a_pane_that_is_thick_upwards() {
    let mut r = started();
    assert!(named(&r).is_none());
    assert_eq!(r.pad.space().unwrap().picks.len(), 4);
    corner(&mut r, corners()[0]);
    assert!(named(&r).is_some(), "{}", notice(&mut r));
    let pane = named(&r).unwrap().def.clone();
    assert_eq!(pane.how, How::Depth(20.0));
    let ludwig_book::frame::Frame::Plane { origin, u, v } = pane.places.first().unwrap().frame else { panic!() };
    assert!(u.cross(v).z > 0.0, "{origin:?} {u:?} {v:?}");
    // Enter does the same, Tab puts it on the other side, and the thickness typed is that of the next one.
    let mut r = started();
    r.cmd(r#"{"do":"cycle"}"#);
    r.cmd(r#"{"do":"text","text":"24"}"#);
    enter(&mut r);
    let pane = named(&r).unwrap().def.clone();
    assert_eq!(pane.how, How::Depth(24.0));
    let ludwig_book::frame::Frame::Plane { u, v, .. } = pane.places.first().unwrap().frame else { panic!() };
    assert!(u.cross(v).z < 0.0);
}

#[test]
fn a_corner_off_the_plane_of_the_others_is_not_taken_and_how_far_is_told() {
    let mut r = started();
    corner(&mut r, [3000.0, -500.0, 500.0]);
    let said = notice(&mut r);
    assert!(said.contains("mm off it"), "{said}");
    assert_eq!(r.pad.space().map_or(4, |s| s.picks.len()), 4);
    enter(&mut r);
    assert!(named(&r).is_some(), "the others are still there");
}
