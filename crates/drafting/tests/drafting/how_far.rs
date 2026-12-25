//! How far a command goes, said the way that is at hand: a corner left sharp with Shift, an offset through a point, a line made
//! longer by a number, and a size by two clicks.

use crate::rig::line::{ludwig, talk, typed};
use crate::rig::{Rig, path};
use ludwig_book::json;
use ludwig_ops::modes::Mode;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::Request;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

/// These lines beside what is there, and the command in hand.
fn rig(command: &str, lines: &[[f64; 4]]) -> Rig {
    let mut r = ludwig(Mode::Design);
    for [a, b, c, d] in lines {
        r.cmd(r#"{"do":"run","id":"line"}"#);
        r.tap(p(*a, *b));
        r.tap(p(*c, *d));
        r.cmd(r#"{"do":"run","id":"select"}"#);
    }
    r.cmd(&format!(r#"{{"do":"run","id":"{command}"}}"#));
    r
}

/// The last `n` paths of the sheet from start to end, in whole millimetres.
fn last(r: &Rig, n: usize) -> Vec<[i64; 4]> {
    let whole = |p: Point2| [p.x.round() as i64, p.y.round() as i64];
    let live: Vec<_> = r.sheet().live().collect();
    let ends = live[live.len() - n..].iter().map(|i| (whole(path(i).start()), whole(path(i).end())));
    ends.map(|([a, b], [c, d])| [a, b, c, d]).collect()
}

/// Two lines that would meet at 5000, 5000.
const CORNER: [[f64; 4]; 2] = [[5300.0, 5000.0, 7000.0, 5000.0], [5000.0, 5300.0, 5000.0, 7000.0]];

#[test]
fn shift_leaves_a_corner_sharp_whatever_its_radius_and_only_that_one() {
    for command in ["fillet", "chamfer"] {
        let mut r = rig(command, &CORNER);
        let count = r.sheet().live().count();
        typed(&mut r, "400");
        r.tap(p(6500.0, 5000.0));
        r.mods.shift = true;
        r.tap(p(5000.0, 6500.0));
        r.mods.shift = false;
        assert_eq!(last(&r, 2), [[5000, 5000, 7000, 5000], [5000, 5000, 5000, 7000]], "{command}");
        r.cmd(r#"{"do":"undo"}"#);
        r.tap(p(6500.0, 5000.0));
        assert!(talk(&r).wants.contains("Shift leaves it sharp"));
        r.tap(p(5000.0, 6500.0));
        assert_eq!(r.sheet().live().count(), count + 1, "{command}: the length is kept for the next");
    }
}

#[test]
fn an_offset_comes_through_the_point_that_is_picked_and_a_number_ends_that() {
    let mut r = rig("offset", &[[5000.0, 5000.0, 7000.0, 5000.0]]);
    typed(&mut r, "through");
    assert_eq!(r.pad.chrome().tool, "offset");
    for y in [5700.0, 3900.0] {
        r.tap(p(6500.0, 5000.0));
        assert!(talk(&r).wants.starts_with("Pick a point it comes through"), "{}", talk(&r).wants);
        r.tap(p(6200.0, y));
        assert_eq!(last(&r, 1), [[5000, y as i64, 7000, y as i64]]);
    }
    typed(&mut r, "300");
    r.tap(p(6500.0, 5000.0));
    r.tap(p(6200.0, 5900.0));
    assert_eq!(last(&r, 1), [[5000, 5300, 7000, 5300]]);
}

#[test]
fn a_line_is_made_longer_by_a_number_whatever_is_there_and_zero_is_to_what_it_meets() {
    let all = [[5000.0, 5000.0, 6000.0, 5000.0], [6500.0, 4000.0, 6500.0, 6000.0]];
    let mut r = rig("extend", &all);
    typed(&mut r, "800");
    r.tap(p(5900.0, 5000.0));
    assert_eq!(last(&r, 2)[0], [5000, 5000, 6800, 5000]);
    r.tap(p(5100.0, 5000.0));
    assert_eq!(last(&r, 2)[0], [4200, 5000, 6800, 5000], "the end that is picked");
    let mut r = rig("extend", &all);
    typed(&mut r, "800");
    typed(&mut r, "0");
    r.tap(p(5900.0, 5000.0));
    assert_eq!(last(&r, 2)[0], [5000, 5000, 6500, 5000]);
}

#[test]
fn how_much_longer_is_for_this_time_alone() {
    let mut r = rig("extend", &[[5000.0, 5000.0, 6000.0, 5000.0], [6500.0, 4000.0, 6500.0, 6000.0]]);
    typed(&mut r, "800");
    r.cmd(r#"{"do":"run","id":"select"}"#);
    r.cmd(r#"{"do":"run","id":"extend"}"#);
    r.tap(p(5900.0, 5000.0));
    assert_eq!(last(&r, 2)[0], [5000, 5000, 6500, 5000]);
}

#[test]
fn two_clicks_say_the_size_as_a_reference_does() {
    for refer in [false, true] {
        let mut r = rig("select", &[[5000.0, 5000.0, 6000.0, 5000.0]]);
        r.tap(p(5700.0, 5000.0));
        r.cmd(r#"{"do":"run","id":"scale"}"#);
        r.tap(p(5000.0, 5000.0));
        if refer {
            r.cmd(r#"{"do":"run","id":"reference"}"#);
        }
        r.tap(p(6000.0, 5000.0));
        r.tap(p(8000.0, 5000.0));
        assert_eq!(last(&r, 1), [[5000, 5000, 8000, 5000]], "with R: {refer}");
    }
}

fn call(r: &mut Rig, row: &str, args: &str) -> Result<(), String> {
    let ask = Request { id: row.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    let id = r.pad.propose(ask).map_err(|e| e.to_string())?.id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    Ok(())
}

#[test]
fn a_call_says_through_and_longer_by_in_place_of_what_they_stand_for() {
    let mut r = rig("select", &[[5000.0, 5000.0, 7000.0, 5000.0]]);
    let line = r.sheet().live().last().unwrap().meta.id.clone();
    call(&mut r, "offset", &format!(r#"{{"item":"{line}","through_point":[8000,4400]}}"#)).unwrap();
    assert_eq!(last(&r, 1), [[5000, 4400, 7000, 4400]], "past its end, as far as its line");
    let both = format!(r#"{{"item":"{line}","through_point":[6000,4400],"distance":5}}"#);
    assert!(call(&mut r, "offset", &both).unwrap_err().contains("in place of side and distance"));

    call(&mut r, "rectangle", r#"{"corners":[[10000,10000],[12000,11000]]}"#).unwrap();
    call(&mut r, "offset", r#"{"at":[11000,10500],"through_point":[11000,10200]}"#).unwrap();
    let inner = r.sheet().live().last().map(|i| path(i).curves().iter().map(|c| c.length()).sum::<f64>()).unwrap();
    assert!((inner - 2.0 * (1600.0 + 600.0)).abs() < 1e-6, "{inner}");

    let pick = format!(r#""pick":{{"curve":{{"item":"{line}"}},"near":[6900,5000]}}"#);
    call(&mut r, "extend", &format!(r#"{{{pick},"longer_by":450}}"#)).unwrap();
    let longer = r.sheet().live().find(|i| i.meta.id == line).unwrap();
    assert_eq!(path(longer).end(), p(7450.0, 5000.0));
    for wrong in [r#""longer_by":-1"#, r#""longer_by":5,"drawn_on":true"#] {
        assert!(call(&mut r, "extend", &format!("{{{pick},{wrong}}}")).is_err());
    }
    assert!(call(&mut r, "trim", &format!(r#"{{{pick},"longer_by":450}}"#)).unwrap_err().contains("extend alone"));
}
