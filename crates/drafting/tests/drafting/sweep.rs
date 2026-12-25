//! Sweep (OC15d): a closed path of a figure is carried along another one, by hand and by call alike, and goes along with both.

use crate::rig::Rig;
use crate::rig::framed::{commit, framed, sid};
use ludwig_book::Point3;
use ludwig_book::edit::Edit;
use ludwig_book::extent;
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_book::model::{Along, Body, Definition, How, ItemId, Path};
use ludwig_drafting::refs::TOL;
use ludwig_plane::path::{self, Span};
use ludwig_sketchbook::pad::Request;
use ludwig_sketchbook::{Point2, Vec2};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn iid(id: &str) -> ItemId {
    ItemId(id.into())
}

fn lines(points: &[Point2]) -> path::Path {
    let spans: Vec<Span> = points[1..].iter().map(|to| Span::Line { to: *to }).collect();
    path::Path::new(points[0], &spans, TOL).unwrap()
}

/// The flat frame's figure with a rail, 40 wide and 50 high, an open path with a corner and a bend, and a ring that runs
/// clockwise.
fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"sheet_state","sheet":"sill","hidden":true}"#);
    let rail = [p(-600.0, 100.0), p(-560.0, 100.0), p(-560.0, 150.0), p(-600.0, 150.0), p(-600.0, 100.0)];
    let bend = Span::Arc { to: p(-100.0, 1000.0), center: p(-300.0, 1000.0), ccw: true };
    let way = [Span::Line { to: p(-300.0, 800.0) }, bend, Span::Line { to: p(-100.0, 1300.0) }];
    let way = path::Path::new(p(-600.0, 800.0), &way, TOL).unwrap();
    let ring = [p(1600.0, 100.0), p(1600.0, 700.0), p(1900.0, 700.0), p(1900.0, 100.0), p(1600.0, 100.0)];
    for (id, path) in [("rail", lines(&rail)), ("way", way), ("ring", lines(&ring))] {
        let pen = r.pad.style().pen;
        let body = Body::Path(Path::new(path, 1.0));
        commit(&mut r, vec![Edit::Add { sheet: sid("frame"), id: iid(id), pen, layer: None, body }]);
    }
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    r
}

fn call(r: &mut Rig, row: &str, args: &str) -> Result<String, String> {
    let ask = Request { id: row.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    let said = r.pad.propose(ask).map(|p| p.summary(row, "frame")).map_err(|e| e.to_string())?;
    let id = r.pad.proposal().unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).map_err(|e| e.to_string())?;
    Ok(said)
}

fn parts(r: &Rig) -> Vec<Definition> {
    r.pad.book().parts.iter().filter(|p| !p.meta.deleted).map(|p| p.def.clone()).collect()
}

fn notice(r: &Rig) -> String {
    r.pad.chrome().notice.map(|n| n.text).unwrap_or_default()
}

fn on(path: &str, at: [f64; 2], mirrored: bool) -> How {
    How::Along(Along { at: Vec2::new(at[0], at[1]), mirrored, ..Along::new(iid(path)) })
}

fn made(args: &str) -> How {
    let mut r = rig();
    call(&mut r, "sweep", args).unwrap_or_else(|e| panic!("{args}: {e}"));
    parts(&r).remove(0).how
}

#[test]
fn the_hand_and_the_call_carry_the_same_part_in_one_step() {
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"sweep"}"#);
    r.cmd(r#"{"do":"text","text":"900"}"#);
    r.pick(p(-600.0, 120.0));
    assert_eq!(parts(&r).len(), 0, "{}", notice(&r));
    r.pick(p(-500.0, 800.0));
    let all = parts(&r);
    assert_eq!(all.len(), 1, "{}", notice(&r));
    assert_eq!((all[0].outline.clone(), all[0].how.clone()), (iid("rail"), on("way", [0.0, -900.0], false)));
    let mut typed = rig();
    let said = call(&mut typed, "sweep", r#"{"outline":"rail","item":"way","rise":900}"#).unwrap();
    assert!(said.contains("makes a solid, Part 1, carried along a path, in 1 place"), "{said}");
    assert_eq!(parts(&typed), all);
    // So high it stands, over the figure's plane.
    let part = typed.pad.book().parts.last().unwrap();
    assert_eq!(extent::heights(typed.pad.book(), part, &Frame::plan(Point3::default())), Some([900.0, 950.0]));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(parts(&r), []);
}

#[test]
fn what_is_right_on_the_drawing_lies_outside_a_closed_path_unless_it_is_mirrored() {
    // The ring runs clockwise, so its right is the inside.
    assert_eq!(made(r#"{"outline":"rail","item":"ring"}"#), on("ring", [0.0, 0.0], true));
    assert_eq!(made(r#"{"outline":"rail","item":"ring","mirrored":true}"#), on("ring", [0.0, 0.0], false));
    assert_eq!(made(r#"{"outline":"rail","item":"way","mirrored":true}"#), on("way", [0.0, 0.0], true));
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"sweep"}"#);
    r.cmd(r#"{"do":"cycle"}"#);
    r.pick(p(-600.0, 120.0));
    r.pick(p(1750.0, 700.0));
    assert_eq!(parts(&r)[0].how, on("ring", [0.0, 0.0], false), "{}", notice(&r));
}

/// A point of the drawing says in one what runs on the path: here the outline's lower left corner.
#[test]
fn a_point_of_the_drawing_runs_on_the_path() {
    assert_eq!(made(r#"{"outline":"rail","item":"way","at":[-600,100]}"#), on("way", [-20.0, 0.0], false));
}

#[test]
fn a_solid_that_is_there_is_changed_by_its_own_command() {
    let mut r = rig();
    call(&mut r, "sweep", r#"{"outline":"rail","item":"way","at":[-600,100]}"#).unwrap();
    let id = r.pad.book().parts.last().unwrap().meta.id.clone();
    call(&mut r, "sweep", &format!(r#"{{"part":"{id}","rise":300}}"#)).unwrap();
    assert_eq!(parts(&r)[0].how, on("way", [-20.0, -300.0], false));
    call(&mut r, "sweep", &format!(r#"{{"part":"{id}","item":"ring"}}"#)).unwrap();
    assert_eq!(parts(&r)[0].how, on("ring", [-20.0, -300.0], false));
    for (row, more) in [("extrude", r#","depth":40"#), ("revolve", "")] {
        let said = call(&mut r, row, &format!(r#"{{"part":"{id}"{more}}}"#)).unwrap_err();
        assert!(said.contains("`sweep` changes it"), "{said}");
    }
}

/// The drawing of the outline has a way up, which turns with it when its path is turned too; alone it is turned on purpose.
#[test]
fn the_outline_stays_upright_when_it_is_turned_with_its_path() {
    let turn = |items: &str, copy: bool| {
        let mut r = rig();
        call(&mut r, "sweep", r#"{"outline":"rail","item":"way","at":[-600,100]}"#).unwrap();
        call(&mut r, "rotate", &format!(r#"{{"items":[{items}],"base":[0,0],"degrees":90,"copy":{copy}}}"#)).unwrap();
        let How::Along(along) = parts(&r).pop().unwrap().how else { panic!() };
        (parts(&r).len(), along)
    };
    let aside = |a: &Along| (a.up - Vec2::new(-1.0, 0.0)).length() < 1e-12 && a.at == Vec2::new(-20.0, 0.0);
    let (n, along) = turn(r#""rail","way""#, false);
    assert!(n == 1 && aside(&along), "{along:?}");
    let (n, along) = turn(r#""rail","way""#, true);
    assert!(n == 2 && aside(&along) && along.path != iid("way"), "{along:?}");
    assert_eq!(turn(r#""rail""#, false).1.up, Vec2::new(0.0, 1.0));
    // In a mirror right is left, of the drawing and of the path.
    let mut r = rig();
    call(&mut r, "sweep", r#"{"outline":"rail","item":"way","at":[-600,100]}"#).unwrap();
    call(&mut r, "mirror", r#"{"items":["rail","way"],"base":[0,0],"target":[0,100],"copy":true}"#).unwrap();
    let How::Along(along) = parts(&r).pop().unwrap().how else { panic!() };
    assert_eq!((along.up, along.at, along.mirrored), (Vec2::new(0.0, 1.0), Vec2::new(20.0, 0.0), false));
}

#[test]
fn what_cannot_be_carried_says_why() {
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"sweep"}"#);
    r.pick(p(-600.0, 120.0));
    r.pick(p(-560.0, 120.0));
    assert!(notice(&r).contains("that is the outline itself"), "{}", notice(&r));
    r.pick(p(1400.0, 900.0));
    assert_eq!(parts(&r).len(), 0);
    r.pick(p(-500.0, 800.0));
    assert_eq!(parts(&r).len(), 1, "the outline was still in hand: {}", notice(&r));
    for (args, why) in [
        (r#"{"outline":"rail"}"#, "`item`"),
        (r#"{"outline":"rail","item":"rail"}"#, "another path of its figure"),
        (r#"{"outline":"rail","item":"nothing"}"#, "lines and arcs"),
        (r#"{"outline":"rail","item":"way","rise":10,"at":[0,0]}"#, "one of the two"),
        (r#"{"outline":"way","item":"ring"}"#, "no closed path"),
    ] {
        let said = call(&mut rig(), "sweep", args).unwrap_err();
        assert!(said.contains(why), "{args}: {said}");
    }
}
