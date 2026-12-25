//! OC15c: a stair from one level to another, by hand and by call, and what a level that moves makes of it.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::about::Role;
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_book::model::{How, Part};
use ludwig_sketchbook::{Point2, Point3};

fn call(r: &mut Rig, row: &str, args: &str) -> String {
    let proposal = r.pad.call(row, &json::parse(args).unwrap(), vec![]).unwrap_or_else(|e| panic!("{args}: {e}"));
    let (base, id, said) = (proposal.base, proposal.id.clone(), proposal.summary(row, "Frame"));
    r.pad.commit_proposal(base, &id).unwrap();
    said
}

/// The frame's figure on the ground, seen from above, a floor over it at 2800 and one at 6000.
fn house() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"sheet_state","sheet":"sill","hidden":true}"#);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    for (name, level) in [("Ground", 0), ("First", 2800), ("Roof", 6000)] {
        call(&mut r, "level", &format!(r#"{{"name":"{name}","level":{level}}}"#));
    }
    r
}

fn stair(r: &Rig) -> &Part {
    r.pad.book().parts.iter().rfind(|p| !p.meta.deleted).unwrap()
}

/// Where the front of each tread's left end lies, at its top.
fn fronts(r: &Rig, at: Point2) -> Vec<Point3> {
    let part = stair(r);
    let How::Depth(thick) = part.def.how else { panic!() };
    let top = |f: &Frame| {
        let p = f.to_world(at).unwrap();
        Point3::new(round(p.x), round(p.y), round(p.z + thick))
    };
    part.def.places.iter().map(|p| top(&p.frame)).collect()
}

fn round(n: f64) -> f64 {
    (n * 1e6).round() / 1e6 + 0.0
}

#[test]
fn a_straight_stair_climbs_to_the_next_level_in_as_many_steps_as_its_height_tells() {
    let ((mut typed, mut hand), foot) = ((house(), house()), Point2::new(5000.0, 0.0));
    let said = call(&mut typed, "stair", r#"{"from":[5000,0],"to":[6000,0]}"#);
    assert!(said.contains("16 steps of 175 mm, each 280 mm deep; the last one is First"), "{said}");
    let part = stair(&typed);
    assert_eq!(
        (part.def.name.as_str(), part.def.about.role, part.def.how.clone()),
        ("Stair", Some(Role::Stair), How::Depth(40.0))
    );
    let treads = fronts(&typed, foot);
    assert_eq!(treads.len(), 15, "the sixteenth is the floor");
    assert_eq!((treads[0], treads[14]), (Point3::new(5000.0, 0.0, 175.0), Point3::new(8920.0, 0.0, 2625.0)));

    hand.cmd(r#"{"do":"pick","tool":"stair"}"#);
    hand.pick(foot);
    hand.pick(Point2::new(6000.0, 0.0));
    assert_eq!(fronts(&hand, foot), treads);
    hand.cmd(r#"{"do":"undo"}"#);
    assert!(hand.pad.book().parts.iter().all(|p| p.meta.deleted));
}

#[test]
fn a_round_stair_shares_its_turn_among_its_treads() {
    let mut r = house();
    let said = call(
        &mut r,
        "stair",
        r#"{"from":[0,5000],"to":[1200,5000],"degrees":300,"wide":1000,"levels":["Ground","First"]}"#,
    );
    assert!(said.contains("16 steps of 175 mm, each 244 mm deep"), "{said}");
    assert!(!said.contains("over a head"), "{said}");
    let outer = fronts(&r, Point2::new(1200.0, 5000.0));
    assert_eq!((outer.len(), outer[0]), (15, Point3::new(1200.0, 5000.0, 175.0)));
    // Nine treads of 20 degrees on, it has gone half round.
    assert_eq!(outer[9], Point3::new(-1200.0, 5000.0, 1750.0));
    // Twice round between two low floors, a head meets the tread over it.
    let said = call(&mut r, "stair", r#"{"from":[0,9000],"to":[1200,9000],"degrees":-720,"wide":1200}"#);
    assert!(said.contains("1273 mm are over a head"), "{said}");
}

#[test]
fn a_level_that_moves_makes_the_steps_anew() {
    let mut r = house();
    call(&mut r, "stair", r#"{"from":[5000,0],"to":[6000,0]}"#);
    let (id, foot) = (stair(&r).meta.id.clone(), Point2::new(5000.0, 0.0));
    let first = |r: &Rig| r.pad.book().parts.iter().find(|p| p.meta.id == id).unwrap().def.places.first().unwrap().id;
    let was = first(&r);
    // 300 mm higher: two steps more, going on as the last ones did.
    let said = call(&mut r, "level", r#"{"name":"First","level":3100}"#);
    assert!(said.contains("Stair has 18 steps of 172 mm, 16 before"), "{said}");
    let treads = fronts(&r, foot);
    assert_eq!((treads.len(), treads[16]), (17, Point3::new(9480.0, 0.0, round(3100.0 * 17.0 / 18.0))));
    assert_eq!(first(&r), was, "a tread that stays keeps its number");
    // The floor under it goes up: fewer steps, from the new floor.
    let said = call(&mut r, "level", r#"{"name":"Ground","level":600}"#);
    assert!(said.contains("Stair has 15 steps of 167 mm, 18 before"), "{said}");
    let treads = fronts(&r, foot);
    assert_eq!((treads.len(), treads[0].z), (14, round(600.0 + 2500.0 / 15.0)));
    // A level that it does not reach changes nothing of it, and one that is passed neither.
    call(&mut r, "level", r#"{"name":"Roof","level":6300}"#);
    call(&mut r, "level", r#"{"name":"Landing","level":1800}"#);
    call(&mut r, "level", r#"{"name":"Landing","level":2000}"#);
    assert_eq!(fronts(&r, foot), treads);
    // A few millimetres change no number, only how high each step is.
    let said = call(&mut r, "level", r#"{"name":"First","level":3115}"#);
    assert!(said.contains("Stair has 15 steps of 168 mm") && !said.contains("before"), "{said}");
}

#[test]
fn what_walks_badly_is_told_and_what_makes_no_stair_is_refused() {
    let mut r = house();
    let said = call(&mut r, "stair", r#"{"from":[0,0],"to":[0,100],"rise":240,"going":180}"#);
    assert!(said.contains("a step of 233 mm is high: 140 to 200 walk well"), "{said}");
    let said = call(&mut r, "stair", r#"{"from":[0,0],"to":[0,100],"rise":100}"#);
    assert!(said.contains("a step of 100 mm is low"), "{said}");
    let said = call(&mut r, "stair", r#"{"from":[0,0],"to":[0,100],"going":400}"#);
    assert!(said.contains("two steps up and one along are 750 mm"), "{said}");
    let before = r.pad.book().to_json();
    for (args, why) in [
        (r#"{"from":[0,0],"to":[0,0]}"#, "a way to go"),
        (r#"{"from":[0,0],"to":[9,0],"levels":["First","Ground"]}"#, "name the lower one first"),
        (r#"{"from":[0,0],"to":[9,0],"levels":["Ground","Attic"]}"#, "no level is called Attic"),
        (r#"{"from":[0,0],"to":[9,0],"levels":["Ground","First"],"storey":3000}"#, "one of the two"),
        (r#"{"from":[0,0],"to":[900,0],"degrees":360,"going":280}"#, "leave out `going`"),
        (r#"{"from":[0,0],"to":[900,0],"degrees":0}"#, "less than half a turn"),
        (r#"{"from":[0,0],"to":[900,0],"rise":0.1}"#, "1,000 steps"),
        (r#"{"from":[0,0],"to":[900,0],"going":900000}"#, "leaves model space"),
    ] {
        let said = r.pad.call("stair", &json::parse(args).unwrap(), vec![]).unwrap_err().to_string();
        assert!(said.contains(why), "{args}: {said}");
    }
    assert_eq!(r.pad.book().to_json(), before);
    // Without a level over it, the height is asked for.
    for name in ["First", "Roof"] {
        call(&mut r, "level", &format!(r#"{{"name":"{name}","remove":true}}"#));
    }
    let bare = json::parse(r#"{"from":[0,0],"to":[900,0]}"#).unwrap();
    assert!(r.pad.call("stair", &bare, vec![]).unwrap_err().to_string().contains("give `storey`"));
    let said = call(&mut r, "stair", r#"{"from":[0,0],"to":[900,0],"storey":3000}"#);
    assert!(said.contains("17 steps of 176 mm") && said.contains("the last one is the floor"), "{said}");
}
