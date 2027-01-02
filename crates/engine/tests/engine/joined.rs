//! Parts made with others (K2c): a wall with its door taken out, both drawn on the plan. The solid follows both
//! drawings, a part used in another is seen there alone, and a face keeps the name of the curve that swept it.

use crate::linked::{Rig, add, frame, iid, pid, polyline, sid, side};
use ludwig_book::Point3;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::model::{By, Definition, How, PartId, With};
use ludwig_engine::solids::{Face, Solids};
use ludwig_kernel::SolidKernel;
use ludwig_plane::path::Path;

fn rectangle(x: [f64; 2], y: [f64; 2]) -> Path {
    let p = |x, y| ludwig_book::Point2::new(x, y);
    polyline(&[p(x[0], y[0]), p(x[1], y[0]), p(x[1], y[1]), p(x[0], y[1]), p(x[0], y[0])])
}

fn on_plan(name: &str, outline: &str, depth: f64, with: Vec<With>) -> Definition {
    let places = vec![Frame::plan(Point3::default())];
    Definition {
        name: name.into(),
        outline: iid(outline),
        holes: vec![],
        how: How::Depth(depth),
        places: places.into(),
        with,
        ..frame()
    }
}

fn with(by: By, part: &str) -> With {
    With { by, part: pid(part), kept: false }
}

/// A wall 4 m long, 200 thick and 2700 high, and a door 900 wide and 2100 high through it.
fn wall() -> Rig {
    let mut r = Rig::new();
    r.edit(vec![
        Edit::DeletePart { id: pid("frame") },
        add("wall line", rectangle([0.0, 4000.0], [0.0, 200.0])),
        add("door line", rectangle([1000.0, 1900.0], [-50.0, 250.0])),
        Edit::AddPart { id: pid("door"), def: on_plan("Door", "door line", 2100.0, vec![]) },
        Edit::AddPart { id: pid("wall"), def: on_plan("Wall", "wall line", 2700.0, vec![]) },
    ]);
    r
}

fn make(r: &mut Rig, by: By) -> Vec<String> {
    r.edit(vec![Edit::SetPart { id: pid("wall"), def: on_plan("Wall", "wall line", 2700.0, vec![with(by, "door")]) }])
}

fn seen(r: &Rig) -> Vec<&str> {
    r.solids.parts().iter().map(|(id, _)| id.0.as_str()).collect()
}

fn volume(r: &Rig) -> f64 {
    r.shape("wall").measures.volume_mm3 / 1e6
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9 * b.abs().max(1.0), "{a} is not {b}");
}

fn why(r: &Rig, id: &str) -> String {
    r.solids.part(&pid(id)).unwrap().as_ref().err().unwrap().to_string()
}

const WALL: f64 = 4000.0 * 200.0 * 2700.0 / 1e6;
const DOOR: f64 = 900.0 * 200.0 * 2100.0 / 1e6;

#[test]
fn a_door_is_taken_out_of_a_wall_and_the_wall_follows_both_drawings() {
    let mut r = wall();
    assert_eq!(seen(&r), ["door", "wall"]);
    assert_eq!(make(&mut r, By::Cut), ["wall"], "the wall alone is made anew");
    assert_eq!(seen(&r), ["wall"], "the door is seen in the wall");
    near(volume(&r), WALL - DOOR);
    assert!(r.shape("wall").apart.is_empty() && r.shape("wall").measures.verified);

    let of_door = |face: Face| Face::Of(pid("door"), Box::new(face));
    let shaped = r.shape("wall");
    for (name, faces) in [
        (side("wall line", 0), 1),
        (Face::Start, 2), // the foot of the wall is in two pieces now
        (Face::End, 1),
        (of_door(side("door line", 1)), 1),
        (of_door(side("door line", 3)), 1),
        (of_door(Face::End), 1),
        (of_door(side("door line", 0)), 0),
    ] {
        assert_eq!(shaped.named(&name).count(), faces, "{name:?}");
    }

    // Each drawing moves it; nothing else is built again.
    let wider =
        |x| Edit::Reshape { sheet: sid("plan"), id: iid("door line"), path: rectangle([1000.0, x], [-50.0, 250.0]) };
    assert_eq!(r.edit(vec![wider(2000.0)]), ["wall"]);
    near(volume(&r), WALL - DOOR * 10.0 / 9.0);
    assert_eq!(r.undo(), ["wall"]);
    near(volume(&r), WALL - DOOR);
    let stood = Definition {
        name: "Wall A".into(),
        places: vec![].into(),
        ..on_plan("", "wall line", 2700.0, vec![with(By::Cut, "door")])
    };
    r.edit(vec![Edit::SetPart { id: pid("wall"), def: stood }]);

    // Without the wall the door is a part of its own again.
    assert_eq!(r.edit(vec![Edit::DeletePart { id: pid("wall") }]), ["door"]);
    assert_eq!(seen(&r), ["door"]);
    assert_eq!(r.held.get(), 1, "nothing else is kept in the kernel");
}

#[test]
fn parts_are_joined_and_what_they_have_in_common_is_left() {
    let mut r = wall();
    make(&mut r, By::Join);
    // The door stands 50 mm out of the wall on both sides.
    near(volume(&r), WALL + 900.0 * 100.0 * 2100.0 / 1e6);
    make(&mut r, By::Common);
    near(volume(&r), DOOR);
    assert_eq!(seen(&r), ["wall"]);
    assert_eq!(r.held.get(), 3, "both parts' own solids and the one made of them");
}

/// Made one at a time, each part first and then what is made of several, they are all there when the book is followed.
#[test]
fn what_is_made_ahead_is_not_made_again() {
    let mut r = wall();
    make(&mut r, By::Join);
    let mut ahead = Solids::new(Box::new(SolidKernel::default()));
    let steps = (0..).take_while(|from| ahead.grow(&r.book, *from, 1)).count();
    assert_eq!(steps, 2, "the wall, the door, and with the last step the two as one");
    ahead.follow(&r.book);
    assert_eq!(ahead.part(&pid("wall")).unwrap().as_ref().unwrap().shape.measures, r.shape("wall").measures);
}

/// A part made with many others is made with one of them at a time, so that no step is long; one that is half made when the book changes is dropped.
#[test]
fn a_part_made_with_several_others_takes_a_step_for_each() {
    let mut r = wall();
    let mut edits: Vec<Edit> = vec![];
    for (i, x) in [2100.0, 2600.0, 3100.0].into_iter().enumerate() {
        let (line, id) = (format!("line {i}"), format!("window {i}"));
        edits.push(add(&line, rectangle([x, x + 300.0], [-50.0, 250.0])));
        edits.push(Edit::AddPart { id: pid(&id), def: on_plan("Window", &line, 900.0, vec![]) });
    }
    r.edit(edits);
    let before = (r.book.clone(), r.held.get());
    let tools = ["door", "window 0", "window 1", "window 2"].map(|of| with(By::Cut, of)).to_vec();
    r.edit(vec![Edit::SetPart { id: pid("wall"), def: on_plan("Wall", "wall line", 2700.0, tools) }]);

    let mut ahead = Rig::new();
    ahead.solids.follow(&before.0);
    assert_eq!(ahead.held.get(), before.1);
    let steps = (0..).take_while(|from| ahead.solids.grow(&r.book, *from, 1)).count() + 1;
    assert_eq!(steps, 5 + 4, "each part's own solid, then each of the four holes");
    let held = ahead.held.get();
    ahead.solids.follow(&r.book);
    assert_eq!((ahead.held.get(), held), (r.held.get(), r.held.get()));
    assert_eq!(ahead.shape("wall").measures, r.shape("wall").measures);

    for some in 1..4 {
        let mut half = Rig::new();
        half.solids.follow(&before.0);
        assert!(half.solids.grow(&r.book, 0, 5 + some));
        half.solids.follow(&before.0);
        assert_eq!(half.held.get(), before.1, "after {some} of the holes");
    }
}

/// The others are taken as they stand in the world, all their places, from the part's first place; its other places show
/// the same solid.
#[test]
fn every_place_of_the_door_is_cut_and_every_place_of_the_wall_shows_it() {
    let mut r = wall();
    let at = |x: f64, y: f64| Frame::plan(Point3::new(x, y, 0.0));
    let door = Definition {
        places: vec![at(100.0, 700.0), at(1500.0, 700.0)].into(),
        ..on_plan("Door", "door line", 2100.0, vec![])
    };
    let wall = Definition {
        places: vec![at(0.0, 700.0), at(0.0, 9000.0)].into(),
        ..on_plan("Wall", "wall line", 2700.0, vec![with(By::Cut, "door")])
    };
    r.edit(vec![Edit::SetPart { id: pid("door"), def: door.clone() }, Edit::SetPart { id: pid("wall"), def: wall }]);
    near(volume(&r), WALL - 2.0 * DOOR);
    // A wall on its side: the frame of the wall is turned, and so is the door as it sees it.
    let turned = |origin| Frame::Plane {
        origin,
        u: ludwig_book::Vec3::new(0.0, 1.0, 0.0),
        v: ludwig_book::Vec3::new(-1.0, 0.0, 0.0),
    };
    let wall = Definition {
        places: vec![turned(Point3::new(0.0, 0.0, 0.0))].into(),
        ..on_plan("Wall", "wall line", 2700.0, vec![with(By::Cut, "door")])
    };
    r.edit(vec![
        Edit::SetPart { id: pid("door"), def: Definition { places: vec![turned(Point3::default())].into(), ..door } },
        Edit::SetPart { id: pid("wall"), def: wall },
    ]);
    near(volume(&r), WALL - DOOR);
}

/// What is kept is cut out all the same, is seen beside what it cuts, and can be used up or kept later (3.21 c).
#[test]
fn a_cutter_that_is_kept_stays_in_sight() {
    let mut r = wall();
    make(&mut r, By::Cut);
    let cut = volume(&r);
    for (kept, want) in [(true, vec!["door", "wall"]), (false, vec!["wall"]), (true, vec!["door", "wall"])] {
        let with = vec![With { kept, ..with(By::Cut, "door") }];
        r.edit(vec![Edit::SetPart { id: pid("wall"), def: on_plan("Wall", "wall line", 2700.0, with) }]);
        assert_eq!(seen(&r), want);
        near(volume(&r), cut);
    }
}

#[test]
fn a_part_that_cannot_be_made_says_which_other_one_is_at_fault() {
    let mut r = wall();
    make(&mut r, By::Cut);
    // Moved clear of the wall, the door takes nothing out: the wall is whole, and that is said.
    let clear =
        Edit::Reshape { sheet: sid("plan"), id: iid("door line"), path: rectangle([1000.0, 1900.0], [500.0, 700.0]) };
    r.edit(vec![clear]);
    near(volume(&r), WALL);
    assert_eq!(r.shape("wall").apart, ["Door"]);
    make(&mut r, By::Common);
    assert!(why(&r, "wall").contains("Wall: what it has in common with Door"), "{}", why(&r, "wall"));
    // A door that has no solid itself.
    r.edit(vec![Edit::Delete { sheet: sid("plan"), id: iid("door line") }]);
    assert!(why(&r, "wall").contains("Door") && why(&r, "wall").contains("door line is gone"), "{}", why(&r, "wall"));
    r.edit(vec![Edit::DeletePart { id: pid("door") }]);
    assert!(why(&r, "wall").contains("that part is gone"), "{}", why(&r, "wall"));
    assert_eq!(r.held.get(), 1);
}

/// The book takes no part made with itself, but two people's changes can meet in one: it is refused and nothing hangs.
#[test]
fn a_circle_of_parts_is_said_and_not_followed_for_ever() {
    let mut r = wall();
    make(&mut r, By::Cut);
    r.book.parts.iter_mut().find(|p| p.meta.id == "door").unwrap().def.with = vec![with(By::Join, "wall")];
    r.follow();
    assert!(!seen(&r).is_empty());
    let said: Vec<String> = seen(&r).iter().map(|id| why(&r, id)).collect();
    assert!(said.iter().any(|s| s.contains("made with itself")), "{said:?}");
}

/// A part made with a part made with a third: a wall, its door, and a slot cut into the door's own shape.
#[test]
fn a_part_is_made_with_one_that_is_made_with_another() {
    let mut r = wall();
    let slot = on_plan("Slot", "slot line", 100.0, vec![]);
    let door = on_plan("Door", "door line", 2100.0, vec![with(By::Cut, "slot")]);
    let id = |s: &str| PartId(s.into());
    // The wall comes first in the book here: order in the book does not matter.
    r.edit(vec![
        add("slot line", rectangle([1000.0, 1900.0], [-60.0, 260.0])),
        Edit::AddPart { id: id("slot"), def: slot },
        Edit::SetPart { id: id("door"), def: door },
    ]);
    make(&mut r, By::Cut);
    near(volume(&r), WALL - 900.0 * 200.0 * 2000.0 / 1e6);
    let sill = Face::Of(pid("slot"), Box::new(Face::End));
    assert_eq!(r.shape("wall").named(&sill).count(), 1, "the sill is the slot's face, by way of the door");
}

/// The wall in two by a line across it: together they are the whole, the door is out of both, and both follow the line.
#[test]
fn a_part_is_split_by_a_line_and_both_halves_follow_it() {
    let mut r = wall();
    let across =
        |x: f64, lean: f64| polyline(&[ludwig_book::Point2::new(x, 90.0), ludwig_book::Point2::new(x + lean, 110.0)]);
    let half = |name: &str, left| Definition {
        finish: Default::default(),
        halves: vec![ludwig_book::model::Half { line: iid("joint"), left }],
        ..on_plan(name, "wall line", 2700.0, vec![with(By::Cut, "door")])
    };
    r.edit(vec![
        add("joint", across(1450.0, 0.0)),
        Edit::SetPart { id: pid("wall"), def: half("Wall", true) },
        Edit::AddPart { id: pid("rest"), def: half("Rest", false) },
    ]);
    assert_eq!(seen(&r), ["wall", "rest"]);
    let volumes = |r: &Rig| ["wall", "rest"].map(|id| r.shape(id).measures.volume_mm3 / 1e6);
    let left = 1450.0 * 200.0 * 2700.0 / 1e6 - DOOR / 2.0;
    let [a, b] = volumes(&r);
    near(a, left);
    near(b, WALL - DOOR - left);
    // Above the door the joint is one face of each half, called after the line.
    let joint = side("joint", 0);
    assert_eq!(["wall", "rest"].map(|id| r.shape(id).named(&joint).count()), [1, 1]);
    assert!(r.shape("wall").measures.max[0] == 1450.0 && r.shape("rest").measures.min[0] == 1450.0);

    let lean = Edit::Reshape { sheet: sid("plan"), id: iid("joint"), path: across(3000.0, 7.0) };
    assert_eq!(r.edit(vec![lean]), ["wall", "rest"], "a leaning line, clear of the door");
    let [a, b] = volumes(&r);
    near(a + b, WALL - DOOR);
    near(a, 3003.5 * 200.0 * 2700.0 / 1e6 - DOOR);

    let clear = Edit::Reshape { sheet: sid("plan"), id: iid("joint"), path: across(5000.0, 0.0) };
    r.edit(vec![clear]);
    near(volume(&r), WALL - DOOR);
    assert!(why(&r, "rest").contains("nothing of the part is on that side"), "{}", why(&r, "rest"));
    r.edit(vec![Edit::Delete { sheet: sid("plan"), id: iid("joint") }]);
    assert!(why(&r, "wall").contains("line joint") && why(&r, "rest").contains("line joint"), "{}", why(&r, "wall"));
    assert_eq!(r.held.get(), 3, "the door, and the wall's own solid for each half");
}

#[test]
fn a_face_reference_survives_a_wider_door_but_refuses_a_second_jamb() {
    let mut r = wall();
    let jamb = Face::Of(pid("door"), Box::new(side("door line", 1)));
    let place = r.part("wall").places[0].id;
    let resolve = |r: &mut Rig, name: &Face| r.solids.face_plane(&pid("wall"), place, name);
    assert!(resolve(&mut r, &Face::Start).is_ok());
    assert_eq!(resolve(&mut r, &jamb).unwrap_err().code, "missing_face");
    make(&mut r, By::Cut);
    assert_eq!(resolve(&mut r, &Face::Start).unwrap_err().code, "ambiguous_face");
    let check = |r: &mut Rig, x| {
        let plane = resolve(r, &jamb).unwrap();
        near(plane.signed_distance(Point3::new(x, 100.0, 1000.0)), 0.0);
        near(plane.normal().vec().x, -1.0);
    };
    check(&mut r, 1900.0);
    r.edit(vec![Edit::Reshape {
        sheet: sid("plan"),
        id: iid("door line"),
        path: rectangle([1000.0, 2000.0], [-50.0, 250.0]),
    }]);
    check(&mut r, 2000.0);
    let mut door = on_plan("Door", "door line", 2100.0, vec![]);
    door.places = vec![Frame::plan(Point3::ORIGIN), Frame::plan(Point3::new(1500.0, 0.0, 0.0))].into();
    r.edit(vec![Edit::SetPart { id: pid("door"), def: door }]);
    assert_eq!(resolve(&mut r, &jamb).unwrap_err().code, "ambiguous_face");
    r.undo();
    check(&mut r, 2000.0);
}

#[test]
fn the_plane_of_a_joined_wall_follows_its_place() {
    use ludwig_book::Vec3;
    let mut r = wall();
    make(&mut r, By::Join);
    let name = side("wall line", 1);
    let id = pid("wall");
    let place = r.part("wall").places[0].id;
    let plane = r.solids.face_plane(&id, place, &name).unwrap();
    near(plane.signed_distance(Point3::new(4000.0, 100.0, 900.0)), 0.0);
    near(plane.normal().vec().x, 1.0);

    let turned = Frame::Plane {
        origin: Point3::new(100.0, 200.0, 300.0),
        u: Vec3::new(0.0, 0.0, 1.0),
        v: Vec3::new(0.0, 1.0, 0.0),
    };
    let def = Definition {
        places: vec![Frame::plan(Point3::ORIGIN), turned].into(),
        ..on_plan("Wall", "wall line", 2700.0, vec![with(By::Join, "door")])
    };
    r.edit(vec![Edit::SetPart { id: id.clone(), def }]);
    let other = r.part("wall").places[1].id;
    let above = r.solids.face_plane(&id, other, &name).unwrap();
    near(above.signed_distance(Point3::new(-800.0, 300.0, 4300.0)), 0.0);
    near(above.normal().vec().z, 1.0);
    assert_eq!(r.solids.face_plane(&id, place, &name), Ok(plane));
    r.undo();
    assert_eq!(r.solids.face_plane(&id, other, &name).unwrap_err().code, "no_place");
}
