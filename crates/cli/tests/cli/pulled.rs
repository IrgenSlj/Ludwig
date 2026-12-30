//! One end of solids pulled (1.3a, T11): what lies beyond the middle goes, what runs through it gets longer, and holes, windows
//! and cuts keep their size. What has no corner at that end, or would fold over, is refused by name, and nothing changes.

use crate::bench::{act, call, pad};
use crate::lofted::{drawn, refused};
use crate::simple::{built, last, parts};
use ludwig_book::model::Body;
use ludwig_book::section::Bulk;
use ludwig_sketchbook::pad::Pad;

fn rect(pad: &mut Pad, [a, b, c, d]: [f64; 4]) -> String {
    drawn(pad, "rectangle", &format!(r#"{{"corners":[[{a},{b}],[{c},{d}]]}}"#))
}

fn on(pad: &mut Pad, row: &str, args: &str) {
    let args = args.replace("LAST", &last(pad).0);
    call(pad, row, &args);
}

/// A block of 600 by 400 by 900 with a round hole of 80 near its left side.
fn slab(pad: &mut Pad) {
    let outline = rect(pad, [0.0, 0.0, 600.0, 400.0]);
    drawn(pad, "circle", r#"{"center":[200,150],"radius":80}"#);
    call(pad, "extrude", &format!(r#"{{"outline":"{outline}","depth":900,"name":"It"}}"#));
}

/// A wall 4000 long, 200 thick and 3000 high with a window of 1000 by 1200 through it.
fn wall(pad: &mut Pad) {
    call(pad, "box", r#"{"corners":[[0,0],[4000,200]],"height":3000,"name":"It"}"#);
    let wall = last(pad).0;
    call(pad, "box", r#"{"corners":[[2500,-50],[3500,250]],"height":1200,"level":900,"name":"Window"}"#);
    let window = last(pad).0;
    call(pad, "subtract", &format!(r#"{{"part":"{wall}","with":["{window}"]}}"#));
}

fn swept(pad: &mut Pad, way: &str, more: &str) {
    let bar = rect(pad, [0.0, -900.0, 100.0, -700.0]);
    let way = drawn(pad, "polyline", &format!(r#"{{"refs":{way}}}"#));
    call(pad, "sweep", &format!(r#"{{"outline":"{bar}","item":"{way}","name":"It"{more}}}"#));
}

fn pyramid(pad: &mut Pad) {
    let foot = rect(pad, [0.0, 0.0, 800.0, 400.0]);
    call(pad, "loft", &format!(r#"{{"outline":"{foot}","holes":[],"height":300,"name":"It","at":[600,200]}}"#));
}

/// Of the solid "It" its volume in litres and its room in whole mm, which is not known of what is round.
fn it(pad: &Pad, what: &str) -> (f64, Option<[i64; 6]>) {
    let all = built(pad.book());
    let bulk = all.iter().find(|b| pad.book().part(&b.part).unwrap().def.name == "It");
    let bulk = bulk.unwrap_or_else(|| panic!("{what}: it can't be built"));
    (bulk.volume * 1e-6, bulk.room.map(|room| room.map(|n| n.round() as i64)))
}

const PI: f64 = std::f64::consts::PI;

/// Its volume in litres then, or why not.
type Then = Result<(f64, [i64; 6]), &'static str>;
type Case = (&'static str, fn(&mut Pad), &'static [([[f64; 3]; 2], Then)]);

const CASES: &[Case] = &[
    (
        "a slab with a hole",
        slab,
        &[
            // The far end goes out, and in; the hole near the other end stays.
            ([[600.0, 0.0, 0.0], [900.0, 0.0, 0.0]], Ok((324.0 - PI * 5.76, [0, 0, 0, 900, 400, 900]))),
            ([[600.0, 0.0, 0.0], [500.0, 0.0, 0.0]], Ok((180.0 - PI * 5.76, [0, 0, 0, 500, 400, 900]))),
            // The near end goes, with the hole.
            ([[0.0, 0.0, 0.0], [-300.0, 0.0, 0.0]], Ok((324.0 - PI * 5.76, [-300, 0, 0, 600, 400, 900]))),
            ([[0.0, 400.0, 0.0], [0.0, 1000.0, 0.0]], Ok((540.0 - PI * 5.76, [0, 0, 0, 600, 1000, 900]))),
            // Its top, and its foot.
            ([[0.0, 0.0, 900.0], [0.0, 0.0, 1000.0]], Ok((240.0 - PI * 6.4, [0, 0, 0, 600, 400, 1000]))),
            ([[0.0, 0.0, 0.0], [0.0, 0.0, -100.0]], Ok((240.0 - PI * 6.4, [0, 0, -100, 600, 400, 900]))),
            ([[0.0, 0.0, 0.0], [0.0, 0.0, 100.0]], Ok((192.0 - PI * 5.12, [0, 0, 100, 600, 400, 900]))),
            ([[0.0, 0.0, 900.0], [0.0, 0.0, -100.0]], Err("through its other end")),
            ([[600.0, 0.0, 0.0], [250.0, 0.0, 0.0]], Err("run into a hole")),
            ([[600.0, 0.0, 0.0], [-100.0, 0.0, 0.0]], Err("fold over")),
        ],
    ),
    (
        "a slab on its side",
        |p| {
            slab(p);
            on(p, "rotate", r#"{"parts":["LAST"],"axis_points":[[0,0,0],[1,0,0]],"degrees":90}"#);
        },
        // What was its depth lies along the figure now, what was its breadth stands.
        &[
            ([[0.0, -900.0, 0.0], [0.0, -1000.0, 0.0]], Ok((240.0 - PI * 6.4, [0, -1000, 0, 600, 0, 400]))),
            ([[0.0, 0.0, 400.0], [0.0, 0.0, 1000.0]], Ok((540.0 - PI * 5.76, [0, -900, 0, 600, 0, 1000]))),
        ],
    ),
    (
        "a slab that was turned",
        |p| {
            slab(p);
            on(p, "rotate", r#"{"parts":["LAST"],"base":[0,0],"degrees":90}"#);
        },
        &[
            ([[0.0, 600.0, 0.0], [0.0, 900.0, 0.0]], Ok((324.0 - PI * 5.76, [-400, 0, 0, 0, 900, 900]))),
            // Askew to its sides the corners beyond the middle go.
            ([[0.0, 0.0, 900.0], [0.0, 0.0, 1000.0]], Ok((240.0 - PI * 6.4, [-400, 0, 0, 0, 600, 1000]))),
        ],
    ),
    (
        "a slab that leans",
        |p| {
            slab(p);
            on(p, "rotate", r#"{"parts":["LAST"],"axis_points":[[0,0,0],[1,0,0]],"degrees":30}"#);
        },
        &[
            ([[600.0, 0.0, 0.0], [900.0, 0.0, 0.0]], Ok((324.0 - PI * 5.76, [0, -450, 0, 900, 346, 979]))),
            ([[0.0, 0.0, 900.0], [0.0, 0.0, 1000.0]], Err("it stands at an angle to that")),
        ],
    ),
    (
        // Its left half is cut at 300 and goes no further.
        "half of a slab",
        |p| {
            slab(p);
            let line = drawn(p, "line", r#"{"refs":[[300,-100],[300,500]]}"#);
            on(p, "split", &format!(r#"{{"part":"LAST","by_line":"{line}"}}"#));
        },
        &[
            ([[0.0, 0.0, 0.0], [-300.0, 0.0, 0.0]], Ok((216.0 - PI * 5.76, [-300, 0, 0, 300, 400, 900]))),
            ([[0.0, 400.0, 0.0], [0.0, 800.0, 0.0]], Ok((216.0 - PI * 5.76, [0, 0, 0, 300, 800, 900]))),
            ([[0.0, 0.0, 900.0], [0.0, 0.0, 1000.0]], Ok((120.0 - PI * 6.4, [0, 0, 0, 300, 400, 1000]))),
            ([[300.0, 0.0, 0.0], [500.0, 0.0, 0.0]], Err("a line splits it at that end")),
        ],
    ),
    (
        "a wall with a window",
        wall,
        &[
            // The window lies beyond the middle, and goes along.
            ([[4000.0, 0.0, 0.0], [5000.0, 0.0, 0.0]], Ok((3000.0 - 240.0, [0, 0, 0, 5000, 200, 3000]))),
            ([[0.0, 0.0, 0.0], [-1000.0, 0.0, 0.0]], Ok((3000.0 - 240.0, [-1000, 0, 0, 4000, 200, 3000]))),
            ([[0.0, 0.0, 3000.0], [0.0, 0.0, 3500.0]], Ok((2800.0 - 240.0, [0, 0, 0, 4000, 200, 3500]))),
            // The window runs out on both sides of the wall, and still does.
            ([[0.0, 200.0, 0.0], [0.0, 500.0, 0.0]], Ok((6000.0 - 600.0, [0, 0, 0, 4000, 500, 3000]))),
        ],
    ),
    (
        "a cylinder",
        |p| call(p, "cylinder", r#"{"center":[500,300],"radius":100,"height":900,"name":"It"}"#),
        &[
            ([[500.0, 300.0, 900.0], [500.0, 300.0, 1000.0]], Ok((PI * 10.0, [400, 200, 0, 600, 400, 1000]))),
            ([[600.0, 300.0, 0.0], [800.0, 300.0, 0.0]], Err("no corner of it lies at that end")),
        ],
    ),
    (
        "a cone",
        |p| call(p, "cone", r#"{"center":[500,300],"radius":300,"height":900,"name":"It"}"#),
        &[
            ([[500.0, 300.0, 900.0], [500.0, 300.0, 1000.0]], Ok((PI * 30.0, [200, 0, 0, 800, 600, 1000]))),
            ([[800.0, 300.0, 0.0], [900.0, 300.0, 0.0]], Err("it is turned about an axis")),
        ],
    ),
    (
        "a bar round a corner",
        |p| swept(p, "[[0,0],[2000,0],[2000,1500]]", ""),
        &[
            ([[0.0, 0.0, 0.0], [-500.0, 0.0, 0.0]], Ok((80.0, [-500, -50, 0, 2050, 1500, 200]))),
            ([[2000.0, 1500.0, 0.0], [2000.0, 2000.0, 0.0]], Ok((80.0, [0, -50, 0, 2050, 2000, 200]))),
            ([[0.0, 0.0, 200.0], [0.0, 0.0, 300.0]], Err("it runs along a path")),
        ],
    ),
    (
        "a pyramid",
        pyramid,
        &[
            ([[600.0, 200.0, 300.0], [600.0, 200.0, 600.0]], Ok((64.0, [0, 0, 0, 800, 400, 600]))),
            ([[800.0, 0.0, 0.0], [1200.0, 0.0, 0.0]], Ok((48.0, [0, 0, 0, 1200, 400, 300]))),
        ],
    ),
    (
        "a bent bar",
        |p| call(p, "bar", r#"{"radius":20,"bend":0,"lines":[[[0,0,0],[0,0,900],[800,0,900]]],"name":"It"}"#),
        &[([[0.0, 0.0, 0.0], [0.0, 0.0, -100.0]], Ok((PI * 0.4 * 1.8, [-20, -20, -100, 800, 20, 920])))],
    ),
    (
        "a helix",
        |p| call(p, "helix", r#"{"center":[500,300],"radius":300,"height":900,"turns":2,"tube":30,"name":"It"}"#),
        &[([[500.0, 300.0, 900.0], [500.0, 300.0, 1000.0]], Err("it winds round an axis"))],
    ),
    (
        // Straight at x = 0, round at x = 200, where it has no corner.
        "half a disc",
        |p| {
            let arc = drawn(p, "arc", r#"{"through":[[0,0],[200,200],[0,400]]}"#);
            let line = drawn(p, "line", r#"{"refs":[[0,400],[0,0]]}"#);
            call(p, "join", &format!(r#"{{"items":["{arc}","{line}"]}}"#));
            let outline = p.book().sheet(p.active_sheet()).unwrap().live().last().unwrap().meta.id.clone();
            call(p, "extrude", &format!(r#"{{"outline":"{outline}","depth":900,"name":"It"}}"#));
        },
        &[
            ([[200.0, 200.0, 0.0], [400.0, 200.0, 0.0]], Err("no corner of it lies at that end")),
            ([[0.0, 200.0, 0.0], [-100.0, 200.0, 0.0]], Err("no corner of it lies at the other end")),
            ([[0.0, 0.0, 900.0], [0.0, 0.0, 1000.0]], Ok((PI * 20.0, [0, 0, 0, 200, 400, 1000]))),
        ],
    ),
    (
        "an oval block",
        |p| {
            let outline = drawn(p, "ellipse", r#"{"center":[0,0],"axis_ends":[[900,0]],"half_width":600}"#);
            call(p, "extrude", &format!(r#"{{"outline":"{outline}","depth":900,"name":"It"}}"#));
        },
        &[
            ([[900.0, 0.0, 0.0], [1200.0, 0.0, 0.0]], Err("no corner of it lies at")),
            ([[-900.0, 0.0, 0.0], [-1200.0, 0.0, 0.0]], Err("no corner of it lies at")),
            ([[0.0, 600.0, 0.0], [0.0, 800.0, 0.0]], Err("no corner of it lies at")),
        ],
    ),
    (
        "a turn that climbs",
        |p| {
            let outline = rect(p, [0.0, 300.0, 100.0, 400.0]);
            let axis = drawn(p, "line", r#"{"refs":[[0,0],[1000,0]]}"#);
            let args =
                format!(r#"{{"outline":"{outline}","axis":{{"item":"{axis}"}},"rise":600,"degrees":720,"name":"It"}}"#);
            call(p, "revolve", &args);
        },
        &[
            ([[700.0, 0.0, 0.0], [900.0, 0.0, 0.0]], Err("it winds round an axis")),
            ([[0.0, 0.0, 0.0], [-100.0, 0.0, 0.0]], Err("it winds round an axis")),
        ],
    ),
    (
        "a straight bar",
        |p| swept(p, "[[0,0],[2000,0]]", ""),
        &[
            ([[0.0, 50.0, 0.0], [0.0, 100.0, 0.0]], Err("no corner of it lies at that end")),
            ([[2000.0, 0.0, 0.0], [2500.0, 0.0, 0.0]], Ok((50.0, [0, -50, 0, 2500, 50, 200]))),
        ],
    ),
    (
        "a bar whose ends would cross",
        |p| swept(p, "[[0,0],[1000,0],[1000,500],[2500,500],[2500,-300]]", ""),
        &[([[2500.0, 0.0, 0.0], [500.0, 0.0, 0.0]], Err("fold over"))],
    ),
];

#[test]
fn one_end_of_a_solid_of_each_kind_goes_or_is_refused_by_name() {
    for (name, make, pulls) in CASES {
        let mut p = pad(true);
        make(&mut p);
        let was = built(p.book());
        for (ends, then) in *pulls {
            let before = format!("{:?}", parts(&p));
            let args = format!(r#"{{"parts":["It"],"positions":{ends:?}}}"#);
            match then {
                Err(why) => {
                    let said = refused(&mut p, "stretch", &args);
                    assert!(said.contains("It: ") && said.contains(why), "{name} {ends:?}: {said}");
                    assert_eq!(format!("{:?}", parts(&p)), before, "{name} {ends:?}");
                }
                Ok((litres, room)) => {
                    call(&mut p, "stretch", &args);
                    let (volume, now) = it(&p, &format!("{name} {ends:?}"));
                    assert!((volume - litres).abs() < 1e-4, "{name} {ends:?}: {volume} l is not {litres}");
                    assert_eq!(now.unwrap_or(*room), *room, "{name} {ends:?}");
                    act(&mut p, r#"{"do":"undo"}"#);
                }
            }
            assert_eq!(built(p.book()), was, "{name} {ends:?}");
        }
    }
}

/// Of each solid its name, its volume in litres and the room of all its places.
fn stands(pad: &Pad) -> Vec<(String, f64, [i64; 6])> {
    let of = |b: &Bulk| {
        let name = pad.book().part(&b.part).unwrap().def.name.clone();
        (name, (b.volume * 1e-3).round() / 1e3, b.room.unwrap().map(|n| n.round() as i64))
    };
    built(pad.book()).iter().map(of).collect()
}

fn boxed(pad: &mut Pad, name: &str, [a, b, c, d]: [f64; 4], [level, height]: [f64; 2]) -> String {
    let args = format!(r#"{{"corners":[[{a},{b}],[{c},{d}]],"level":{level},"height":{height},"name":"{name}"}}"#);
    call(pad, "box", &args);
    last(pad).0
}

#[test]
fn of_several_solids_those_beyond_the_middle_go_and_those_before_it_stay() {
    let mut p = pad(true);
    boxed(&mut p, "Post", [0.0, 0.0, 100.0, 100.0], [0.0, 2000.0]);
    boxed(&mut p, "End", [3900.0, 0.0, 4000.0, 100.0], [0.0, 2000.0]);
    boxed(&mut p, "Beam", [0.0, 0.0, 4000.0, 100.0], [2000.0, 200.0]);
    let was = stands(&p);
    let args = r#"{"parts":["Post","End","Beam"],"positions":[[4000,0,0],[5000,0,0]]}"#;
    call(&mut p, "stretch", args);
    let then = [
        ("Post".into(), 20.0, [0, 0, 0, 100, 100, 2000]),
        ("End".into(), 20.0, [4900, 0, 0, 5000, 100, 2000]),
        ("Beam".into(), 100.0, [0, 0, 2000, 5000, 100, 2200]),
    ];
    assert_eq!(stands(&p), then);
    act(&mut p, r#"{"do":"undo"}"#);
    assert_eq!(stands(&p), was);
    // Of the frame's height the middle is at 1100: the posts get taller, the beam goes up.
    call(&mut p, "stretch", r#"{"parts":["Post","End","Beam"],"positions":[[0,0,2200],[0,0,2700]]}"#);
    let then = [
        ("Post".into(), 25.0, [0, 0, 0, 100, 100, 2500]),
        ("End".into(), 25.0, [3900, 0, 0, 4000, 100, 2500]),
        ("Beam".into(), 80.0, [0, 0, 2500, 4000, 100, 2700]),
    ];
    assert_eq!(stands(&p), then);
}

/// A block of 100 by 200 by 300 at zero with a slot near its far end, and the same once more 1000 along x.
fn twice() -> Pad {
    let mut p = pad(true);
    let block = boxed(&mut p, "Block", [0.0, 0.0, 100.0, 200.0], [0.0, 300.0]);
    let slot = boxed(&mut p, "Slot", [-10.0, 140.0, 110.0, 160.0], [0.0, 100.0]);
    call(&mut p, "subtract", &format!(r#"{{"part":"{block}","with":["{slot}"]}}"#));
    call(&mut p, "array", &format!(r#"{{"part":"{block}","columns":2,"rows":1,"spacing":[1000,0]}}"#));
    assert_eq!(stands(&p), [("Block".into(), 5.8, [0, 0, 0, 1100, 200, 300])]);
    p
}

#[test]
fn all_places_of_a_solid_get_longer_or_one_becomes_a_solid_of_its_own() {
    let place = |p: &Pad| parts(p)[0].def.places.iter().last().unwrap().id.0;
    let mut p = twice();
    let two = place(&p);
    let ends = r#""positions":[[1000,200,0],[1000,400,0]]"#;
    call(&mut p, "stretch", &format!(r#"{{"parts":["Block"],"place":{two},{ends}}}"#));
    assert_eq!(stands(&p), [("Block".into(), 11.8, [0, 0, 0, 1100, 400, 300])]);
    // The slot went with the end that is by it.
    let slot = p.book().parts.iter().find(|q| q.def.name == "Slot").unwrap();
    let line = p.book().sheet(&slot.def.of).unwrap().item(&slot.def.outline).unwrap();
    let Body::Path(path) = &line.body else { panic!("a path") };
    let foot = path.path.spans().map(|s| line.place.apply(s.to()).y).fold(f64::INFINITY, f64::min);
    let at = slot.def.places.first().unwrap().pose.axes().unwrap().0;
    assert_eq!((foot + at.y).round(), 340.0);
    act(&mut p, r#"{"do":"undo"}"#);
    assert_eq!(stands(&p), stands(&twice()));
    call(&mut p, "stretch", &format!(r#"{{"parts":["Block"],"place":{two},{ends},"alone":true}}"#));
    let all = stands(&p);
    assert_eq!(all[0], ("Block".into(), 5.8, [0, 0, 0, 100, 200, 300]));
    assert_eq!((all[1].1, all[1].2), (11.8, [1000, 0, 0, 1100, 400, 300]));
    act(&mut p, r#"{"do":"undo"}"#);
    // The first is where its lines are drawn: the other one keeps these, wherever they go.
    let one = parts(&p)[0].def.places.first().unwrap().id.0;
    let up = r#""positions":[[0,0,300],[0,0,500]]"#;
    call(&mut p, "stretch", &format!(r#"{{"parts":["Block"],"place":{one},{up},"alone":true}}"#));
    let all = stands(&p);
    assert_eq!(all[0], ("Block".into(), 5.8, [1000, 0, 0, 1100, 200, 300]));
    assert_eq!((all[1].1, all[1].2), (9.8, [0, 0, 0, 100, 200, 500]));
    act(&mut p, r#"{"do":"undo"}"#);
    // Of both at once the one beyond the middle between them goes, whole.
    call(&mut p, "stretch", r#"{"parts":["Block"],"positions":[[1100,0,0],[1300,0,0]]}"#);
    assert_eq!(stands(&p), [("Block".into(), 5.8, [0, 0, 0, 1300, 200, 300])]);
    let block = parts(&p)[0].id().0;
    call(&mut p, "array", &format!(r#"{{"part":"{block}","columns":1,"rows":3,"spacing":[0,300]}}"#));
    let said = refused(&mut p, "stretch", r#"{"parts":["Block"],"positions":[[0,800,0],[0,1500,0]]}"#);
    assert!(said.contains("pick one of them"), "{said}");
}

#[test]
fn what_something_else_is_made_with_too_stays_for_that_one() {
    let mut p = pad(true);
    let outline = rect(&mut p, [0.0, 0.0, 100.0, 200.0]);
    for (depth, name) in [(300, "One"), (50, "Two")] {
        call(&mut p, "extrude", &format!(r#"{{"outline":"{outline}","depth":{depth},"name":"{name}"}}"#));
    }
    let ends = r#""positions":[[100,0,0],[300,0,0]]"#;
    call(&mut p, "stretch", &format!(r#"{{"parts":["One"],{ends}}}"#));
    let then = [("One".into(), 18.0, [0, 0, 0, 300, 200, 300]), ("Two".into(), 1.0, [0, 0, 0, 100, 200, 50])];
    assert_eq!(stands(&p), then);
    act(&mut p, r#"{"do":"undo"}"#);
    // One line still makes both, when both go.
    call(&mut p, "stretch", &format!(r#"{{"parts":["One","Two"],{ends}}}"#));
    assert_eq!(stands(&p)[1], ("Two".into(), 3.0, [0, 0, 0, 300, 200, 50]));
    assert_eq!(parts(&p)[0].def.outline, parts(&p)[1].def.outline);
    // A slot through two walls: it stays while the wall gets longer away from it, and can't go with one of them.
    let mut p = pad(true);
    let walls = [boxed(&mut p, "A", [0.0, 0.0, 1000.0, 100.0], [0.0, 300.0]), {
        boxed(&mut p, "B", [0.0, 500.0, 1000.0, 600.0], [0.0, 300.0])
    }];
    let slot = boxed(&mut p, "Slot", [700.0, -50.0, 800.0, 650.0], [0.0, 100.0]);
    for wall in &walls {
        call(&mut p, "subtract", &format!(r#"{{"part":"{wall}","with":["{slot}"]}}"#));
    }
    call(&mut p, "stretch", r#"{"parts":["A"],"positions":[[0,0,0],[-500,0,0]]}"#);
    let then = [("A".into(), 44.0, [-500, 0, 0, 1000, 100, 300]), ("B".into(), 29.0, [0, 500, 0, 1000, 600, 300])];
    assert_eq!(stands(&p), then);
    let said = refused(&mut p, "stretch", r#"{"parts":["A"],"positions":[[1000,0,0],[1500,0,0]]}"#);
    assert!(said.contains("Slot") && said.contains('B'), "{said}");
    call(&mut p, "stretch", r#"{"parts":["A","B"],"positions":[[1000,0,0],[1500,0,0]]}"#);
    assert_eq!(stands(&p)[1], ("B".into(), 44.0, [0, 500, 0, 1500, 600, 300]));
}

#[test]
fn a_pull_says_where_to_and_along_what() {
    let mut p = twice();
    let not = [
        (r#"{"parts":["Block"],"positions":[[0,0,0]]}"#, "two of them"),
        (r#"{"parts":["Block"],"positions":[[0,0,0],[0,0,0]]}"#, "changes nothing"),
        (r#"{"parts":["Block"],"positions":[[0,0,0],[100,0,100]]}"#, "square to it"),
        (r#"{"parts":["Block"],"positions":[[0,0,0],[100,0,0]],"alone":true}"#, "`place`"),
        (r#"{"parts":["Block"],"positions":[[0,0,0],[100,0,0]],"base":[0,0]}"#, "`corners`"),
        (r#"{"parts":["Block"],"positions":[[0,0,0],[100,0,0]],"copy":true}"#, "copy"),
        (r#"{"parts":["Nothing"],"positions":[[0,0,0],[100,0,0]]}"#, "Nothing"),
        (r#"{"parts":["Block"]}"#, "positions"),
    ];
    for (args, why) in not {
        let said = refused(&mut p, "stretch", args);
        assert!(said.contains(why), "{args}: {said}");
    }
}
