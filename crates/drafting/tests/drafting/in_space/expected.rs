//! Copy, Split and Move edge the way a hand expects them, in the model as on a drawing (V440, V444).
use super::*;
use ludwig_book::model::PartId;

/// The posts and a box beside them, from 0,1000 to 2000,2000, its outline drawn in the plan; and its id.
fn boxed() -> (Rig, PartId) {
    let mut r = posts();
    call(&mut r, "rectangle", r#"{"corners":[[0,1000],[2000,2000]]}"#);
    let id = r.sheet().live().last().unwrap().meta.id.clone();
    call(&mut r, "extrude", &format!(r#"{{"outline":"{id}","depth":500,"holes":[],"name":"Box"}}"#));
    let id = part(&r, "Box").id();
    (r, id)
}

#[test]
fn three_copies_are_one_undo_once_copy_is_done() {
    let mut r = posts();
    run(&mut r, "copy");
    take(&mut r, 3);
    corner(&mut r, [6000.0, 0.0, 0.0]);
    for x in [7000.0, 8000.0, 9000.0, 9500.0] {
        corner(&mut r, [x, 0.0, 0.0]);
    }
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(stands(&r).len(), 7, "the last one alone");
    enter(&mut r);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(stands(&r).len(), 4);
}

#[test]
fn two_places_split_a_box() {
    let (mut r, id) = boxed();
    run(&mut r, "split");
    r.cmd(&format!(r#"{{"do":"part","part":"{}"}}"#, id.0));
    corner(&mut r, [1000.0, 900.0, 0.0]);
    corner(&mut r, [1000.0, 2100.0, 0.0]);
    let halves: Vec<_> = r.pad.book().parts.iter().filter(|p| p.def.name.starts_with("Box")).collect();
    assert_eq!(halves.len(), 2, "{:?}", r.pad.chrome().notice);
    assert!(halves.iter().all(|p| p.def.halves.len() == 1));
    r.cmd(r#"{"do":"undo"}"#);
    assert!(part(&r, "Box").def.halves.is_empty());
}

#[test]
fn a_typed_distance_moves_an_edge_outward() {
    let (mut r, id) = boxed();
    run(&mut r, "move_edge");
    corner(&mut r, [2000.0, 1500.0, 0.0]);
    typed(&mut r, "100");
    let outline = r.pad.book().part(&id).unwrap().def.outline.clone();
    let Body::Path(p) = &r.sheet().item(&outline).unwrap().body else { panic!("an outline") };
    let right = p.path.spans().map(|s| s.to().x).fold(0.0, f64::max);
    assert_eq!(right, 2100.0, "{:?}", r.pad.chrome().notice);
}
