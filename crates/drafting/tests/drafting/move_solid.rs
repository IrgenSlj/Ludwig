//! Solids moved, turned and copied (OC10a): one, several or all of a name, by hand and by one call. The
//! lines of one go along (V224), what a solid is made with goes along, and a copy is a solid of its own under a name of its own.

mod outline_alone;

use crate::rig::Rig;
use crate::rig::framed::{framed, sid};
use ludwig_book::frame::Frame;
use ludwig_book::hit::Shape;
use ludwig_book::json;
use ludwig_book::model::{Body, ItemId, Part};
use ludwig_book::part::How;
use ludwig_book::{Point2, Point3, Vec2};
use ludwig_sketchbook::pad::{Request, Steps};

fn propose(r: &mut Rig, row: &str, args: &str) -> Result<(), String> {
    let ask = Request { id: row.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    r.pad.propose(ask).map(|_| ()).map_err(|e| e.to_string())
}

fn commit(r: &mut Rig) {
    let id = r.pad.proposal().unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
}

/// Runs the row and says what it told the person.
fn call(r: &mut Rig, row: &str, args: &str) -> String {
    propose(r, row, args).unwrap();
    let said = r.pad.proposal().unwrap().summary(row, "Frame");
    commit(r);
    said
}

fn live(r: &Rig) -> Vec<&Part> {
    r.pad.book().parts.iter().filter(|p| !p.meta.deleted).collect()
}

fn names(r: &Rig) -> Vec<&str> {
    live(r).iter().map(|p| &*p.def.name).collect()
}

/// Two points of an outline, by which a motion of it is told.
fn ends(r: &Rig, outline: &ItemId) -> Option<[Point2; 2]> {
    let item = r.pad.book().sheet(&sid("frame")).unwrap().item(outline)?;
    let Body::Path(p) = &item.body else { panic!("a path") };
    let first = &p.path.curves()[0];
    Some([0.0, 0.5].map(|t| item.place.apply(first.at(t))))
}

/// Where what was drawn at the figure's origin and 100 along it stands, in one place of the `n`-th solid of a [`rig`].
fn stands_at(r: &Rig, n: usize, place: usize) -> [Point3; 2] {
    let def = &live(r)[n].def;
    let [now, end] = ends(r, &def.outline).unwrap();
    let [was, to] = ends(&rig(), &def.outline).unwrap_or([now, end]);
    let (d, e) = (to - was, end - now);
    let turn = Vec2::new(d.dot(e), d.cross(e)) * (1.0 / d.dot(d));
    let carried = |p: Point2| now + (p - was) * turn.x + (p - was).perp() * turn.y;
    [0.0, 100.0].map(|x| def.places[place].frame.to_world(carried(Point2::new(x, 0.0))).unwrap())
}

fn stands(r: &Rig, n: usize) -> [Point3; 2] {
    stands_at(r, n, 0)
}

/// Where the middle of the `n`-th solid, a round one, stands: a turn of it shows by that alone.
fn middle(r: &Rig, n: usize) -> Point3 {
    let def = &live(r)[n].def;
    let round = r.pad.book().sheet(&sid("frame")).unwrap().item(&def.outline).unwrap();
    let b = Shape::of(r.pad.book(), round).bounds().unwrap();
    def.places[0].frame.to_world(b.min + (b.max - b.min) * 0.5).unwrap()
}

fn at(x: f64, y: f64) -> [Point3; 2] {
    [Point3::new(x, y, 0.0), Point3::new(x + 100.0, y, 0.0)]
}

fn near(got: [Point3; 2], want: [Point3; 2]) {
    assert!(got.iter().zip(want).all(|(a, b)| a.distance(b) < 1e-9), "{got:?} {want:?}");
}

fn lines(r: &Rig) -> String {
    let sheet = r.pad.book().sheet(&sid("frame")).unwrap();
    format!("{:?}", sheet.live().map(|i| (&i.meta.id, &i.body, &i.place)).collect::<Vec<_>>())
}

/// A leaf 1200 by 1450, cut by a round hole, and two posts beside it that have one name.
fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"sheet_state","sheet":"sill","hidden":true}"#);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    call(&mut r, "extrude", r#"{"outline":"outline","depth":90,"holes":[],"name":"Leaf"}"#);
    for (x, name) in [(600.0, "Hole"), (2000.0, "Post"), (3000.0, "Post")] {
        call(&mut r, "circle", &format!(r#"{{"center":[{x},0],"radius":50}}"#));
        let round = r.pad.book().sheet(&sid("frame")).unwrap().live().last().unwrap().meta.id.clone();
        call(&mut r, "extrude", &format!(r#"{{"outline":"{round}","depth":500,"name":"{name}"}}"#));
    }
    let (leaf, hole) = (live(&r)[0].id(), live(&r)[1].id());
    call(&mut r, "subtract", &format!(r#"{{"part":"{}","with":["{}"]}}"#, leaf.0, hole.0));
    r
}

#[test]
fn a_call_moves_solids_by_name_with_what_they_are_made_with_and_their_lines() {
    let mut r = rig();
    let before = lines(&r);
    let said = call(&mut r, "move", r#"{"parts":["Leaf","Post"],"base":[0,0],"target":[500,-20]}"#);
    assert!(said.contains("moves 3 solids: Leaf, Post"), "{said}");
    assert!(said.contains("changes 4 solids") && !said.contains("changes the solid"), "told in one breath: {said}");
    assert_eq!(names(&r), ["Leaf", "Hole", "Post", "Post"]);
    for n in 0..4 {
        near(stands(&r, n), at(500.0, -20.0));
    }
    assert_eq!(ends(&r, &ItemId("outline".into())).unwrap()[0], Point2::new(500.0, -20.0));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(lines(&r), before);
    near(stands(&r, 0), at(0.0, 0.0));
}

#[test]
fn a_copy_is_solids_of_their_own_under_a_name_of_their_own() {
    let mut r = rig();
    let leaf = live(&r)[0].id().0;
    call(&mut r, "describe", &format!(r#"{{"part":"{leaf}","number":"D-04","role":"door"}}"#));
    let before = lines(&r);
    let said = call(&mut r, "copy", r#"{"parts":["Leaf","Post"],"base":[0,0],"target":[0,5000]}"#);
    assert!(said.contains("copies 3 solids: Leaf, Post"), "{said}");
    assert_eq!(names(&r)[4..], ["Hole copy", "Leaf copy", "Post copy", "Post copy"]);
    let all = live(&r);
    assert_eq!(all[5].def.with[0].part, all[4].id(), "the copy is cut by the copy of the hole");
    assert_eq!(all[0].def.with[0].part, all[1].id(), "and the leaf by its own");
    assert_eq!((all[5].def.about.number.as_deref(), all[5].def.about.role), (None, all[0].def.about.role));
    assert_eq!(all[0].def.about.number.as_deref(), Some("D-04"));
    for n in 0..4 {
        near(stands(&r, n), at(0.0, 0.0));
        near(stands(&r, n + 4), at(0.0, 5000.0));
    }
    assert_eq!(lines(&r), before);
    call(&mut r, "copy", r#"{"parts":["Post"],"base":[0,0],"target":[0,9000]}"#);
    assert_eq!(names(&r)[8..], ["Post copy 2", "Post copy 2"]);
}

/// A small model drew the missing beam as a rectangle and said it was done, three times of three (OC11e).
#[test]
fn an_outline_left_flat_among_solids_is_told() {
    let mut r = rig();
    let flat = "flat, where most outlines here make solids (Leaf, Hole, Post): extrude makes it one";
    let ask = r#"{"id":"rectangle","args":{"corners":[[4000,0],[5000,200]]}"#;
    // For the program alone, which reads it once (V463): it is no part of the line for the person.
    let told = |r: &mut Rig, asked: &str| {
        let made = r.pad.propose_steps(&json::from_str::<Steps>(asked).unwrap()).unwrap();
        assert!(!made.summary("rectangle", "Frame").contains("flat"));
        made.hints.iter().map(|h| h.says.clone()).collect::<Vec<_>>()
    };
    let steps = |r: &mut Rig, then: &str| told(r, &format!("{ask}{then}}}"));
    assert_eq!(steps(&mut r, ""), [flat]);
    let said = steps(&mut r, r#","then":[{"id":"extrude","args":{"outline":"step:0","depth":300,"name":"Beam"}}]"#);
    assert_eq!(said, [""; 0], "it is made a solid in the same step");
    let line = r#"{"id":"line","args":{"refs":[[4000,0],[5000,0]]}}"#;
    assert_eq!(told(&mut r, line), [""; 0], "a line is no outline");
    // Where as many lie flat, that is how this figure is drawn.
    for n in 1..4 {
        let args = format!(r#"{{"corners":[[4000,{n}000],[5000,{n}200]]}}"#);
        assert_eq!(told(&mut r, &format!(r#"{{"id":"rectangle","args":{args}}}"#)), [flat]);
        call(&mut r, "rectangle", &args);
    }
    assert_eq!(told(&mut r, r#"{"id":"circle","args":{"center":[7000,0],"radius":50}}"#), [""; 0]);
}

/// The outlines of the solids, in their order.
fn outlines(r: &Rig) -> Vec<String> {
    live(r).iter().map(|p| p.def.outline.0.clone()).collect()
}

#[test]
fn a_copied_outline_has_a_solid_of_its_own_however_it_is_copied() {
    let mut r = rig();
    let post = outlines(&r)[2].clone();
    let rows = [
        ("copy", r#""base":[0,0],"target":[0,5000]"#),
        ("mirror", r#""base":[0,900],"target":[100,900],"copy":true"#),
        ("array", r#""columns":2,"rows":1,"spacing":[900,0]"#),
    ];
    for (row, how) in rows {
        let said = call(&mut r, row, &format!(r#"{{"items":["{post}"],{how}}}"#));
        assert!(said.contains("its solid is copied too: Post"), "{row}: {said}");
        assert_eq!(names(&r)[4..], ["Post copy"], "{row}");
        assert!(!outlines(&r)[..4].contains(&outlines(&r)[4]), "{row}: it is made from the copied outline");
        near(stands(&r, 4), at(0.0, 0.0));
        r.cmd(r#"{"do":"undo"}"#);
        assert_eq!(live(&r).len(), 4, "{row}: one step back has both away");
    }
    let said = call(&mut r, "move", &format!(r#"{{"items":["{post}"],"base":[0,0],"target":[0,5000]}}"#));
    assert!(!said.contains("copied") && live(&r).len() == 4, "{said}");
}

#[test]
fn a_solid_comes_along_with_all_it_is_made_from_or_the_answer_says_that_it_stays() {
    let mut r = rig();
    let [leaf, hole] = [0, 1].map(|n| outlines(&r)[n].clone());
    let to = r#""base":[0,0],"target":[0,5000]"#;
    let said = call(&mut r, "copy", &format!(r#"{{"items":["{leaf}"],{to}}}"#));
    assert!(said.contains("not copied, for it is made from more than these: Leaf"), "{said}");
    assert!(said.contains("copy takes `parts`"), "{said}");
    assert_eq!(live(&r).len(), 4);
    r.cmd(r#"{"do":"undo"}"#);
    let said = call(&mut r, "copy", &format!(r#"{{"items":["{leaf}","{hole}"],{to}}}"#));
    assert!(said.contains("their solids are copied too: Leaf, Hole"), "{said}");
    assert_eq!(names(&r)[4..], ["Hole copy", "Leaf copy"]);
    assert_eq!(live(&r)[5].def.with[0].part, live(&r)[4].id(), "the copy is cut by the copy of the hole");
}

/// The [`rig`] with a post turned a quarter as well, both split by a line: the post's outline, the axis and that line.
fn bent() -> (Rig, [String; 3]) {
    let mut r = rig();
    let last = |r: &Rig| r.pad.book().sheet(&sid("frame")).unwrap().live().last().unwrap().meta.id.clone();
    let post = outlines(&r)[2].clone();
    call(&mut r, "line", r#"{"refs":[[1500,-400],[1500,400]]}"#);
    let axis = last(&r);
    call(&mut r, "line", r#"{"refs":[[2000,-400],[2000,400]]}"#);
    let cut = last(&r);
    let about = format!(r#""axis":{{"item":"{axis}","span":0}}"#);
    call(&mut r, "revolve", &format!(r#"{{"outline":"{post}",{about},"degrees":90,"name":"Bend"}}"#));
    let id = live(&r)[2].id().0;
    call(&mut r, "split", &format!(r#"{{"part":"{id}","by_line":"{cut}","name":"Rest"}}"#));
    (r, [post, axis, cut])
}

/// Seen in a mirror, a solid turned a quarter goes round the other way, and the half that was left of a line is right of it.
#[test]
fn a_mirrored_copy_is_the_mirror_image_of_a_turned_and_of_a_split_solid() {
    let (mut r, [post, axis, cut]) = bent();
    let to = r#""base":[0,900],"target":[100,900],"copy":true"#;
    let said = call(&mut r, "mirror", &format!(r#"{{"items":["{post}","{axis}","{cut}"],{to}}}"#));
    assert!(said.contains("their solids are copied too: Post, Bend, Rest"), "{said}");
    let def = |name: &str| live(&r).into_iter().find(|p| p.def.name == name).unwrap().def.clone();
    assert_eq!(names(&r)[6..], ["Post copy", "Bend copy", "Rest copy"]);
    for (name, was) in [("Post copy", true), ("Rest copy", false)] {
        let half = &def(name).halves[0];
        assert!(half.left != was && half.line.0 != cut, "{name}: {half:?}");
    }
    let bend = def("Bend copy");
    let How::Turn(turn) = &bend.how else { panic!("{:?}", bend.how) };
    assert!(turn.degrees == -90.0 && turn.about.item.0 != axis, "{turn:?}");
}

#[test]
fn mirrored_lines_that_are_not_copied_make_the_mirror_image_too() {
    let (mut r, [post, axis, cut]) = bent();
    let sides = |r: &Rig| -> Vec<bool> { live(r).iter().flat_map(|p| &p.def.halves).map(|h| h.left).collect() };
    let was = sides(&r);
    let to = r#""base":[0,900],"target":[100,900]"#;
    call(&mut r, "mirror", &format!(r#"{{"items":["{post}","{axis}","{cut}"],{to}}}"#));
    assert_eq!(sides(&r), was.iter().map(|left| !left).collect::<Vec<_>>());
    let bend = live(&r).into_iter().find(|p| p.def.name == "Bend").unwrap();
    let How::Turn(turn) = &bend.def.how else { panic!("{:?}", bend.def.how) };
    assert_eq!(turn.degrees, -90.0);
}

#[test]
fn solids_turn_about_a_point_or_about_their_own_middle() {
    let mut r = rig();
    let said = call(&mut r, "rotate", r#"{"parts":["Leaf"],"degrees":180}"#);
    assert!(said.contains("turns 1 solid: Leaf"), "{said}");
    near(stands(&r, 0), [Point3::new(1200.0, 1450.0, 0.0), Point3::new(1100.0, 1450.0, 0.0)]);
    r.cmd(r#"{"do":"undo"}"#);
    // The posts reach from 1950 to 3050 and from -50 to 50.
    call(&mut r, "rotate", r#"{"parts":["Post"],"degrees":90}"#);
    assert!(middle(&r, 2).distance(Point3::new(2500.0, -500.0, 0.0)) < 1e-9);
    r.cmd(r#"{"do":"undo"}"#);
    call(&mut r, "rotate", r#"{"parts":["Post"],"base":[0,0],"degrees":90}"#);
    assert!(middle(&r, 3).distance(Point3::new(0.0, 3000.0, 0.0)) < 1e-9);
    assert!(propose(&mut r, "rotate", r#"{"items":["outline"],"degrees":90}"#).unwrap_err().contains("base"));
}

#[test]
fn a_solid_keeps_every_place_and_its_height() {
    let mut r = rig();
    let post = live(&r)[2].id().0;
    call(&mut r, "array", &format!(r#"{{"part":"{post}","columns":3,"rows":1,"spacing":[1000,0]}}"#));
    let ids = |r: &Rig| live(r)[2].def.places.iter().map(|p| p.id).collect::<Vec<_>>();
    let had = ids(&r);
    call(&mut r, "move", &format!(r#"{{"parts":["{post}"],"base":[0,0],"target":[7,0]}}"#));
    assert_eq!(ids(&r), had);
    for (place, x) in [7.0, 1007.0, 2007.0].into_iter().enumerate() {
        near(stands_at(&r, 2, place), at(x, 0.0));
    }
    near(stands(&r, 3), at(0.0, 0.0));
    assert!(matches!(live(&r)[2].def.places[0].frame, Frame::Plane { .. }));
}

#[test]
fn what_cannot_be_is_refused_and_says_what_to_do() {
    let mut r = rig();
    for (row, args, why) in [
        (
            "rotate",
            r#"{"parts":["Leaf"],"items":["outline"],"base":[0,0],"axis_points":[[0,0,0],[0,0,1]],"degrees":90}"#,
            "base or axis_points",
        ),
        ("move", r#"{"base":[0,0],"target":[1,0]}"#, "`items`, or `parts`"),
        ("move", r#"{"parts":["Wall"],"base":[0,0],"target":[1,0]}"#, "there are Leaf, Hole, Post (2)"),
        ("copy", r#"{"parts":[],"base":[0,0],"target":[1,0]}"#, "name a solid"),
        ("rotate", r#"{"parts":["Leaf"],"degrees":360}"#, "full turn"),
        ("mirror", r#"{"parts":["Leaf"],"base":[0,0],"target":[0,0]}"#, "distinct points"),
    ] {
        let said = propose(&mut r, row, args).unwrap_err();
        assert!(said.contains(why), "{row} {args}: {said}");
    }
    // The hole is taken out of a post too: it cannot go with the leaf alone, but goes when it is named itself.
    let (hole, post) = (live(&r)[1].id().0, live(&r)[2].id().0);
    call(&mut r, "subtract", &format!(r#"{{"part":"{post}","with":["{hole}"]}}"#));
    let said = propose(&mut r, "move", r#"{"parts":["Leaf"],"base":[0,0],"target":[1,0]}"#).unwrap_err();
    assert!(said.contains("Hole also shapes Post"), "{said}");
    call(&mut r, "move", r#"{"parts":["Leaf","Hole"],"base":[0,0],"target":[1,0]}"#);
}

#[test]
fn delete_solid_takes_several_by_id_or_by_name() {
    let mut r = rig();
    let said = call(&mut r, "delete_solid", r#"{"parts":["Post","Hole"]}"#);
    assert_eq!(names(&r), ["Leaf"]);
    assert!(said.contains("removes 3 solids") && said.contains("makes Leaf without Hole"), "{said}");
    r.cmd(r#"{"do":"undo"}"#);
    call(&mut r, "delete_solid", r#"{"parts":["Leaf","Hole"]}"#);
    assert_eq!(names(&r), ["Post", "Post"], "what goes itself lets go of nothing first");
    let both = propose(&mut r, "delete_solid", r#"{"part":"x","parts":["Post"]}"#).unwrap_err();
    assert!(both.contains("`part`, or `parts`"), "{both}");
}

#[test]
fn turned_copied_and_the_copy_without_its_posts_is_one_call() {
    let mut r = rig();
    let steps = r#"{"id":"rotate","args":{"parts":["Leaf","Post"],"degrees":90},"then":[
        {"id":"copy","args":{"parts":["Leaf","Post"],"base":[0,0],"target":[6000,0]}},
        {"id":"delete_solid","args":{"parts":["step:1.2","step:1.3"]}}]}"#;
    r.pad.propose_steps(&json::from_str::<Steps>(steps).unwrap()).unwrap();
    commit(&mut r);
    assert_eq!(names(&r), ["Leaf", "Hole", "Post", "Post", "Hole copy", "Leaf copy"]);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(names(&r).len(), 4);
}

#[test]
fn by_hand_the_solids_of_what_is_selected_go_as_a_call_moves_them() {
    let (mut r, mut typed) = (rig(), rig());
    call(&mut typed, "move", r#"{"parts":["Leaf"],"base":[0,0],"target":[300,400]}"#);
    r.pick(Point2::new(1200.0, 700.0));
    r.cmd(r#"{"do":"pick","tool":"move"}"#);
    r.cmd(r#"{"do":"cycle"}"#);
    r.pick(Point2::new(5000.0, 5000.0));
    r.pick(Point2::new(5300.0, 5400.0));
    assert_eq!((stands(&r, 0), stands(&r, 1)), (stands(&typed, 0), stands(&typed, 1)));
    assert_eq!(lines(&r), lines(&typed));
}

#[test]
fn by_hand_a_solid_picked_in_3d_is_copied_and_turned() {
    let mut r = rig();
    let before = lines(&r);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    let posts: Vec<String> = live(&r)[2..].iter().map(|p| p.id().0).collect();
    r.cmd(r#"{"do":"run","id":"copy"}"#);
    for post in &posts {
        r.cmd(&format!(r#"{{"do":"part","part":"{post}"}}"#));
    }
    r.cmd(r#"{"do":"finish"}"#);
    r.pick(Point2::new(5000.0, 5000.0));
    r.pick(Point2::new(5000.0, 6000.0));
    assert_eq!(names(&r)[4..], ["Post copy", "Post copy"]);
    near(stands(&r, 5), at(0.0, 1000.0));
    r.cmd(r#"{"do":"run","id":"rotate"}"#);
    r.cmd(&format!(r#"{{"do":"part","part":"{}"}}"#, posts[0]));
    r.cmd(&format!(r#"{{"do":"part","part":"{}"}}"#, posts[1]));
    r.cmd(&format!(r#"{{"do":"part","part":"{}"}}"#, posts[1]));
    r.cmd(r#"{"do":"finish"}"#);
    r.pick(Point2::new(5000.0, 5000.0));
    r.cmd(r#"{"do":"typed","text":"180"}"#);
    // The place picked is the pixel's, a few mm off in this view.
    let foot = middle(&r, 2);
    assert!(foot.distance(Point3::new(8000.0, 10000.0, 0.0)) < 30.0, "half a turn: {foot:?}");
    near(stands(&r, 3), at(0.0, 0.0));
    assert_ne!(lines(&r), before, "its line went along");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(lines(&r), before, "and a copy moves none");
}

#[test]
fn mirror_keeps_a_link_to_the_leaf_and_its_one_hole() {
    let mut r = rig();
    let before = live(&r)[0].def.clone();
    let to = r#"{"parts":["Leaf"],"base":[5000,0],"target":[5000,100],"copy":true}"#;
    call(&mut r, "mirror", to);
    assert_eq!(names(&r), ["Leaf", "Hole", "Post", "Post"]);
    let leaf = &live(&r)[0].def;
    assert_eq!(leaf.with, before.with);
    assert_eq!(leaf.places.len(), 2);
    assert_eq!(live(&r)[1].def.places.len(), 1);
    let at = &leaf.places[1];
    let (p, x, _, z) = at.pose.axes().unwrap();
    assert_eq!(p.x, 10000.0);
    assert_eq!((x.x, z.z), (-1.0, 1.0));
    let remove = format!(r#"{{"parts":["Leaf"],"place":{}}}"#, leaf.places[0].id.0);
    call(&mut r, "delete_solid", &remove);
    for part in &live(&r)[..2] {
        assert_eq!(part.def.places.len(), 1);
        assert!(part.def.places[0].pose.mirrored);
        assert_eq!(part.def.places[0].pose.axes().unwrap().0.x, 10000.0);
    }
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(live(&r)[0].def, before);
}

#[test]
fn align_and_a_slanting_mirror_take_the_cut_with_them_and_back() {
    let mut r = rig();
    let ends = |r: &Rig| [stands(r, 0), stands(r, 1)];
    let before = ends(&r);
    let undo = live(&r)[0].def.clone();
    let turn = r#"{"parts":["Leaf"],"points":[[2,3],[2,5]],"onto":[[15,10],[9,18]]}"#;
    let back = r#"{"parts":["Leaf"],"points":[[15,10],[9,18]],"onto":[[2,3],[2,5]]}"#;
    call(&mut r, "align", turn);
    assert_ne!(ends(&r), before);
    let plane = r#"{"parts":["Leaf"],"base":[30,400],"target":[170,800]}"#;
    call(&mut r, "mirror", plane);
    assert!(live(&r)[..2].iter().all(|p| p.def.places[0].pose.mirrored));
    call(&mut r, "mirror", plane);
    call(&mut r, "align", back);
    for (p, q) in ends(&r).iter().flatten().zip(before.iter().flatten()) {
        assert!(p.distance(*q) < 1e-8, "{p:?} {q:?}");
    }
    for _ in 0..4 {
        r.cmd(r#"{"do":"undo"}"#);
    }
    assert_eq!(live(&r)[0].def, undo);
    assert!(propose(&mut r, "align", &turn.replace("}", r#","fit":true}"#)).unwrap_err().contains("fit"));
}

#[test]
fn an_axis_in_space_is_directed_and_a_turn_and_inverse_agree_within_a_nanometre() {
    let mut r = rig();
    let before = [stands(&r, 0), stands(&r, 1)];
    let turn = |axis: &str| format!(r#"{{"parts":["Leaf"],"axis_points":{axis},"degrees":90}}"#);
    for bad in ["[[8,7,9],[8,7,9]]", "[[0,0,0]]"] {
        assert!(propose(&mut r, "rotate", &turn(bad)).is_err());
    }
    call(&mut r, "rotate", &turn("[[0,0,20],[0,10,20]]"));
    near(stands(&r, 0), [Point3::new(-20., 0., 20.), Point3::new(-20., 0., -80.)]);
    r.cmd(r#"{"do":"undo"}"#);
    let at = "[234,36,-9]";
    let to = "[417,793,97]";
    for axis in [format!("[{at},{to}]"), format!("[{to},{at}]")] {
        call(&mut r, "rotate", &turn(&axis));
    }
    for i in [0, 1] {
        for (p, q) in stands(&r, i).iter().zip(before[i]) {
            assert!(p.distance(q) < 1e-6);
        }
    }
}
