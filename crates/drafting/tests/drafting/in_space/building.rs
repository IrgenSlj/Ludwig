//! Building types in the model. The first size is ready, and a later one changes only the next part.
use super::*;
use ludwig_book::Vec3;
use ludwig_book::frame::Frame;
use ludwig_book::model::Anchor;
use ludwig_sketchbook::pad::Command;

#[test]
fn two_picks_make_a_wall_of_the_same_type_as_a_call() {
    let mut r = posts();
    run(&mut r, "types");
    corner(&mut r, [0., 1000., 0.]);
    sight(&mut r, [4000., 1000., 0.], true, false);
    assert_eq!(r.pad.space().unwrap().edges.len(), 12);
    corner(&mut r, [4000., 1000., 0.]);
    let first = part(&r, "Wall").def.clone();
    assert_eq!(first.how, How::Depth(2700.));
    let id = first.about.part_type.clone().unwrap();
    let bounds = |r: &Rig, index: usize| {
        let p = &r.pad.book().parts[index];
        let item = r.pad.book().sheet(&p.def.of).unwrap().item(&p.def.outline).unwrap();
        let ludwig_book::model::Body::Path(p) = &item.body else { panic!("outline") };
        ludwig_math::interval::Box2::around(p.path.spans().map(|s| s.to())).unwrap()
    };
    let rows = ludwig_book::list::rows(r.pad.book(), &None.into());
    assert!(rows.iter().any(|row| row[0] == "Post" && row[1] == "4"), "{rows:?}");
    assert!(rows.iter().any(|row| row[0] == "Wall" && row[1] == "1"), "{rows:?}");
    let wall = bounds(&r, 1);
    assert_eq!(wall.min, Point2::new(0., 900.));
    assert_eq!(wall.max, Point2::new(4000., 1100.));
    call(&mut r, "types", r#"{"base":[0,2000],"target":[4000,2000],"sizes_mm":[250,3000]}"#);
    call(&mut r, "types", r#"{"base":[0,3000],"target":[4000,3000]}"#);
    assert_eq!(r.pad.book().parts[1].def, first);
    for i in [2, 3] {
        assert_eq!(r.pad.book().parts[i].def.how, How::Depth(3000.));
        assert_eq!(r.pad.book().parts[i].def.about.part_type.as_ref(), Some(&id));
        assert_eq!(bounds(&r, i).max.y - bounds(&r, i).min.y, 250.);
    }
    assert_eq!(r.pad.book().part_types.len(), 1);
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(
        r.pad.book().part_type(&id).unwrap().def.size,
        ludwig_book::types::Size::Wall { thickness: 200., height: 2700. }
    );
}

#[test]
fn the_next_wall_uses_the_project_size_even_after_a_call() {
    let mut r = posts();
    run(&mut r, "types");
    r.cmd(r#"{"do":"typed","text":"thickness=330"}"#);
    corner(&mut r, [0., 1000., 0.]);
    corner(&mut r, [4000., 1000., 0.]);
    let size = |r: &Rig| r.pad.book().part_types[0].def.size;
    use ludwig_book::types::Size;
    assert_eq!(size(&r), Size::Wall { thickness: 330., height: 2700. });
    run(&mut r, "select");
    call(&mut r, "types", r#"{"base":[0,2000],"target":[4000,2000],"sizes_mm":[250,3000]}"#);
    run(&mut r, "types");
    corner(&mut r, [0., 3000., 0.]);
    corner(&mut r, [4000., 3000., 0.]);
    assert_eq!(size(&r), Size::Wall { thickness: 250., height: 3000. });
    assert_eq!(r.pad.book().parts[3].def.how, How::Depth(3000.));
}

#[test]
fn each_building_type_makes_an_ordinary_solid_by_hand_and_call() {
    use ludwig_book::about::Role;
    for (n, (element, role)) in [
        ("wall", Role::Wall),
        ("slab", Role::Slab),
        ("beam", Role::Beam),
        ("column", Role::Column),
        ("roof", Role::Roof),
        ("finish", Role::Covering),
    ]
    .into_iter()
    .enumerate()
    {
        let mut r = posts();
        run(&mut r, "types");
        for _ in 0..n {
            r.cmd(r#"{"do":"cycle"}"#);
        }
        corner(&mut r, [250., 500., 0.]);
        let target = if element == "column" {
            ""
        } else {
            corner(&mut r, [3750., 2000., 0.]);
            r#","target":[3750,2000]"#
        };
        let mut called = posts();
        call(&mut called, "types", &format!(r#"{{"element":"{element}","base":[250,500]{target}}}"#));
        let p = &r.pad.book().parts[1].def;
        assert_eq!(p.about.role, Some(role));
        assert_eq!(*p, called.pad.book().parts[1].def, "{element}");
    }
}

#[test]
fn a_type_keeps_its_layer_until_that_layer_is_deleted() {
    let mut r = posts();
    r.cmd(r#"{"do":"new_layer","name":"Outside"}"#);
    let outside = r.pad.book().layer_named("Outside", None).unwrap().id();
    run(&mut r, "types");
    corner(&mut r, [0., 1000., 0.]);
    corner(&mut r, [4000., 1000., 0.]);
    run(&mut r, "select");
    assert_eq!(r.pad.book().part_types[0].def.layer, Some(outside.clone()));
    r.cmd(r#"{"do":"new_layer","name":"Inside"}"#);
    let inside = r.pad.book().layer_named("Inside", None).unwrap().id();
    call(&mut r, "types", r#"{"base":[0,2000],"target":[4000,2000]}"#);
    assert_eq!(r.pad.book().parts[2].def.about.layer.as_ref(), Some(&outside));
    r.cmd(&format!(r#"{{"do":"set_layer","layer":"{}","hidden":true}}"#, outside.0));
    let request = Request {
        id: "types".into(),
        args: json::parse(r#"{"base":[0,3000],"target":[4000,3000]}"#).unwrap(),
        checks: vec![],
        layer: None,
    };
    assert!(r.pad.propose(request).is_err(), "an invisible wall cannot be proposed");
    r.cmd(&format!(r#"{{"do":"delete_layer","layer":"{}"}}"#, outside.0));
    run(&mut r, "types");
    corner(&mut r, [0., 3000., 0.]);
    corner(&mut r, [4000., 3000., 0.]);
    assert_eq!(r.pad.book().parts.len(), 4, "{}", notice(&mut r));
    let book = r.pad.book();
    assert_eq!(book.part_types[0].def.layer.as_ref(), Some(&inside));
    assert_eq!(book.parts[3].def.about.layer.as_ref(), Some(&inside));
    assert_eq!(book.parts[3].def.about.material, book.part_types[0].def.material);
}

/// A type's size is for the next wall: one made thinner stays of its type, and the answer says that they differ.
#[test]
fn a_wall_made_thinner_says_that_it_is_not_as_its_type() {
    let mut r = posts();
    call(&mut r, "types", r#"{"base":[0,1000],"target":[4000,1000]}"#);
    let of = part(&r, "Wall").def.outline.0.clone();
    let notes = |r: &mut Rig, span: usize| {
        let ask = format!(r#"{{"edges":[{{"item":"{of}","span":{span}}}],"by":-50}}"#);
        let proposal = r.pad.call("move_edge", &json::parse(&ask).unwrap(), vec![]).unwrap();
        proposal.notes.clone()
    };
    assert_eq!(notes(&mut r, 2), ["Wall is no longer 200 mm wide, as its type Wall is"]);
    assert!(notes(&mut r, 1).is_empty(), "shorter, it is as wide as before");
}

/// A stair starts at the height of the place that is picked, as a box does: on a platform it stands on that, and climbs from there.
#[test]
fn a_stair_stands_on_what_its_foot_is_picked_on() {
    let low = |r: &Rig| {
        let stair = r.pad.book().parts.iter().rfind(|p| !p.meta.deleted && p.def.name.starts_with("Stair")).unwrap();
        let tops = stair.def.places.iter().map(|p| p.frame.to_world(Point2::default()).unwrap().z);
        tops.min_by(f64::total_cmp).unwrap()
    };
    let mut feet = Vec::new();
    for high in [0., 500.] {
        let mut r = posts();
        run(&mut r, "stair");
        corner(&mut r, [3000., 0., high]);
        sight(&mut r, [3000., 4000., 0.], false, false);
        assert!(r.pad.space().is_some_and(|s| !s.edges.is_empty()), "it shows before the click");
        tap(&mut r, [3000., 4000., 0.]);
        feet.push(low(&r));
    }
    assert_eq!(feet[1] - feet[0], 500.);
}

/// Begun in a section it takes the floor plan by itself, says so, and is made by the next two clicks (V428).
#[test]
fn a_stair_begun_in_a_section_goes_on_in_the_plan() {
    let mut r = posts();
    let mut book = r.pad.book().clone();
    let sill = book.sheets.iter_mut().find(|s| s.id().0 == "sill").unwrap();
    let [u, v] = [Vec3::new(1., 0., 0.), Vec3::new(0., 0., 1.)];
    let frame = Frame::Plane { origin: Point3::default(), u, v };
    sill.head.anchor = Anchor::View { view: "front".into(), frame };
    r.pad.command(Command::Load { book: book.to_json() }).unwrap();
    r.cmd(r#"{"do":"in_view","space":false}"#);
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    let had = r.pad.book().parts.len();
    run(&mut r, "stair");
    assert_eq!(r.pad.chrome().current, "stair");
    assert_ne!(r.pad.active_sheet().0, "sill", "a section holds no stair");
    let said = notice(&mut r);
    assert!(said.contains("Stair") && said.contains("in hand now"), "{said}");
    r.tap(Point2::new(3000., 0.));
    r.tap(Point2::new(3000., 4000.));
    assert!(r.pad.book().parts.len() > had, "{}", notice(&mut r));
}

/// Of two plans it takes the one that was in hand last, and not the first of the book (V440).
#[test]
fn a_stair_begun_in_a_section_goes_to_the_plan_in_hand_last() {
    for last in ["low", "high"] {
        let mut r = posts();
        let mut book = r.pad.book().clone();
        let sill = book.sheets.iter_mut().find(|s| s.id().0 == "sill").unwrap();
        let [u, v] = [Vec3::new(1., 0., 0.), Vec3::new(0., 0., 1.)];
        let frame = Frame::Plane { origin: Point3::default(), u, v };
        sill.head.anchor = Anchor::View { view: "front".into(), frame };
        r.pad.command(Command::Load { book: book.to_json() }).unwrap();
        r.cmd(r#"{"do":"in_view","space":false}"#);
        r.cmd(r#"{"do":"select","sheet":"frame"}"#);
        r.cmd(r#"{"do":"new_figure","name":"Upper"}"#);
        let upper = r.pad.active_sheet().0.clone();
        assert_ne!(upper, "frame");
        let last = if last == "low" { "frame".to_owned() } else { upper };
        for sheet in ["frame", &last, "sill"] {
            r.cmd(&format!(r#"{{"do":"select","sheet":"{sheet}"}}"#));
        }
        run(&mut r, "stair");
        let said = notice(&mut r);
        assert_eq!(r.pad.active_sheet().0, last, "{said}");
    }
}
