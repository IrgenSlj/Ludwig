//! What stands is changed in place (3.15, V463): all places of a solid in one call, and a path drawn anew under its own id, so what
//! is made of it, named or said of it stays.

use crate::one_place::{call, part, posts, propose, stands};
use crate::rig::{Rig, path};
use ludwig_book::frame::Frame;
use ludwig_book::model::{Body, How, Item};
use ludwig_book::{Point2, Point3, Vec3};

fn post(r: &Rig, rest: &str) -> String {
    format!(r#"{{"part":"{}",{rest}}}"#, part(r, "Post").id().0)
}

#[test]
fn all_places_of_a_solid_are_set_by_one_call() {
    let mut r = posts();
    let id = part(&r, "Post").id();
    let apart = post(&r, r#""origins":[[0,0,0],[1500,0,0],[2000,0,0],[4500,0,0]]"#);
    let (_, deletes) = call(&mut r, "extrude", &apart);
    assert!(!deletes);
    assert_eq!(part(&r, "Post").id(), id);
    // Who is where it was keeps its number; the others go in their order.
    assert_eq!(stands(&r, "Post"), [(0, 0, 0), (1, 1500, 0), (2, 2000, 0), (3, 4500, 0)]);

    let more = post(&r, r#""origins":[[0,0,0],[1500,0,0],[2000,0,0],[4500,0,0],[6000,0,0]],"depth":300"#);
    call(&mut r, "extrude", &more);
    assert_eq!(stands(&r, "Post").last(), Some(&(4, 6000, 0)), "one more has a number of its own");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(stands(&r, "Post").len(), 4, "and is one step");
}

#[test]
fn a_call_that_leaves_places_out_is_asked_about_as_a_deletion() {
    let mut r = posts();
    let fewer = post(&r, r#""origins":[[3000,0,0],[0,0,0]]"#);
    let (_, deletes) = call(&mut r, "extrude", &fewer);
    assert!(deletes, "a person says yes to it");
    assert_eq!(stands(&r, "Post"), [(3, 3000, 0), (0, 0, 0)]);
    let none = post(&r, r#""origins":[]"#);
    assert!(propose(&mut r, "extrude", &none).unwrap_err().contains("one place at least"));
}

#[test]
fn what_cuts_a_solid_goes_along_with_its_first_place() {
    let mut r = posts();
    let over = post(&r, r#""origins":[[0,500,0],[1000,500,0],[2000,500,0],[3000,500,0]]"#);
    call(&mut r, "extrude", &over);
    assert_eq!(stands(&r, "Post"), [(0, 0, 500), (1, 1000, 500), (2, 2000, 500), (3, 3000, 500)]);
    assert_eq!(stands(&r, "Notch"), [(0, 0, 500)]);
    let again = propose(&mut r, "extrude", &over).unwrap_err();
    assert!(again.contains("nothing of it changes"), "what is said twice is said once: {again}");
}

/// An upright drawing of the side x = 500: its x runs along y of the model, its y goes up.
fn upright() -> Rig {
    let mut r = posts();
    call(&mut r, "work_plane", r#"{"positions":[[500,0,0]],"normal":"x","name":"Side"}"#);
    let side = r.pad.book().sheets.iter().find(|s| s.head.name == "Side").unwrap().id().0;
    r.cmd(&format!(r#"{{"do":"select","sheet":"{side}"}}"#));
    call(&mut r, "rectangle", r#"{"corners":[[0,0],[100,300]]}"#);
    r
}

/// Where each place of the solid has its origin, rounded.
fn origins(r: &Rig, name: &str) -> Vec<[i64; 3]> {
    let places = part(r, name).def.places.iter().map(|p| p.frame.to_world(Point2::new(0.0, 0.0)).unwrap());
    places.map(|p| [p.x, p.y, p.z].map(|n| n.round() as i64)).collect()
}

#[test]
fn a_call_says_places_in_the_directions_of_its_drawing() {
    let mut r = upright();
    let outline = last(&r).meta.id;
    let made = format!(
        r#"{{"outline":"{outline}","depth":50,"holes":[],"name":"Plate","shifts":[[0,0],[400,200],[0,0,80]]}}"#
    );
    call(&mut r, "extrude", &made);
    assert_eq!(origins(&r, "Plate"), [[500, 0, 0], [500, 400, 200], [580, 0, 0]]);
    let id = part(&r, "Plate").id().0;
    call(&mut r, "extrude", &format!(r#"{{"part":"{id}","shifts":[[0,0],[700,0],[0,0,80]]}}"#));
    assert_eq!(origins(&r, "Plate"), [[500, 0, 0], [500, 700, 0], [580, 0, 0]]);
    call(&mut r, "extrude", &format!(r#"{{"part":"{id}","origins":[[500,0,0],[0,0,0],[580,0,0]]}}"#));
    assert_eq!(origins(&r, "Plate")[1], [0, 0, 0], "origins are of the model, as before");
    let both = format!(r#"{{"part":"{id}","origins":[[0,0,0]],"shifts":[[0,0]]}}"#);
    assert!(propose(&mut r, "extrude", &both).unwrap_err().contains("give one of them"));
    let one = format!(r#"{{"part":"{id}","shifts":[[7]]}}"#);
    assert!(propose(&mut r, "extrude", &one).is_err());
}

/// One that is turned says where its x and its y go. A solid that is there keeps what was said of each place.
#[test]
fn a_call_says_a_place_that_is_turned_or_mirrored() {
    let mut r = upright();
    let outline = last(&r).meta.id;
    let made = format!(r#"{{"outline":"{outline}","depth":50,"holes":[],"name":"Plate","shifts":[[0,0],[400,200]]}}"#);
    call(&mut r, "extrude", &made);
    let id = part(&r, "Plate").id().0;
    call(&mut r, "describe", &format!(r#"{{"part":"{id}","place":1,"number":"P2"}}"#));
    let turned = r#"[[0,0],{"at":[400,200],"u":[0,1],"v":[-1,0],"mirrored":true}]"#;
    call(&mut r, "extrude", &format!(r#"{{"part":"{id}","shifts":{turned}}}"#));
    let places = &part(&r, "Plate").def.places;
    let stands: Vec<_> = places.iter().map(|p| (p.about.number.clone(), p.pose.mirrored)).collect();
    assert_eq!(stands, [(None, false), (Some("P2".into()), true)]);
    let stands = Frame::Plane {
        origin: Point3::new(500.0, 400.0, 200.0),
        u: Vec3::new(0.0, 0.0, 1.0),
        v: Vec3::new(0.0, -1.0, 0.0),
    };
    assert_eq!(places[1].frame, stands);
    let skew = r#"[{"at":[0,0],"u":[1,0],"v":[1,0]}]"#;
    assert!(propose(&mut r, "extrude", &format!(r#"{{"part":"{id}","shifts":{skew}}}"#)).is_err());
}

/// The item drawn last.
fn last(r: &Rig) -> Item {
    r.drawn().pop().unwrap()
}

#[test]
fn a_path_is_drawn_anew_in_its_place() {
    let drawn = [
        ("rectangle", r#""corners":[[0,0],[300,300]]"#),
        ("rectangle", r#""side_height":[[0,0],[300,300],[0,300]]"#),
        ("polygon", r#""sides":5,"vertex":[[0,0],[500,0]]"#),
        ("circle", r#""center":[0,0],"radius":150"#),
        ("circle", r#""diameter":[[0,0],[800,0]]"#),
        ("ellipse", r#""center":[0,0],"axis_ends":[[800,0]],"half_width":500"#),
        ("polyline", r#""refs":[[0,0],[900,0],[900,400]],"closed":true"#),
    ];
    for (row, shape) in drawn {
        let mut r = posts();
        call(&mut r, row, &format!("{{{shape}}}"));
        let wanted = last(&r).body.clone();
        call(&mut r, "rectangle", r#"{"corners":[[5000,5000],[5100,5100]]}"#);
        let (id, pen, count) = (last(&r).meta.id.clone(), r.pad.book().pen(&last(&r)), r.drawn().len());
        call(&mut r, row, &format!(r#"{{"item":"{id}",{shape}}}"#));
        let (now, Body::Path(wanted)) = (last(&r), wanted) else { panic!() };
        let Body::Path(path) = &now.body else { panic!("{row} leaves a path") };
        assert_eq!((&now.meta.id, r.pad.book().pen(&now), r.drawn().len()), (&id, pen, count), "{row}");
        assert_eq!(path.path, wanted.path, "{row}");
    }
}

#[test]
fn a_solid_follows_its_outline_that_is_drawn_anew() {
    let mut r = posts();
    let (id, round) = (part(&r, "Post").id(), part(&r, "Post").def.outline.0.clone());
    let wide = format!(r#"{{"item":"{round}","corners":[[2800,-200],[3200,200]]}}"#);
    let (said, deletes) = call(&mut r, "rectangle", &wide);
    assert!(!deletes, "{said}");
    assert_eq!((part(&r, "Post").id(), &part(&r, "Post").def.outline.0), (id, &round));
    assert_eq!(stands(&r, "Post"), [(0, 0, 0), (1, 1000, 0), (2, 2000, 0), (3, 3000, 0)]);
}

/// The corners of the path drawn with this id, or of the one a solid of this name is made from.
fn corners(r: &Rig, of: &str) -> Vec<[f64; 2]> {
    let outline = r.pad.book().parts.iter().find(|p| p.def.name == of).map(|p| p.def.outline.0.as_str());
    let id = outline.unwrap_or(of);
    let item = r.drawn().into_iter().find(|i| i.meta.id == id).unwrap();
    path(&item).curves().iter().map(|c| c.at(0.0)).map(|p| [p.x, p.y]).collect()
}

#[test]
fn a_box_is_made_wider_about_its_middle() {
    let mut r = posts();
    call(&mut r, "box", r#"{"corners":[[1000,1000],[1400,1300]],"height":2700,"name":"Column"}"#);
    let id = part(&r, "Column").id().0;
    call(&mut r, "box", &format!(r#"{{"part":"{id}","wide":800}}"#));
    assert_eq!(corners(&r, "Column"), [[800.0, 1000.0], [1600.0, 1000.0], [1600.0, 1300.0], [800.0, 1300.0]]);
    call(&mut r, "box", &format!(r#"{{"part":"{id}","long":500,"height":3000}}"#));
    assert_eq!(corners(&r, "Column"), [[800.0, 900.0], [1600.0, 900.0], [1600.0, 1400.0], [800.0, 1400.0]]);
    assert_eq!(part(&r, "Column").def.how, How::Depth(3000.0));
    let why = propose(&mut r, "box", &format!(r#"{{"part":"{id}","corners":[[0,0],[10,10]]}}"#)).unwrap_err();
    assert!(why.contains("with `part` its sizes change"), "{why}");
    let post = part(&r, "Post").id().0;
    let why = propose(&mut r, "box", &format!(r#"{{"part":"{post}","wide":800}}"#)).unwrap_err();
    assert!(why.contains("Post is no box"), "{why}");
}

#[test]
fn a_rectangle_and_a_circle_take_another_size() {
    let mut r = posts();
    // Drawn from the top, and turned a little: its corners keep their order.
    call(&mut r, "rectangle", r#"{"side_height":[[0,0],[-30,400],[300,0]]}"#);
    let (id, was) = (last(&r).meta.id, corners(&r, &last(&r).meta.id));
    call(&mut r, "rectangle", &format!(r#"{{"item":"{id}","wide":600}}"#));
    let now = corners(&r, &id);
    let apart = |a: [f64; 2], b: [f64; 2]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
    let (side, over) = (apart(now[0], now[1]), apart(now[1], now[2]));
    assert!((side - apart(was[0], was[1])).abs() < 1e-9 && (over - 600.0).abs() < 1e-9, "{now:?}");

    call(&mut r, "circle", r#"{"center":[700,0],"radius":50}"#);
    let id = last(&r).meta.id;
    call(&mut r, "circle", &format!(r#"{{"item":"{id}","radius":80}}"#));
    let round = path(&last(&r)).circle().unwrap();
    assert_eq!((round.center().x, round.center().y, round.radius()), (700.0, 0.0, 80.0));
    let why = propose(&mut r, "circle", r#"{"radius":80}"#).unwrap_err();
    assert!(why.contains("say its `center`"), "{why}");
    let why = propose(&mut r, "rectangle", &format!(r#"{{"item":"{id}","wide":80}}"#)).unwrap_err();
    assert!(why.contains("is no rectangle"), "{why}");
}

#[test]
fn only_a_path_is_drawn_anew() {
    let mut r = posts();
    let none = propose(&mut r, "circle", r#"{"item":"nothing","center":[0,0],"radius":50}"#).unwrap_err();
    assert!(none.contains("no item `nothing` on this sheet"), "{none}");
    call(&mut r, "text", r#"{"start":[0,0],"height":50,"text":"Hall"}"#);
    let text = last(&r).meta.id.clone();
    let why = propose(&mut r, "circle", &format!(r#"{{"item":"{text}","center":[0,0],"radius":50}}"#)).unwrap_err();
    assert!(why.contains("is no path"), "{why}");
}
