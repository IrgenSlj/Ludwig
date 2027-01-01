//! What Properties shows of a simple shape and sets of it, and what its call refuses. That it holds what its formula says is
//! tested with our engine, in `cli`.

use crate::rig::Rig;
use ludwig_book::chosen::Chosen;
use ludwig_book::json::{self, Value};
use ludwig_book::model::PartId;
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::pad::Request;
use ludwig_sketchbook::tool::catalogue::Catalogue;

fn rig() -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    r.cmd(r#"{"do":"new_figure","name":"Plan"}"#);
    r
}

fn call(r: &mut Rig, id: &str, args: &str) -> Result<String, String> {
    let ask = Request { id: id.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    let said = r.pad.propose(ask).map(|p| p.summary(id, "plan")).map_err(|e| e.to_string())?;
    let id = r.pad.proposal().unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).map_err(|e| e.to_string())?;
    Ok(said)
}

fn last(r: &Rig) -> PartId {
    r.pad.book().parts.last().unwrap().id()
}

/// The rows of sizes that Properties shows for these solids: the command that sets each, its field, its name and what it is.
fn rows(r: &Rig, parts: &[PartId]) -> Vec<String> {
    let solids: Vec<_> = parts.iter().map(|p| (p.clone(), None)).collect();
    let sheet = r.pad.active_sheet();
    let text = json::to_string(&Chosen::of(r.pad.book(), sheet, &[], &solids, false).unwrap());
    let all = json::parse(&text).unwrap();
    let told = |row: &Value, field| row.get(field).and_then(Value::as_str).unwrap_or("").to_owned();
    let line = |row| ["run", "field", "label", "said"].map(|f| told(row, f)).join(" ");
    let lines = all.get("rows").and_then(Value::as_array).unwrap().iter().map(line);
    lines.filter(|l| l.contains(", mm") || l.contains('°')).collect()
}

#[test]
fn properties_shows_the_sizes_of_a_shape_and_calls_its_command() {
    let mut r = rig();
    let said = call(&mut r, "cone", r#"{"center":[0,0],"radius":300,"height":900}"#).unwrap();
    // The person is told of the solid, not of the sheet its half lies on.
    assert_eq!(said, "cone on plan: makes a solid, Cone 1, turned 360 degrees about a line, in 1 place; no checks.");
    let cone = last(&r);
    assert_eq!(
        rows(&r, std::slice::from_ref(&cone)),
        ["cone radius Radius, mm 300", "cone top Top radius, mm 0", "cone height Height, mm 900"]
    );
    call(&mut r, "cone", r#"{"center":[2000,0],"radius":300,"height":600}"#).unwrap();
    let other = last(&r);
    // Two alike have one row; what they differ in says nothing.
    assert_eq!(rows(&r, &[cone.clone(), other])[2], "cone height Height, mm ");
    call(&mut r, "cylinder", r#"{"center":[4000,0],"radius":200,"height":2700}"#).unwrap();
    let column = last(&r);
    let of_column = ["cylinder radius Radius, mm 200", "extrude depth Depth, mm 2700"];
    assert_eq!(rows(&r, std::slice::from_ref(&column)), of_column);
    call(&mut r, "helix", r#"{"center":[6000,0],"radius":300,"height":900,"turns":2.5,"tube":20,"ccw":false}"#)
        .unwrap();
    let spring = last(&r);
    let of_spring = ["helix radius Radius, mm 300", "helix height Height, mm 900", "helix tube Tube radius, mm 20"];
    assert_eq!(rows(&r, std::slice::from_ref(&spring)), of_spring);
    call(&mut r, "box", r#"{"corners":[[8000,0],[8600,400]],"height":900}"#).unwrap();
    let post = last(&r);
    let of_post = ["box wide Width, mm 600", "box long Length, mm 400", "extrude depth Depth, mm 900"];
    assert_eq!(rows(&r, std::slice::from_ref(&post)), of_post);
    // Of two kinds only what both have is told.
    assert_eq!(rows(&r, &[cone, column]).iter().filter(|row| row.contains("Radius")).count(), 0);
}

#[test]
fn a_call_that_makes_no_shape_says_why() {
    let mut r = rig();
    for (id, args, why) in [
        ("box", r#"{"corners":[[0,0],[600,0]],"height":900}"#, "a length and a width"),
        ("box", r#"{"corners":[[0,0],[600,400]]}"#, "say its `height`"),
        ("cylinder", r#"{"center":[0,0],"height":900}"#, "say its `radius`"),
        ("cylinder", r#"{"center":[0,0],"radius":0,"height":900}"#, "above zero"),
        ("cone", r#"{"center":[0,0],"radius":300,"height":900,"top":-1}"#, "above zero"),
        ("sphere", r#"{"radius":300}"#, "say its `center`"),
        ("ring", r#"{"center":[0,0],"radius":50,"tube":50}"#, "its radius is more than that"),
        ("helix", r#"{"center":[0,0],"radius":300,"height":900,"turns":5}"#, "say its `tube`"),
        ("helix", r#"{"center":[0,0],"radius":300,"height":900,"tube":20}"#, "say its `turns`"),
        ("helix", r#"{"center":[0,0],"radius":300,"height":900,"turns":0,"tube":20}"#, "up to 100 turns"),
        ("helix", r#"{"center":[0,0],"radius":300,"height":9000,"turns":5,"tube":300}"#, "the radius is more"),
        ("helix", r#"{"center":[0,0],"radius":300,"height":200,"turns":5,"tube":20}"#, "its turns meet"),
    ] {
        let said = call(&mut r, id, args).unwrap_err();
        assert!(said.contains(why), "{id} {args}: {said}");
    }
    assert!(r.pad.book().parts.is_empty());
    call(&mut r, "sphere", r#"{"center":[0,0],"radius":300}"#).unwrap();
    let ball = last(&r).0;
    for (id, args, why) in [
        ("cone", r#""height":5"#, "is no cone"),
        ("sphere", r#""radius":300"#, "nothing of it changes"),
        ("sphere", r#""radius":0"#, "above zero"),
        ("sphere", r#""radius":5,"center":[0,0]"#, "`move` says where it stands"),
    ] {
        let said = call(&mut r, id, &format!(r#"{{"part":"{ball}",{args}}}"#)).unwrap_err();
        assert!(said.contains(why), "{id} {args}: {said}");
    }
}

/// Four corners go up to three, both ways round; with an inward corner in one of the two it is refused, and so is a twisted side.
#[test]
fn a_loft_goes_to_an_outline_with_another_number_of_corners() {
    let mut r = rig();
    call(&mut r, "rectangle", r#"{"corners":[[0,0],[4000,2000]]}"#).unwrap();
    for all in [
        "[[1000,500],[3000,500],[2000,1500]]",
        "[[2000,1500],[3000,500],[1000,500]]",
        "[[1000,500],[3000,500],[3000,1500],[2000,900],[1000,1500]]",
        "[[2000,300],[3000,1000],[2000,1700],[1000,1000]]",
    ] {
        call(&mut r, "polyline", &format!(r#"{{"refs":{all},"closed":true}}"#)).unwrap();
    }
    let drawn: Vec<String> = r.sheet().live().map(|i| i.meta.id.clone()).collect();
    let [foot, three, back, dent, turned] = &drawn[..] else { panic!("{drawn:?}") };
    let to =
        |r: &mut Rig, top: &str| call(r, "loft", &format!(r#"{{"outline":"{foot}","height":500,"item":"{top}"}}"#));
    assert!(to(&mut r, three).unwrap().contains("500 mm up to another outline"));
    to(&mut r, back).unwrap();
    assert!(to(&mut r, dent).unwrap_err().contains("only where neither has an inward"));
    assert!(to(&mut r, turned).unwrap_err().contains("would be twisted"));
}

/// The one slope that all sides share is a row; a side with its own is told and changed by the command.
#[test]
fn a_roof_shows_its_slope() {
    let mut r = rig();
    call(&mut r, "rectangle", r#"{"corners":[[0,0],[4000,2000]]}"#).unwrap();
    let foot = r.sheet().live().next().unwrap().meta.id.clone();
    let args = format!(r#"{{"outline":"{foot}","slope":40,"slopes":[{{"item":"{foot}","span":1,"slope":90}}]}}"#);
    let said = call(&mut r, "roof", &args).unwrap();
    assert!(said.contains("a roof at 40 degrees, 1 side otherwise"), "{said}");
    assert_eq!(rows(&r, &[last(&r)]), ["roof slope Slope, ° 40"]);
}

#[test]
fn a_loft_shows_its_height_and_lean_and_a_sweep_its_climb() {
    let mut r = rig();
    call(&mut r, "rectangle", r#"{"corners":[[0,0],[4000,2000]]}"#).unwrap();
    call(&mut r, "line", r#"{"refs":[[-1000,0],[-1000,5000]]}"#).unwrap();
    let drawn: Vec<String> = r.sheet().live().map(|i| i.meta.id.clone()).collect();
    let [foot, way] = &drawn[..] else { panic!("{drawn:?}") };
    let said = call(&mut r, "loft", &format!(r#"{{"outline":"{foot}","height":500,"lean":12}}"#)).unwrap();
    assert!(said.contains("500 mm up its sides leaning 12 degrees"), "{said}");
    assert_eq!(rows(&r, &[last(&r)]), ["loft height Height, mm 500", "loft lean Leaning, ° 12"]);
    let said =
        call(&mut r, "sweep", &format!(r#"{{"outline":"{foot}","item":"{way}","rise":100,"climb":300}}"#)).unwrap();
    assert!(said.contains("carried along a path and 300 mm up on the way"), "{said}");
    assert_eq!(rows(&r, &[last(&r)]), ["sweep climb Climb, mm 300"]);
}
