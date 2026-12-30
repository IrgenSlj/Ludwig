//! Solids scaled along the axes of a figure (1.3a, T11): however one is made, it holds so many times as much, and its room is the
//! one it had with every corner carried. What can't be made with such sizes is refused by name, and nothing changes.

use crate::bench::{act, call, pad};
use crate::lofted::{drawn, refused};
use crate::simple::{built, last, parts};
use ludwig_book::section::Bulk;
use ludwig_sketchbook::pad::Pad;

const BASE: [f64; 3] = [100.0, -50.0, 0.0];

fn rect(pad: &mut Pad, [a, b, c, d]: [f64; 4]) -> String {
    drawn(pad, "rectangle", &format!(r#"{{"corners":[[{a},{b}],[{c},{d}]]}}"#))
}

fn round(pad: &mut Pad, x: f64, y: f64, r: f64) -> String {
    drawn(pad, "circle", &format!(r#"{{"center":[{x},{y}],"radius":{r}}}"#))
}

fn on(pad: &mut Pad, row: &str, args: &str) {
    let args = args.replace("LAST", &last(pad).0);
    call(pad, row, &args);
}

/// A slab with a round hole, 900 thick.
fn slab(pad: &mut Pad) {
    let outline = rect(pad, [0.0, 0.0, 600.0, 400.0]);
    round(pad, 200.0, 150.0, 80.0);
    call(pad, "extrude", &format!(r#"{{"outline":"{outline}","depth":900,"name":"It"}}"#));
}

fn swept(pad: &mut Pad, way: &str, more: &str) {
    let bar = rect(pad, [0.0, -900.0, 100.0, -700.0]);
    let way = drawn(pad, "polyline", &format!(r#"{{"refs":{way}}}"#));
    call(pad, "sweep", &format!(r#"{{"outline":"{bar}","item":"{way}","name":"It"{more}}}"#));
}

fn lofted(pad: &mut Pad, more: &str) {
    let foot = rect(pad, [0.0, 0.0, 800.0, 400.0]);
    let more = if more.contains("TOP") {
        let top = rect(pad, [200.0, 100.0, 500.0, 300.0]);
        more.replace("TOP", &top)
    } else {
        more.to_owned()
    };
    call(pad, "loft", &format!(r#"{{"outline":"{foot}","holes":[],"height":300,"name":"It",{more}}}"#));
}

/// A block with a round post through it, which cuts it.
fn cut(pad: &mut Pad) {
    call(pad, "box", r#"{"corners":[[0,0],[600,400]],"height":900,"name":"It"}"#);
    let block = last(pad).0;
    call(pad, "cylinder", r#"{"center":[300,200],"radius":50,"height":500}"#);
    let post = last(pad).0;
    call(pad, "subtract", &format!(r#"{{"part":"{block}","with":["{post}"]}}"#));
}

type Case = (&'static str, fn(&mut Pad), &'static [&'static str], &'static [(&'static str, &'static str)]);

/// Each with the sizes that it takes, and those that it does not and why.
const CASES: &[Case] = &[
    ("a slab with a hole", slab, &["[2,0.5,3]", "[1,1,2]", "[3,1]", "2", "0.25"], &[]),
    ("a block that is cut", cut, &["[2,1,3]", "[1,1,0.5]", "2"], &[]),
    (
        "a slab that was turned",
        |p| {
            slab(p);
            on(p, "rotate", r#"{"parts":["LAST"],"base":[50,20],"degrees":30}"#);
        },
        &["[2,0.5,3]", "2"],
        &[],
    ),
    (
        "a slab on its side",
        |p| {
            slab(p);
            on(p, "rotate", r#"{"parts":["LAST"],"axis_points":[[0,0,0],[1,0,0]],"degrees":90}"#);
        },
        &["[2,0.5,3]", "[1,4,1]"],
        &[],
    ),
    (
        "a slab that leans",
        |p| {
            slab(p);
            on(p, "rotate", r#"{"parts":["LAST"],"axis_points":[[0,0,0],[1,0,0]],"degrees":30}"#);
        },
        &["2", "[3,1,1]"],
        &[("[1,2,1]", "it would lean over"), ("[1,1,2]", "it would lean over")],
    ),
    (
        "a slab in a mirror",
        |p| {
            slab(p);
            on(p, "mirror", r#"{"parts":["LAST"],"base":[700,0],"target":[900,100]}"#);
        },
        &["[2,0.5,3]"],
        &[],
    ),
    (
        "half of a slab",
        |p| {
            slab(p);
            let line = drawn(p, "line", r#"{"refs":[[300,-100],[420,500]]}"#);
            on(p, "split", &format!(r#"{{"part":"LAST","by_line":"{line}"}}"#));
        },
        &["[2,0.5,3]"],
        &[],
    ),
    (
        "a cone",
        |p| call(p, "cone", r#"{"center":[500,300],"radius":300,"height":900,"name":"It"}"#),
        &["[2,2,3]", "0.5"],
        &[("[2,1,1]", "it is turned about an axis")],
    ),
    (
        "a sphere",
        |p| call(p, "sphere", r#"{"center":[500,300],"radius":300,"name":"It"}"#),
        &["3", "[2,2,0.5]"],
        &[("[2,1,1]", "it is turned about an axis")],
    ),
    (
        "a ring",
        |p| call(p, "ring", r#"{"center":[500,300],"radius":300,"tube":40,"name":"It"}"#),
        &["2", "[2,2,0.5]"],
        &[],
    ),
    (
        "a helix",
        |p| {
            call(p, "helix", r#"{"center":[500,300],"radius":300,"height":900,"turns":2,"tube":30,"name":"It"}"#);
        },
        &["2"],
        &[("[2,2,1]", "it runs along a way in space")],
    ),
    (
        "a bent bar",
        |p| call(p, "bar", r#"{"radius":20,"bend":100,"lines":[[[0,0,0],[0,0,900],[800,300,1200]]],"name":"It"}"#),
        &["2", "0.5"],
        &[("[1,1,2]", "it runs along a way in space")],
    ),
    (
        "a bar round a corner",
        |p| swept(p, "[[0,0],[2000,0],[2500,1500]]", ""),
        &["[2,2,3]", "[1,1,2]", "2"],
        &[("[2,1,1]", "it runs along a path")],
    ),
    ("a straight bar", |p| swept(p, "[[0,0],[2000,0]]", r#","rise":300"#), &["[3,2,5]", "2"], &[]),
    ("a ramp", |p| swept(p, "[[0,0],[2000,0]]", r#","climb":700"#), &["2"], &[("[1,1,2]", "it climbs along its path")]),
    ("a pyramid", |p| lofted(p, r#""at":[300,250]"#), &["[2,3,4]", "2"], &[]),
    ("a frustum", |p| lofted(p, r#""item":"TOP""#), &["[2,3,4]", "2"], &[]),
    ("a roof", |p| lofted(p, r#""lean":20"#), &["[2,2,3]", "2"], &[("[2,1,1]", "all its sides lean alike")]),
    ("a roof turned over", |p| lofted(p, r#""lean":-20"#), &["[2,2,3]", "[2,2,1]", "2"], &[]),
    (
        "a shelled box with a rim",
        |p| {
            call(p, "box", r#"{"corners":[[0,0],[600,400]],"height":900,"name":"It"}"#);
            on(p, "shell", r#"{"part":"LAST","thick":40,"open":["front"]}"#);
            on(p, "rim", r#"{"part":"LAST","face":"back","cut":10}"#);
        },
        &["2"],
        &[],
    ),
];

fn factors(factor: &str) -> [f64; 3] {
    let all: Vec<f64> = factor.trim_matches(['[', ']']).split(',').map(|n| n.parse().unwrap()).collect();
    match all[..] {
        [k] => [k; 3],
        [x, y] => [x, y, 1.0],
        _ => [all[0], all[1], all[2]],
    }
}

/// Whether the one is the other with every size that many times as large, from the base.
fn grown(was: &Bulk, now: &Bulk, by: [f64; 3], base: [f64; 3], what: &str) {
    let volume = was.volume * by.iter().product::<f64>();
    // What a circle becomes is no circle: it is built of arcs that lie as near to it as this.
    let off = if by[0] == by[1] && by[1] == by[2] { 0.0 } else { 0.002 * now.surface.unwrap_or(0.0) };
    assert!((now.volume - volume).abs() <= 1e-8 * volume + off, "{what}: {} is not {volume}", now.volume);
    let (Some(was), Some(now)) = (was.room, now.room) else { return };
    for (i, (was, now)) in was.into_iter().zip(now).enumerate() {
        let to = base[i % 3] + (was - base[i % 3]) * by[i % 3];
        assert!((now - to).abs() < 1e-5, "{what}: side {i} of its room is at {now}, not {to}");
    }
}

#[test]
fn a_solid_of_each_kind_is_scaled_along_each_axis_or_refused_by_name() {
    for (name, make, takes, not) in CASES {
        let mut p = pad(true);
        make(&mut p);
        let was = built(p.book());
        let before = format!("{:?}", parts(&p));
        for (factor, why) in *not {
            let args = format!(r#"{{"parts":["It"],"base":[100,-50],"factor":{factor}}}"#);
            let said = refused(&mut p, "scale", &args);
            assert!(said.contains("It: ") && said.contains(why), "{name} {factor}: {said}");
        }
        assert_eq!(format!("{:?}", parts(&p)), before);
        for factor in *takes {
            let mut p = pad(true);
            make(&mut p);
            call(&mut p, "scale", &format!(r#"{{"parts":["It"],"base":[100,-50],"factor":{factor}}}"#));
            let now = built(p.book());
            assert_eq!(was.len(), now.len());
            for (was, now) in was.iter().zip(&now) {
                // The other half of one that was split is a solid of its own.
                if p.book().part(&was.part).unwrap().def.name == "It" {
                    grown(was, now, factors(factor), BASE, &format!("{name} {factor}"));
                } else {
                    assert_eq!(was, now, "{name} {factor}");
                }
            }
            act(&mut p, r#"{"do":"undo"}"#);
            assert_eq!(built(p.book()), was, "{name} {factor}");
        }
    }
}

/// The names of the solids, each with its volume in litres and where its room begins.
fn stands(pad: &Pad) -> Vec<(String, i64, [i64; 3])> {
    let of = |s: &Bulk| {
        let room = s.room.unwrap().map(|n| n.round() as i64);
        (
            pad.book().part(&s.part).unwrap().def.name.clone(),
            (s.volume * 1e-3).round() as i64,
            [room[0], room[1], room[2]],
        )
    };
    built(pad.book()).iter().map(of).collect()
}

/// A block of 100 by 200 by 300 at zero with a post through it that cuts it, and the same once more 1000 along x.
fn twice() -> Pad {
    let mut p = pad(true);
    call(&mut p, "box", r#"{"corners":[[0,0],[100,200]],"height":300,"name":"Block"}"#);
    let block = last(&p).0;
    call(&mut p, "box", r#"{"corners":[[40,-10],[60,210]],"height":100,"name":"Slot"}"#);
    let slot = last(&p).0;
    call(&mut p, "subtract", &format!(r#"{{"part":"{block}","with":["{slot}"]}}"#));
    call(&mut p, "array", &format!(r#"{{"part":"{block}","columns":2,"rows":1,"spacing":[1000,0]}}"#));
    assert_eq!(stands(&p), [("Block".into(), 5600, [0, 0, 0])]);
    p
}

#[test]
fn all_places_of_a_solid_change_or_one_becomes_a_solid_of_its_own() {
    let place = |p: &Pad| parts(p)[0].def.places.iter().last().unwrap().id.0;
    let mut p = twice();
    let two = place(&p);
    // Said of the second place, from its corner: each stays where that corner is.
    call(&mut p, "scale", &format!(r#"{{"parts":["Block"],"place":{two},"base":[1000,0],"factor":[2,1,1]}}"#));
    assert_eq!(stands(&p), [("Block".into(), 11200, [0, 0, 0])]);
    assert_eq!(built(p.book())[0].room.unwrap().map(f64::round), [0.0, 0.0, 0.0, 1200.0, 200.0, 300.0]);
    let mut p = twice();
    let args = format!(r#"{{"parts":["Block"],"place":{two},"base":[1000,0],"factor":[2,1,1],"alone":true}}"#);
    call(&mut p, "scale", &args);
    let all = stands(&p);
    assert_eq!(all[0], ("Block".into(), 5600, [0, 0, 0]));
    assert_eq!((all[1].1, all[1].2), (11200, [1000, 0, 0]));
    act(&mut p, r#"{"do":"undo"}"#);
    assert_eq!(stands(&p), stands(&twice()));
    // The first is where its lines are drawn: the other one keeps these, wherever they go.
    let one = parts(&p)[0].def.places.first().unwrap().id.0;
    let args = format!(r#"{{"parts":["Block"],"place":{one},"base":[0,0],"factor":[1,1,2],"alone":true}}"#);
    call(&mut p, "scale", &args);
    let all = stands(&p);
    assert_eq!(all[0], ("Block".into(), 5600, [1000, 0, 0]));
    assert_eq!((all[1].1, all[1].2), (11200, [0, 0, 0]));
    act(&mut p, r#"{"do":"undo"}"#);
    // A copy is one more, and what was there stays.
    call(&mut p, "scale", r#"{"parts":["Block"],"base":[0,0],"factor":[1,1,2],"copy":true}"#);
    assert_eq!(stands(&p).len(), 2);
    assert_eq!(stands(&p)[0], ("Block".into(), 5600, [0, 0, 0]));
    assert_eq!(stands(&p)[1].1, 11200);
}

#[test]
fn without_a_base_a_solid_grows_from_the_middle_of_its_foot() {
    let mut p = pad(true);
    call(&mut p, "box", r#"{"corners":[[0,0],[100,200]],"height":300,"level":500,"name":"Block"}"#);
    call(&mut p, "scale", r#"{"parts":["Block"],"factor":2}"#);
    assert_eq!(built(p.book())[0].room.unwrap().map(f64::round), [-50.0, -100.0, 500.0, 150.0, 300.0, 1100.0]);
    // What climbs round an axis has a middle and a foot too.
    let mut h = pad(true);
    call(&mut h, "helix", r#"{"center":[500,300],"radius":300,"height":900,"turns":2,"tube":30,"name":"It"}"#);
    let was = built(h.book())[0].volume;
    call(&mut h, "scale", r#"{"parts":["It"],"factor":2}"#);
    let coil = &built(h.book())[0];
    assert!((coil.volume / was - 8.0).abs() < 1e-3);
    assert_eq!(
        coil.room.map(|r| [r[0] + r[3], r[1] + r[4]].map(f64::round)),
        Some([1000.0, 600.0]),
        "round its own axis"
    );
    call(&mut h, "rotate", r#"{"parts":["It"],"degrees":90}"#);
    let not = [
        (r#"{"parts":["Block"],"factor":1}"#, "different from one"),
        (r#"{"parts":["Block"],"factor":[1,2,0]}"#, "different from one"),
        (r#"{"parts":["Block"],"factor":[1,2,3,4]}"#, "[x, y, z]"),
        (r#"{"parts":["Block"],"factor":2,"alone":true}"#, "`place`"),
        (r#"{"parts":["Block"],"factor":2,"factor_y":3}"#, "uniform scale"),
        (r#"{"parts":["Block"],"items":["a"],"factor":2}"#, "not both"),
    ];
    for (args, why) in not {
        let said = refused(&mut p, "scale", args);
        assert!(said.contains(why), "{args}: {said}");
    }
}

#[test]
fn lines_that_another_solid_is_made_from_stay_for_that_one() {
    let mut p = pad(true);
    let outline = rect(&mut p, [0.0, 0.0, 100.0, 200.0]);
    for (depth, name) in [(300, "One"), (50, "Two")] {
        call(&mut p, "extrude", &format!(r#"{{"outline":"{outline}","depth":{depth},"name":"{name}"}}"#));
    }
    call(&mut p, "scale", r#"{"parts":["One"],"base":[0,0],"factor":[3,1,1]}"#);
    assert_eq!(stands(&p), [("One".into(), 18000, [0, 0, 0]), ("Two".into(), 1000, [0, 0, 0])]);
    assert_ne!(parts(&p)[0].def.outline, parts(&p)[1].def.outline);
    // Both at once are made from one line still.
    act(&mut p, r#"{"do":"undo"}"#);
    call(&mut p, "scale", r#"{"parts":["One","Two"],"base":[0,0],"factor":[3,1,1]}"#);
    assert_eq!(stands(&p), [("One".into(), 18000, [0, 0, 0]), ("Two".into(), 3000, [0, 0, 0])]);
    assert_eq!(parts(&p)[0].def.outline, parts(&p)[1].def.outline);
}
