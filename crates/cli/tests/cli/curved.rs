//! Outlines with an ellipse or a smooth curve (6.6): a curved wall drawn by hand stands, is cut and seen from a side, and takes
//! what any other solid does. Each holds what its curve says, within the hundredth of a millimetre that its arcs lie off it.

use crate::bench::{act, call, click, pad};
use crate::simple::{built, last, parts};
use ludwig_book::model::{Body, Item};
use ludwig_engine::solids::Solids;
use ludwig_kernel::SolidKernel;
use ludwig_plane::curve::{Curve, Free};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::{Command, Pad};
use std::f64::consts::PI;

const HIGH: f64 = 2700.0;
const THICK: f64 = 250.0;

fn newest(pad: &Pad) -> &Item {
    pad.book().sheet(pad.active_sheet()).unwrap().live().last().unwrap()
}

fn drawn(pad: &mut Pad, row: &str, args: &str) -> String {
    call(pad, row, args);
    newest(pad).meta.id.clone()
}

fn curves(item: &Item) -> Vec<Curve> {
    let Body::Path(p) = &item.body else { panic!("a path") };
    p.path.curves().to_vec()
}

fn frees(item: &Item) -> Vec<Free> {
    curves(item).into_iter().filter_map(|c| if let Curve::Free(f) = c { Some(f) } else { None }).collect()
}

/// Within so many parts of a million.
fn about(got: f64, want: f64, parts: f64) {
    assert!((got - want).abs() <= parts * 1e-6 * want.abs(), "{got} is not {want}: {}", (got - want) / want);
}

/// A wall along a smooth curve through four points, drawn by hand; how much of a plan it covers.
fn wall(pad: &mut Pad) -> f64 {
    act(pad, r#"{"do":"pick","tool":"smooth_curve"}"#);
    for (x, y) in [(0.0, 0.0), (2500.0, 900.0), (5000.0, -200.0), (8000.0, 600.0)] {
        click(pad, Point2::new(x, y));
    }
    act(pad, r#"{"do":"finish"}"#);
    let item = newest(pad);
    let (id, line) = (item.meta.id.clone(), frees(item));
    assert_eq!(line.len(), 3);
    let beside = drawn(pad, "offset", &format!(r#"{{"item":"{id}","side":"left","distance":{THICK}}}"#));
    let other = curves(newest(pad));
    let [first, last] = [0, other.len() - 1].map(|i| other[i].ends().unwrap());
    let end = |p: Point2, q: Point2| format!(r#"{{"refs":[[{},{}],[{},{}]]}}"#, p.x, p.y, q.x, q.y);
    let one = drawn(pad, "line", &end(line[0].start(), first.0));
    let two = drawn(pad, "line", &end(line[2].end(), last.1));
    call(pad, "join", &format!(r#"{{"items":["{id}","{one}","{beside}","{two}"]}}"#));
    act(pad, r#"{"do":"pick","tool":"extrude"}"#);
    act(pad, &format!(r#"{{"do":"text","text":"{HIGH}"}}"#));
    click(pad, line[1].at(0.5));
    // Square to its line all along, it covers the length by the thickness, less half its square for each radian it turns.
    let long: f64 = line.iter().map(Free::length).sum();
    let (a, b) = (line[0].tangent(0.0).vec(), line[2].tangent(1.0).vec());
    let turn = a.perp().dot(b).asin();
    long * THICK - THICK * THICK / 2.0 * turn
}

/// The curves of each line on the newest sheet of that name.
fn lines(pad: &Pad, name: &str) -> Vec<Vec<Curve>> {
    pad.book().sheets.iter().rfind(|s| s.head.name == name).unwrap().live().map(curves).collect()
}

#[test]
fn a_curved_wall_drawn_by_hand_stands_and_is_cut_and_seen_from_a_side() {
    let mut pad = pad(true);
    let area = wall(&mut pad);
    let solid = built(pad.book())[0].clone();
    about(solid.volume, area * HIGH, 5.0);
    let room = solid.room.unwrap();
    assert_eq!([room[2], room[5]], [0.0, HIGH]);
    // A plan cuts it all along: one closed line, near the line that was drawn.
    call(&mut pad, "floor_plan", r#"{"level":1000,"name":"Plan"}"#);
    let [plan] = &lines(&pad, "Plan")[..] else { panic!("one area is cut") };
    let near =
        |p: Point2| plan.iter().map(|c| c.nearest(p).map_or(f64::MAX, |(_, q)| q.distance(p))).fold(f64::MAX, f64::min);
    let line = pad.book().sheets.iter().flat_map(|s| s.live()).find(|i| frees(i).len() == 3).unwrap();
    for curve in frees(line) {
        for k in 0..=16 {
            assert!(near(curve.at(f64::from(k) / 16.0)) < 0.011);
        }
    }
    // From the south it has its foot and its head, each a line for each curve drawn, and the uprights of its ends: no line
    // shows where two of its pieces meet.
    call(&mut pad, "elevation", r#"{"from":[-1000,-3000],"to":[9000,-3000],"name":"South"}"#);
    let seen = lines(&pad, "South");
    assert!(seen.iter().all(|l| l.len() == 1), "{seen:?}");
    let ends: Vec<_> = seen.iter().map(|l| l[0].ends().unwrap()).collect();
    let level = ends.iter().filter(|(a, b)| (a.y - b.y).abs() < 1e-6).count();
    let upright = ends.iter().filter(|(a, b)| (a.x - b.x).abs() < 1e-6 && (b.y - a.y - HIGH).abs() < 1e-6).count();
    assert_eq!((seen.len(), level, upright), (11, 8, 3));
}

/// How much a solid of the project holds.
fn volume(pad: &Pad, id: &str) -> f64 {
    built(pad.book()).iter().find(|s| s.part.0 == id).unwrap().volume
}

fn extruded(pad: &mut Pad, args: &str) -> String {
    call(pad, "extrude", args);
    last(pad).0
}

#[test]
fn a_curved_wall_takes_a_window_and_a_wall_beside_it() {
    let mut pad = pad(true);
    let area = wall(&mut pad);
    let id = last(&pad).0;
    let window = drawn(&mut pad, "rectangle", r#"{"corners":[[3000,-1000],[4200,2000]]}"#);
    let window = extruded(&mut pad, &format!(r#"{{"outline":"{window}","depth":1200,"level":900,"name":"Window"}}"#));
    let straight = drawn(&mut pad, "rectangle", r#"{"corners":[[2000,500],[2250,4000]]}"#);
    let straight = extruded(&mut pad, &format!(r#"{{"outline":"{straight}","depth":{HIGH},"name":"Straight"}}"#));
    // What a cut takes and what is common to both are the whole; a join and what is common to both are the two.
    for (other, row) in [(window, "subtract"), (straight, "union")] {
        let two = [area * HIGH, volume(&pad, &other)];
        call(&mut pad, "intersect", &format!(r#"{{"part":"{id}","with":["{other}"]}}"#));
        let common = volume(&pad, &id);
        assert!(common > 0.0 && common < two[1]);
        pad.command(Command::Undo).unwrap();
        call(&mut pad, row, &format!(r#"{{"part":"{id}","with":["{other}"]}}"#));
        let want = if row == "union" { two[0] + two[1] - common } else { two[0] - common };
        about(volume(&pad, &id), want, 5.0);
        pad.command(Command::Undo).unwrap();
    }
}

#[test]
fn an_oval_block_is_hollowed_and_its_rim_is_cut_and_rounded() {
    let mut pad = pad(true);
    let oval = drawn(&mut pad, "ellipse", r#"{"center":[0,0],"axis_ends":[[900,0]],"half_width":600}"#);
    let round: f64 = frees(newest(&pad)).iter().map(Free::length).sum();
    let (area, high) = (PI * 900.0 * 600.0, 500.0);
    // What lies within `d` of the outline, on a level.
    let band = |d: f64| round * d - PI * d * d;
    let id = extruded(&mut pad, &format!(r#"{{"outline":"{oval}","depth":{high}}}"#));
    about(volume(&pad, &id), area * high, 5.0);
    call(&mut pad, "rim", &format!(r#"{{"part":"{id}","face":"front","cut":20}}"#));
    about(volume(&pad, &id), area * high - (round * 200.0 - PI * 8000.0 / 3.0), 5.0);
    call(&mut pad, "rim", &format!(r#"{{"part":"{id}","face":"front","round":20}}"#));
    let rounded = volume(&pad, &id);
    assert!(rounded < area * high && rounded > area * high - round * 200.0);
    call(&mut pad, "rim", &format!(r#"{{"part":"{id}","face":"front","round":0}}"#));
    call(&mut pad, "shell", &format!(r#"{{"part":"{id}","thick":40,"open":["front"]}}"#));
    about(volume(&pad, &id), band(40.0) * high + (area - band(40.0)) * 40.0, 5.0);
}

#[test]
fn an_outline_goes_along_a_smooth_curve_and_an_ellipse_is_turned() {
    let mut pad = pad(true);
    let way = drawn(&mut pad, "smooth_curve", r#"{"refs":[[0,0],[2500,900],[5000,-200],[8000,600]]}"#);
    let long: f64 = frees(newest(&pad)).iter().map(Free::length).sum();
    let bar = drawn(&mut pad, "rectangle", r#"{"corners":[[0,3000],[60,3040]]}"#);
    call(&mut pad, "sweep", &format!(r#"{{"outline":"{bar}","item":"{way}","rise":900}}"#));
    about(volume(&pad, &last(&pad).0), 2400.0 * long, 50.0);
    // By the way that its middle goes round.
    let oval = drawn(&mut pad, "ellipse", r#"{"center":[2000,8000],"axis_ends":[[2300,8000]],"half_width":150}"#);
    let axis = drawn(&mut pad, "line", r#"{"refs":[[0,7000],[0,9000]]}"#);
    call(&mut pad, "revolve", &format!(r#"{{"outline":"{oval}","axis":{{"item":"{axis}"}}}}"#));
    about(volume(&pad, &last(&pad).0), PI * 300.0 * 150.0 * 2.0 * PI * 2000.0, 20.0);
    let mut solids = Solids::new(Box::new(SolidKernel::default()));
    solids.follow(pad.book());
    let file = solids.step(pad.book(), "").unwrap();
    assert_eq!(file.text.matches("MANIFOLD_SOLID_BREP").count(), 2);
}

#[test]
fn an_oval_room_has_walls_of_one_thickness() {
    let mut pad = pad(true);
    let outer = drawn(&mut pad, "ellipse", r#"{"center":[0,0],"axis_ends":[[3000,0]],"half_width":1800}"#);
    let round: f64 = frees(newest(&pad)).iter().map(Free::length).sum();
    let inner = drawn(&mut pad, "offset", &format!(r#"{{"item":"{outer}","side":"left","distance":{THICK}}}"#));
    call(&mut pad, "extrude", &format!(r#"{{"outline":"{outer}","holes":["{inner}"],"depth":{HIGH}}}"#));
    about(built(pad.book())[0].volume, (round * THICK - PI * THICK * THICK) * HIGH, 5.0);
    call(&mut pad, "extrude", &format!(r#"{{"outline":"{outer}","holes":[],"depth":200,"name":"Slab"}}"#));
    about(built(pad.book())[1].volume, PI * 3000.0 * 1800.0 * 200.0, 1.0);
    assert_eq!((parts(&pad).len(), last(&pad).0.is_empty()), (2, false));
}
