//! The pad's own tools on what the drafting tools drew: a drafted path is selected, moved, erased and brought back
//! whole, and a snap or a reference finds it where it now lies.

mod rig;

use ludwig_drafting::ENTRIES;
use ludwig_drafting::refs::{self, Ref, TOL};
use ludwig_plane::snap::On;
use ludwig_sketchbook::model::Place;
use ludwig_sketchbook::tool::catalogue::Catalogue;
use rig::{Rig, bits, on, path};

/// A rig with a triangle drawn by hand in free paper, above and left of the wall: three picks closed on the first.
fn triangle() -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    r.cmd(r#"{"do":"pick","tool":"polyline"}"#);
    for (x, y) in [(-300.0, 200.0), (-200.0, 200.0), (-200.0, 250.0), (-300.0, 200.0)] {
        let p = r.at(x, y);
        r.pick(p);
    }
    assert_eq!(r.drawn().len(), 1);
    assert!(path(&r.drawn()[0]).closed());
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r
}

#[test]
fn a_drafted_path_is_selected_and_moved_in_one_step_and_snaps_follow_it() {
    let mut r = triangle();
    let (from, to) = (r.at(-320.0, 270.0), r.at(-180.0, 180.0));
    r.drag(from, to);
    assert_eq!(r.pad.chrome().status.selected, 1, "the window takes the triangle and none of the wall, beam or arc");
    let (grab, drop) = (r.at(-250.0, 200.0), r.at(-210.0, 170.0));
    r.drag(grab, drop);
    let moved = r.drawn().remove(0);
    assert_ne!(moved.place, Place::IDENTITY, "a drag on the selection moves it");
    let id = moved.meta.id.clone();
    // A reference to the moved triangle's first corner resolves where the item now lies, and a line picked there
    // starts on that point to the bit.
    let corner = refs::points(&r.curves(), &[Ref::On(On::End { curve: on(&id, 0), t: 0.0 })], TOL).unwrap()[0];
    assert_eq!(corner, moved.place.apply(path(&moved).start()));
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    let away = r.at(-350.0, 120.0);
    r.pick(corner);
    r.pick(away);
    r.cmd(r#"{"do":"finish"}"#);
    let line = r.drawn().into_iter().find(|i| i.meta.id != id).expect("a line");
    assert_eq!(bits(path(&line))[..2], [corner.x.to_bits(), corner.y.to_bits()]);
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(r.drawn().len(), 1);
    assert_eq!(r.drawn()[0].place, Place::IDENTITY, "the move is one undo step");
}

#[test]
fn the_eraser_takes_a_drafted_path_whole_in_one_step() {
    let mut r = triangle();
    let before = bits(path(&r.drawn()[0]));
    r.cmd(r#"{"do":"pick","tool":"eraser"}"#);
    let (a, b) = (r.at(-250.0, 230.0), r.at(-250.0, 180.0));
    r.drag(a, b);
    assert!(r.drawn().is_empty(), "crossing one side takes the whole path");
    assert_eq!(r.sheet().live().count(), 3, "the wall, beam and arc stay");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(bits(path(&r.drawn()[0])), before, "one undo brings it back, every bit");
}
