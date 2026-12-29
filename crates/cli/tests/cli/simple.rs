//! Box, Cylinder, Cone, Sphere, Ring and Helix (V320, V336): each has the volume its formula says, by hand and by call alike, stands
//! where it was put, and has other sizes later without a new solid.

use crate::bench::{act, call, click, pad};
use ludwig_book::json;
use ludwig_book::model::{Book, Part, PartId};
use ludwig_book::placed::{is_outlines, listed};
use ludwig_book::section::Bulk;
use ludwig_book::simple::{Simple, simple};
use ludwig_engine::solids::Solids;
use ludwig_kernel::SolidKernel;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::Pad;
use std::f64::consts::PI;

pub fn built(book: &Book) -> Vec<Bulk> {
    let mut solids = Solids::new(Box::new(SolidKernel::default()));
    solids.follow(book);
    let built = solids.built(book, None);
    assert!(built.left.is_empty(), "{:?}", built.left);
    built.solids
}

pub fn parts(pad: &Pad) -> Vec<&Part> {
    pad.book().parts.iter().filter(|p| !p.meta.deleted).collect()
}

pub fn last(pad: &Pad) -> PartId {
    parts(pad).last().unwrap().id()
}

pub fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} is not {b}");
}

/// The one solid there is: how much it holds, and the room it takes.
fn alone(pad: &Pad, volume: f64, room: [f64; 6]) {
    let solids = built(pad.book());
    assert_eq!(solids.len(), 1);
    close(solids[0].volume, volume);
    for (a, b) in solids[0].room.unwrap().into_iter().zip(room).filter(|(_, b)| !b.is_nan()) {
        assert!((a - b).abs() < 1e-6, "{:?} is not {room:?}", solids[0].room);
    }
}

type Case = (&'static str, &'static str, &'static [(f64, f64)], f64, [f64; 6]);

/// The command, its call, the hand's picks, and what comes of either.
fn cases() -> [Case; 6] {
    [
        (
            "box",
            r#"{"corners":[[0,0],[600,400]],"height":900}"#,
            &[(0.0, 0.0), (600.0, 400.0), (600.0, 1300.0)],
            600.0 * 400.0 * 900.0,
            [0.0, 0.0, 0.0, 600.0, 400.0, 900.0],
        ),
        (
            "cylinder",
            r#"{"center":[1000,500],"radius":200,"height":2700}"#,
            &[(1000.0, 500.0), (1200.0, 500.0), (1200.0, 3200.0)],
            PI * 200.0 * 200.0 * 2700.0,
            [800.0, 300.0, 0.0, 1200.0, 700.0, 2700.0],
        ),
        (
            "cone",
            r#"{"center":[1000,500],"radius":300,"height":900}"#,
            &[(1000.0, 500.0), (1300.0, 500.0), (1300.0, 1400.0)],
            PI * 300.0 * 300.0 * 900.0 / 3.0,
            [700.0, 200.0, 0.0, 1300.0, 800.0, 900.0],
        ),
        (
            "sphere",
            r#"{"center":[1000,500],"radius":300}"#,
            &[(1000.0, 500.0), (1300.0, 500.0)],
            4.0 / 3.0 * PI * 300.0_f64.powi(3),
            [700.0, 200.0, -300.0, 1300.0, 800.0, 300.0],
        ),
        (
            "ring",
            r#"{"center":[1000,500],"radius":500,"tube":50}"#,
            &[(1000.0, 500.0), (1500.0, 500.0), (1550.0, 500.0)],
            2.0 * PI * PI * 500.0 * 50.0 * 50.0,
            [450.0, -50.0, -50.0, 1550.0, 1050.0, 50.0],
        ),
        // The hand's five turns, and a bar a tenth as thick as its way round. The room is that of the bar's middle and its end.
        (
            "helix",
            r#"{"center":[1000,500],"radius":300,"height":900,"turns":5,"tube":30}"#,
            &[(1000.0, 500.0), (1300.0, 500.0), (1300.0, 1400.0)],
            PI * 30.0 * 30.0 * (10.0 * PI * 300.0).hypot(900.0),
            [f64::NAN; 6],
        ),
    ]
}

#[test]
fn each_shape_holds_what_its_formula_says_by_hand_and_by_call() {
    for (id, args, picks, volume, room) in cases() {
        let mut called = pad(true);
        call(&mut called, id, args);
        alone(&called, volume, room);
        let mut by_hand = pad(true);
        act(&mut by_hand, &format!(r#"{{"do":"pick","tool":"{id}"}}"#));
        for (x, y) in picks {
            click(&mut by_hand, Point2::new(*x, *y));
        }
        assert_eq!(parts(&by_hand).len(), 1, "{id}: {:?}", by_hand.chrome().notice);
        alone(&by_hand, volume, room);
        let [a, b] = [&called, &by_hand].map(|pad| parts(pad)[0].def.clone());
        assert_eq!(a.name, b.name, "{id}");
        // What a hand picks is a distance, true to the last place but one.
        assert!(a.how == b.how || id == "helix", "{id}");
        // One undo takes the whole of it back.
        act(&mut by_hand, r#"{"do":"undo"}"#);
        assert!(parts(&by_hand).is_empty(), "{id}");
        assert_eq!(by_hand.book().sheets.iter().filter(|s| !s.head.meta.deleted && is_outlines(s)).count(), 0);
    }
}

#[test]
fn what_is_typed_first_needs_no_pick() {
    for (id, sizes, volume) in [
        ("cylinder", "[200,2700]", PI * 200.0 * 200.0 * 2700.0),
        ("cone", "[300,900,100]", PI * 900.0 / 3.0 * (300.0 * 300.0 + 300.0 * 100.0 + 100.0 * 100.0)),
        ("sphere", "300", 4.0 / 3.0 * PI * 300.0_f64.powi(3)),
        ("ring", "[500,50]", 2.0 * PI * PI * 500.0 * 50.0 * 50.0),
        ("helix", "[300,900,2.5,40]", PI * 40.0 * 40.0 * (5.0 * PI * 300.0).hypot(900.0)),
    ] {
        let mut pad = pad(true);
        act(&mut pad, &format!(r#"{{"do":"pick","tool":"{id}"}}"#));
        act(&mut pad, &format!(r#"{{"do":"text","text":"{sizes}"}}"#));
        for n in 1..=2 {
            click(&mut pad, Point2::new(2000.0 * f64::from(n), 0.0));
            assert_eq!(parts(&pad).len(), n as usize, "{id}: one click each");
        }
        built(pad.book()).iter().for_each(|s| close(s.volume, volume));
    }
}

const SPRING: &str = r#""radius":300,"height":900,"turns":5,"tube":20"#;

#[test]
fn a_helix_turns_the_other_way_by_tab_and_by_call_and_keeps_it_when_its_sizes_change() {
    let mut pad = pad(true);
    let way = |pad: &Pad| match simple(pad.book(), parts(pad).last().unwrap()) {
        Some(Simple::Helix(helix)) => helix.turns,
        other => panic!("{other:?}"),
    };
    act(&mut pad, r#"{"do":"pick","tool":"helix"}"#);
    act(&mut pad, r#"{"do":"cycle"}"#);
    for (x, y) in [(0.0, 0.0), (300.0, 0.0), (300.0, 900.0)] {
        click(&mut pad, Point2::new(x, y));
    }
    assert_eq!(way(&pad), -5.0);
    let id = last(&pad).0;
    call(&mut pad, "helix", &format!(r#"{{"part":"{id}","turns":3}}"#));
    assert_eq!(way(&pad), -3.0);
    call(&mut pad, "helix", &format!(r#"{{"part":"{id}","ccw":true}}"#));
    assert_eq!(way(&pad), 3.0);
}

#[test]
fn a_copy_of_a_helix_keeps_its_own_bar() {
    let mut pad = pad(true);
    call(&mut pad, "helix", &format!(r#"{{"center":[0,0],{SPRING}}}"#));
    let one = last(&pad);
    call(&mut pad, "copy", &format!(r#"{{"parts":["{}"],"base":[0,0],"target":[2000,0]}}"#, one.0));
    let two = last(&pad);
    let bar = |pad: &Pad, id: &PartId| match simple(pad.book(), pad.book().part(id).unwrap()) {
        Some(Simple::Helix(helix)) => helix.tube,
        other => panic!("{other:?}"),
    };
    if one != two {
        call(&mut pad, "helix", &format!(r#"{{"part":"{}","tube":10}}"#, two.0));
        assert_eq!((bar(&pad, &one), bar(&pad, &two)), (20.0, 10.0));
    }
    built(pad.book());
}

#[test]
fn a_size_changes_later_and_the_solid_stays_where_it_stands() {
    let mut pad = pad(true);
    let thick = |pad: &Pad, id: &PartId| built(pad.book()).into_iter().find(|s| s.part == *id).unwrap().volume;
    for (id, args, change, volume) in [
        ("cylinder", r#""radius":200,"height":2700"#, r#""radius":100"#, PI * 100.0 * 100.0 * 2700.0),
        ("cylinder", r#""radius":200,"height":2700"#, r#""height":10"#, PI * 200.0 * 200.0 * 10.0),
        ("cone", r#""radius":300,"height":900"#, r#""top":300"#, PI * 300.0 * 300.0 * 900.0),
        ("cone", r#""radius":300,"height":900,"top":100"#, r#""top":0,"height":90"#, PI * 300.0 * 300.0 * 30.0),
        ("sphere", r#""radius":300"#, r#""radius":30"#, 4.0 / 3.0 * PI * 30.0_f64.powi(3)),
        ("ring", r#""radius":500,"tube":50"#, r#""tube":5"#, 2.0 * PI * PI * 500.0 * 25.0),
        ("helix", SPRING, r#""tube":10"#, PI * 100.0 * (10.0 * PI * 300.0).hypot(900.0)),
        ("helix", SPRING, r#""turns":1.5,"height":300"#, PI * 400.0 * (3.0 * PI * 300.0).hypot(300.0)),
        ("helix", SPRING, r#""radius":100,"ccw":false"#, PI * 400.0 * (10.0 * PI * 100.0).hypot(900.0)),
    ] {
        call(&mut pad, id, &format!(r#"{{"center":[1000,500],"level":1500,{args}}}"#));
        let (part, count) = (last(&pad), parts(&pad).len());
        let was = pad.book().part(&part).unwrap().def.clone();
        call(&mut pad, id, &format!(r#"{{"part":"{}",{change}}}"#, part.0));
        assert_eq!(parts(&pad).len(), count);
        let now = &pad.book().part(&part).unwrap().def;
        assert_eq!((&now.places, &now.outline, &now.name), (&was.places, &was.outline, &was.name));
        close(thick(&pad, &part), volume);
    }
}

#[test]
fn the_halves_lie_on_one_sheet_that_is_no_drawing_and_go_with_the_last_solid() {
    let mut pad = pad(true);
    let before = pad.book().sheets.iter().filter(|s| listed(s)).count();
    for (id, args) in [
        ("cone", r#""radius":300,"height":900"#),
        ("ring", r#""radius":500,"tube":50"#),
        ("ring", r#""radius":400,"tube":50"#),
    ] {
        call(&mut pad, id, &format!(r#"{{"center":[0,0],{args}}}"#));
    }
    let halves = |pad: &Pad| pad.book().sheets.iter().filter(|s| !s.head.meta.deleted && is_outlines(s)).count();
    assert_eq!((halves(&pad), pad.book().sheets.iter().filter(|s| listed(s)).count()), (1, before));
    // The two rings go round one line.
    let sheet = pad.book().sheets.iter().find(|s| is_outlines(s)).unwrap();
    assert_eq!(sheet.live().count(), 4);
    let all: Vec<String> = parts(&pad).iter().map(|p| json::to_string(&p.meta.id)).collect();
    call(&mut pad, "delete_solid", &format!(r#"{{"parts":[{}]}}"#, all.join(",")));
    assert_eq!((parts(&pad).len(), halves(&pad)), (0, 0));
}
