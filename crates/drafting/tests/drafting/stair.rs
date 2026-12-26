//! OC15c: a stair from one level to another, by hand and by call, and what a level that moves makes of it.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::about::Role;
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_book::model::{Body, How, Item, Part};
use ludwig_sketchbook::{Point2, Point3, Vec2, Vec3};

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

/// The treads and the landing of the last stair.
fn both(r: &Rig) -> [&Part; 2] {
    let mut live = r.pad.book().parts.iter().filter(|p| !p.meta.deleted).rev();
    let landing = live.next().unwrap();
    [live.next().unwrap(), landing]
}

fn outline<'a>(r: &'a Rig, part: &Part) -> &'a Item {
    r.pad.book().sheet(&part.def.of).unwrap().item(&part.def.outline).unwrap()
}

/// Where the middle of each tread's front stands, at its top, and the corners of the landing at its own.
fn turned(r: &Rig, foot: Point2) -> (Vec<Point3>, Vec<Point3>) {
    let [treads, landing] = both(r);
    let tops = |part: &Part, at: Point2| -> Vec<Point3> {
        let How::Depth(thick) = part.def.how else { panic!() };
        part.def.places.iter().map(|p| p.frame.to_world(at).unwrap() + Vec3::new(0.0, 0.0, thick)).collect()
    };
    let Body::Path(path) = &outline(r, landing).body else { panic!() };
    let corners = path.path.curves().iter().flat_map(|c| tops(landing, c.at(0.0))).collect();
    (tops(treads, foot), corners)
}

#[test]
fn a_stair_goes_on_from_a_landing_to_either_side_or_back() {
    let foot = Point2::new(5000.0, 0.0);
    let stand = |landing: i32| {
        let mut r = house();
        let args = format!(r#"{{"from":[5000,0],"to":[6000,0],"landing":{landing}}}"#);
        let said = call(&mut r, "stair", &args);
        assert!(said.contains("16 steps of 175 mm, each 280 mm deep, step 8 a landing"), "{said}");
        let [treads, landing] = both(&r);
        assert_eq!((treads.def.name.as_str(), landing.def.name.as_str()), ("Stair", "Stair landing"));
        assert_eq!([treads, landing].map(|p| p.def.about.role), [Some(Role::Stair); 2]);
        turned(&r, foot)
    };
    // Every step lies one rise over the last, the landing in its place.
    let (left, square) = stand(90);
    let heights = |treads: &[Point3]| treads.iter().map(|p| p.z).collect::<Vec<_>>();
    let even: Vec<f64> = (1..16).filter(|k| *k != 8).map(|k| 175.0 * f64::from(k)).collect();
    assert_eq!(heights(&left), even);
    // Seven treads of 280 mm, the landing as long as the stair is wide, and on from its side.
    let at = |x: f64, y: f64| Point3::new(x, y, 1400.0);
    assert_eq!(square, [at(6960.0, -500.0), at(7960.0, -500.0), at(7960.0, 500.0), at(6960.0, 500.0)]);
    assert_eq!((left[6], left[7]), (Point3::new(6680.0, 0.0, 1225.0), Point3::new(7460.0, 500.0, 1575.0)));
    assert_eq!(left[13], Point3::new(7460.0, 500.0 + 6.0 * 280.0, 2625.0));
    // Back beside itself, 100 mm between the two.
    let (back, long) = stand(180);
    assert_eq!(long, [at(6960.0, -500.0), at(7960.0, -500.0), at(7960.0, 1600.0), at(6960.0, 1600.0)]);
    assert_eq!((back[7], back[13]), (Point3::new(6960.0, 1100.0, 1575.0), Point3::new(5280.0, 1100.0, 2625.0)));
    // To the right it is the mirror of that, to the bit.
    for (one, other) in [(90, -90), (180, -180)] {
        let mirror = |p: &Point3| Point3::new(p.x, -p.y, p.z);
        let ((a, mut b), (c, d)) = (stand(one), stand(other));
        b.reverse();
        b.rotate_left(3);
        let (a, b): (Vec<_>, Vec<_>) = (a.iter().map(mirror).collect(), b.iter().map(mirror).collect());
        assert_eq!(a, c);
        assert!(b.iter().all(|p| d.contains(p)), "{b:?} {d:?}");
    }
}

#[test]
fn by_hand_the_third_pick_says_where_a_stair_goes_on() {
    let foot = Point2::new(5000.0, 0.0);
    for (at, landing) in
        [([7400.0, 3000.0], 90), ([7400.0, -3000.0], -90), ([5000.0, 1500.0], 180), ([5000.0, -10.0], -180)]
    {
        let (mut typed, mut hand) = (house(), house());
        hand.cmd(r#"{"do":"pick","tool":"stair"}"#);
        hand.cmd(r#"{"do":"cycle"}"#);
        hand.cmd(r#"{"do":"cycle"}"#);
        hand.pick(foot);
        hand.pick(Point2::new(6000.0, 0.0));
        assert!(hand.pad.book().parts.iter().all(|p| p.meta.deleted), "it waits for the third");
        hand.pick(Point2::new(at[0], at[1]));
        // A pick on open ground lies a little beside the place it means.
        let Body::Path(path) = &outline(&hand, both(&hand)[0]).body else { panic!() };
        let Point2 { x, y } = path.path.curves()[0].at(0.0) + Vec2::new(0.0, 500.0);
        assert!(foot.distance(Point2::new(x, y)) < 50.0);
        let ends = format!(r#""from":[{x:?},{y:?}],"to":[{:?},{y:?}]"#, x + 1000.0);
        call(&mut typed, "stair", &format!(r#"{{{ends},"landing":{landing}}}"#));
        assert_eq!(turned(&hand, foot), turned(&typed, foot), "{landing}");
        hand.cmd(r#"{"do":"undo"}"#);
        assert!(hand.pad.book().parts.iter().all(|p| p.meta.deleted), "one undo takes both");
    }
}

#[test]
fn a_landing_goes_along_when_a_level_moves() {
    let mut r = house();
    let foot = Point2::new(5000.0, 0.0);
    call(&mut r, "stair", r#"{"from":[5000,0],"to":[6000,0],"landing":180}"#);
    // Beside it another one, whose landing is as high.
    call(&mut r, "stair", r#"{"from":[5000,9000],"to":[6000,9000],"landing":90,"landing_step":8}"#);
    let (was, square) = turned(&r, Point2::new(5000.0, 9000.0));
    let said = call(&mut r, "level", r#"{"name":"First","level":3150}"#);
    assert!(said.contains("Stair has 18 steps of 175 mm, 16 before"), "{said}");
    let (now, on) = turned(&r, Point2::new(5000.0, 9000.0));
    let near = |a: Point3, b: Point3| a.distance(b) < 1e-9;
    assert_eq!((now.len(), on), (16, square), "it stays the eighth step");
    assert!(was.iter().zip(&now).all(|(a, b)| near(*a, *b)), "what stood still fits");
    assert!(near(now[15], Point3::new(7460.0, 9500.0 + 8.0 * 280.0, 17.0 * 175.0)), "{now:?}");
    // Its foot goes up: each step is higher or lower, and the landing with them.
    call(&mut r, "level", r#"{"name":"Ground","level":90}"#);
    let (treads, on) = turned(&r, foot);
    let rise = (treads[1].z - treads[0].z, treads[7].z - treads[6].z);
    assert!((rise.1 - 2.0 * rise.0).abs() < 1e-9 && (on[0].z - treads[6].z - rise.0).abs() < 1e-9, "{treads:?} {on:?}");
    // Far lower: one tread stays over the landing.
    let said = call(&mut r, "level", r#"{"name":"First","level":1000}"#);
    assert!(said.contains("Stair has 10 steps of 91 mm"), "{said}");
    // And from one tread it goes on as the lower flight does.
    call(&mut r, "level", r#"{"name":"First","level":2190}"#);
    let (treads, _) = turned(&r, Point2::new(5000.0, 9000.0));
    assert!((treads[9].y - treads[8].y - 280.0).abs() < 1e-9 && (treads[9].x - treads[8].x).abs() < 1e-9, "{treads:?}");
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
        (r#"{"from":[0,0],"to":[900,0],"landing":45}"#, "90 or 180 degrees"),
        (r#"{"from":[0,0],"to":[900,0],"landing":90,"degrees":90}"#, "one of the two"),
        (r#"{"from":[0,0],"to":[900,0],"landing":90,"landing_step":1}"#, "one step at least under it"),
        (r#"{"from":[0,0],"to":[900,0],"landing":90,"landing_step":15}"#, "one step at least under it"),
        (r#"{"from":[0,0],"to":[900,0],"landing_step":8}"#, "give `landing`"),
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
