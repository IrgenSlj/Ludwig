//! What took an agent two calls, or was refused, in a night of drawing a house (3.18, V463): each is one call now.

use crate::grid_leads::{ask, call};
use crate::rig::Rig;
use crate::rig::framed::framed;
use crate::rig::path;
use ludwig_book::json;
use ludwig_book::model::{Part, PartId};
use ludwig_drafting::refs::TOL;
use ludwig_plane::curve::Curve;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::Request;

fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    r
}

/// The solid made last.
fn made(r: &Rig) -> &Part {
    r.pad.book().parts.last().unwrap()
}

fn layers(r: &Rig) -> Vec<String> {
    r.pad.book().layers.iter().filter(|l| !l.meta.deleted).map(|l| l.def.name.clone()).collect()
}

/// The name of the layer that a solid says it lies on itself.
fn lies(r: &Rig, part: &str) -> Option<String> {
    let id = r.pad.book().part(&PartId(part.into()))?.def.about.layer.as_ref()?;
    Some(r.pad.book().layer(id)?.def.name.clone())
}

/// The same of the solid made last.
fn on(r: &Rig) -> Option<String> {
    lies(r, &made(r).meta.id)
}

/// The path drawn last, its curves in order.
fn curves(r: &Rig) -> Vec<Curve> {
    path(r.drawn().last().unwrap()).curves().to_vec()
}

fn near(curve: &Curve, x: f64, y: f64) -> bool {
    let p = Point2::new(x, y);
    curve.nearest(p).is_some_and(|(_, at)| at.distance(p) < TOL.mm())
}

#[test]
fn a_solid_made_of_an_outline_takes_its_layer_in_the_same_call() {
    let mut r = rig();
    let before = (r.pad.book().parts.len(), layers(&r));
    call(&mut r, "extrude", r#"{"outline":"outline","depth":90,"holes":[],"name":"Post","layer":"Posts"}"#);
    assert_eq!(on(&r).as_deref(), Some("Posts"), "one not there yet is made");
    r.cmd(r#"{"do":"undo"}"#);
    let parts = r.pad.book().parts.iter().filter(|p| !p.meta.deleted).count();
    assert_eq!((parts, layers(&r)), before, "one step: one Undo takes both");
    r.cmd(r#"{"do":"redo"}"#);
    let post = made(&r).meta.id.clone();

    call(&mut r, "line", r#"{"refs":[[-500,-500],[-500,2000]]}"#);
    let axis = r.drawn().last().unwrap().meta.id.clone();
    let revolve = format!(r#"{{"outline":"outline","axis":{{"item":"{axis}"}},"holes":[],"layer":"Posts"}}"#);
    call(&mut r, "revolve", &revolve);
    assert_eq!(on(&r).as_deref(), Some("Posts"));
    assert_eq!(layers(&r).iter().filter(|l| *l == "Posts").count(), 1, "the one that is there is taken");

    call(&mut r, "extrude", &format!(r#"{{"part":"{post}","layer":"Beams"}}"#));
    assert_eq!(lies(&r, &post).as_deref(), Some("Beams"), "a solid that is there goes to another");
    call(&mut r, "extrude", &format!(r#"{{"part":"{post}","depth":40,"layer":null}}"#));
    assert_eq!(lies(&r, &post), None, "and back to its outline's");

    call(&mut r, "layer", r#"{"layer":"Posts","hidden":true}"#);
    let why = ask(&mut r, "extrude", r#"{"outline":"outline","depth":90,"layer":"Posts"}"#).unwrap_err();
    assert!(why.contains("Posts is hidden"), "{why}");
}

/// The layer that a step names for its new marks is the new solid's too, where the step makes no mark.
#[test]
fn the_layer_of_a_step_is_its_solids_too() {
    let mut r = rig();
    call(&mut r, "layer", r#"{"layer":"Posts"}"#);
    let args = json::parse(r#"{"outline":"outline","depth":90,"holes":[]}"#).unwrap();
    let step = Request { id: "extrude".into(), args, checks: vec![], layer: Some("Posts".into()) };
    let id = r.pad.propose(step).unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    assert_eq!(on(&r).as_deref(), Some("Posts"));
}

#[test]
fn several_places_of_a_solid_go_in_one_call() {
    let mut r = rig();
    let posts = r#"{"outline":"outline","depth":90,"holes":[],"name":"Post","origins":[[0,0,0],[3000,0,0],[6000,0,0],[9000,0,0]]}"#;
    call(&mut r, "extrude", posts);
    let id = made(&r).meta.id.clone();
    let stand = |r: &Rig| -> Vec<u32> {
        let part = r.pad.book().part(&PartId(id.clone())).unwrap();
        if part.meta.deleted { vec![] } else { part.def.places.iter().map(|p| p.id.0).collect() }
    };
    let take = |r: &mut Rig, place: &str| ask(r, "delete_solid", &format!(r#"{{"part":"{id}",{place}}}"#));
    let why = take(&mut r, r#""places":[1,9]"#).unwrap_err();
    assert!(why.contains("Post has no place 9"), "{why}");
    assert!(take(&mut r, r#""place":1,"places":[2]"#).unwrap_err().contains("give one of them"));
    assert_eq!(stand(&r).len(), 4, "all or nothing");
    take(&mut r, r#""places":[0,2,2]"#).unwrap();
    assert_eq!(stand(&r), [1, 3]);
    take(&mut r, r#""place":1"#).unwrap();
    assert_eq!(stand(&r), [3], "one alone as before");
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"undo"}"#);
    take(&mut r, r#""places":[0,1,2,3]"#).unwrap();
    assert!(stand(&r).is_empty(), "all of them are the solid");
}

/// A side of a path that a call names by a point near it alone: the nearest one.
#[test]
fn two_near_points_on_one_path_find_their_corner() {
    for (row, size) in [("fillet", r#""radius":100"#), ("chamfer", r#""setbacks":[100,100]"#)] {
        let mut r = rig();
        call(&mut r, "polyline", r#"{"refs":[[3000,0],[4000,0],[4000,1000]]}"#);
        let id = r.drawn().last().unwrap().meta.id.clone();
        let at = |[x, y]: [f64; 2]| format!(r#"{{"curve":{{"item":"{id}"}},"near":[{x},{y}]}}"#);
        let of = |a, b| format!(r#"{{"picks":[{},{}],{size}}}"#, at(a), at(b));
        let why = ask(&mut r, row, &of([3200.0, 10.0], [3400.0, 10.0])).unwrap_err();
        assert!(why.contains("same side") && why.contains("`near`"), "{row}: {why}");
        call(&mut r, row, &of([3500.0, 10.0], [3990.0, 500.0]));
        let all = curves(&r);
        assert_eq!(all.len(), 3, "{row}: one path with its corner");
        assert!(near(&all[0], 3900.0, 0.0) && near(&all[2], 4000.0, 100.0), "{row}");
    }
}

#[test]
fn trim_takes_the_side_that_is_near() {
    let mut r = rig();
    call(&mut r, "polyline", r#"{"refs":[[3000,0],[4000,0],[4000,1000]]}"#);
    let id = r.drawn().last().unwrap().meta.id.clone();
    call(&mut r, "line", r#"{"refs":[[3800,500],[4200,500]]}"#);
    call(&mut r, "trim", &format!(r#"{{"pick":{{"curve":{{"item":"{id}"}},"near":[4010,900]}}}}"#));
    let left = r.sheet().live().find(|i| i.meta.id == id).unwrap();
    assert_eq!(path(left).end(), Point2::new(4000.0, 500.0), "the upright side, over the line");
}

/// An edge of a path that is an arc through a point: a round pane, a pane with a round top, a tile cut by a circle.
#[test]
fn a_path_takes_an_arc_by_a_middle_point() {
    let mut r = rig();
    call(
        &mut r,
        "polyline",
        r#"{"refs":[[3000,0],[4000,0],[4000,1000],[3000,1000]],"closed":true,"arc_ends":[{"end":3,"through":[3500,1500]}]}"#,
    );
    let all = curves(&r);
    assert!(matches!(all[..], [Curve::Seg(_), Curve::Seg(_), Curve::Arc(_), Curve::Seg(_)]), "{all:?}");
    assert!(near(&all[2], 3500.0, 1500.0));
    let outline = r.drawn().last().unwrap().meta.id.clone();
    call(&mut r, "extrude", &format!(r#"{{"outline":"{outline}","depth":20,"name":"Pane"}}"#));

    let round = r#"{"refs":[[3000,0],[4000,0]],"closed":true,"arc_ends":[{"end":1,"through":[3500,-500]},{"end":2,"through":[3500,500]}]}"#;
    call(&mut r, "polyline", round);
    let all = curves(&r);
    assert!(matches!(all[..], [Curve::Arc(_), Curve::Arc(_)]), "two halves are a circle: {all:?}");

    call(
        &mut r,
        "polyline",
        r#"{"refs":[[0,0],[1000,0],[1500,0]],"arc_ends":[{"end":1,"through":[500,200]}],"tangent_ends":[2]}"#,
    );
    let all = curves(&r);
    assert!(all[0].tangent(1.0).dot(all[1].tangent(0.0)) > 1.0 - 1e-12, "a tangent arc runs on from it");

    let before = r.pad.book().to_json();
    for (args, says) in [
        (r#"{"refs":[[0,0],[1000,0]],"arc_ends":[{"end":1,"through":[500,0]}]}"#, "one straight line"),
        (r#"{"refs":[[0,0],[1000,0]],"arc_ends":[{"end":2,"through":[500,100]}]}"#, "`arc_ends`"),
        (r#"{"refs":[[0,0],[1000,0]],"arc_ends":[{"end":0,"through":[500,100]}]}"#, "`arc_ends`"),
        (r#"{"refs":[[0,0],[9,0],[9,9]],"arc_ends":[{"end":2,"through":[12,4]}],"tangent_ends":[2]}"#, "`arc_ends`"),
        (r#"{"refs":[[0,0],[1000,0]],"closed":true}"#, "too few"),
    ] {
        let why = ask(&mut r, "polyline", args).unwrap_err();
        assert!(why.contains(says), "{args}: {why}");
    }
    assert_eq!(r.pad.book().to_json(), before);
}

/// A solid is the model's, whichever drawing it was drawn on: its lines go with it. And what lies on a view that every project has is
/// the model's too. Other lines of another drawing stay out of reach.
#[test]
fn a_solid_of_another_drawing_is_moved_and_deleted_with_its_lines() {
    use crate::recipe::send;
    let mut r = rig();
    let sign = r#"{"id":"view","args":{"standing":"front"},"then":[{"id":"rectangle","args":{"corners":[[0,0],[400,400]]},"sheet":"step:0"},{"id":"extrude","args":{"outline":"step:1","depth":900,"name":"Sign"},"sheet":"step:0"}]}"#;
    let disc = r#"{"id":"work_plane","args":{"name":"Slope","frame":{"kind":"plane","origin":[0,0,500],"u":[1,0,0],"v":[0,0.8,0.6]}},"then":[{"id":"circle","args":{"center":[700,700],"radius":300},"sheet":"step:0"},{"id":"extrude","args":{"outline":"step:1","depth":50,"name":"Disc"},"sheet":"step:0"},{"id":"line","args":{"refs":[[0,0],[500,0]]},"sheet":"step:0"}]}"#;
    for call in [sign, disc] {
        send(&mut r, call).unwrap();
    }
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    let [sign, disc] = ["Sign", "Disc"].map(|name| {
        let part = r.pad.book().parts.iter().find(|p| p.def.name == name).unwrap();
        part.meta.id.clone()
    });
    for id in [&sign, &disc] {
        let moved = format!(r#"{{"id":"move","args":{{"parts":["{id}"],"base":[0,0],"target":[100,0],"rise":50}}}}"#);
        send(&mut r, &moved).unwrap();
        let turned = format!(r#"{{"id":"rotate","args":{{"parts":["{id}"],"base":[0,0],"degrees":30}}}}"#);
        send(&mut r, &turned).unwrap();
    }
    send(&mut r, r#"{"id":"line","args":{"refs":[[0,-900],[900,-900]]},"then":[{"id":"line","args":{"refs":[[0,0],[0,900]]},"sheet":"front"}]}"#)
        .unwrap();
    send(&mut r, &format!(r#"{{"id":"delete_solid","args":{{"parts":["{sign}","{disc}"]}}}}"#)).unwrap();
    assert!(r.pad.book().parts.iter().filter(|p| [&sign, &disc].contains(&&p.meta.id)).all(|p| p.meta.deleted));
    let slope = r.pad.book().sheets.iter().find(|s| s.head.name == "Slope").unwrap();
    assert_eq!(slope.own().count(), 1, "the line that no solid is made of stays");
}
