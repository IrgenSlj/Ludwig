//! A small house on a grid (`fixtures/agent/small-house.json`), written by calls: what hangs on the width of its columns is changed
//! in place, with no part made anew (3.15, V463). The answer is what stands, calculated from the width and the lines of the grid.

use crate::build::House;
use crate::tasks::{Stands, standing};

use ludwig_book::json;
use ludwig_sketchbook::pad::{Command, Play, Request};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const SCRIPT: &str = include_str!("../../../../fixtures/agent/small-house.json");
/// Between two lines of the grid.
const BAY: f64 = 4000.0;

/// The house as the script makes it.
fn small() -> House {
    let mut h = House::of("Small house");
    let mut play = Play::read(SCRIPT).expect("it reads");
    h.pad.stage(&play).expect("an empty drawing");
    while h.pad.play(&mut play).unwrap_or_else(|e| panic!("{e}")).is_some() {}
    h
}

/// A block between two corners, but for what a hole of `less` takes away.
fn block(min: [f64; 3], max: [f64; 3], less: [f64; 2]) -> Stands {
    let [x, y, z] = [0, 1, 2].map(|i| max[i] - min[i]);
    Stands { volume: (x * y - less[0] * less[1]) * z, min, max }
}

/// The lines of the grid as the script lays them, across and up.
const LINES: [[f64; 3]; 2] = [[0.0, BAY, 2.0 * BAY]; 2];

/// What stands where the columns are `wide` and the lines of the grid lie at `xs` and `ys`.
fn wanted(wide: f64, [xs, ys]: [[f64; 3]; 2]) -> Vec<Stands> {
    let half = wide / 2.0;
    let (low, high) = (-half, [xs[2] + half, ys[2] + half]);
    let patio = [xs, ys].map(|at| at[2] - at[1] - wide);
    let mut out = vec![
        block([low, low, -200.0], [high[0], high[1], 0.0], patio),
        block([low, low, 3000.0], [high[0], high[1], 3150.0], patio),
        block([low - 200.0, low - 200.0, 2700.0], [high[0] + 200.0, high[1] + 200.0, 3150.0], high.map(|h| h - low)),
    ];
    for [i, j] in [[0, 0], [1, 0], [0, 1]] {
        out.push(block([xs[i] + half, ys[j] + half, 0.0], [xs[i + 1] - half, ys[j + 1] - half, 20.0], [0.0; 2]));
    }
    for y in ys {
        out.push(block([low, y - half, 2700.0], [high[0], y + half, 3000.0], [0.0; 2]));
    }
    for x in xs {
        for y in ys {
            out.push(block([x - half, y - half, 0.0], [x + half, y + half, 2700.0], [0.0; 2]));
        }
        for bay in ys.windows(2) {
            out.push(block([x - half, bay[0] + half, 2700.0], [x + half, bay[1] - half, 3000.0], [0.0; 2]));
        }
    }
    out
}

/// Whether these solids stand and no others; says the first that does not.
fn stands(h: &House, wide: f64) {
    let (mut made, wanted) = (standing(h.book()), wanted(wide, LINES));
    for want in &wanted {
        let at = made.iter().position(|m| m.is(want)).unwrap_or_else(|| panic!("{want:?} stands not among {made:?}"));
        made.swap_remove(at);
    }
    assert!(made.is_empty(), "too many: {made:?}");
}

/// Each solid's name with its id and the numbers of its places.
fn known(h: &House) -> Vec<(String, String, Vec<u32>)> {
    let live = h.book().parts.iter().filter(|p| !p.meta.deleted);
    live.map(|p| (p.def.name.clone(), p.id().0, p.def.places.iter().map(|at| at.id.0).collect())).collect()
}

/// Runs one row, which takes nothing away, and gives its notes.
fn call(h: &mut House, row: &str, args: &Value) -> Vec<String> {
    let args = json::parse(&args.to_string()).expect("JSON");
    let ask = Request { id: row.into(), args, checks: vec![], layer: None };
    let made = h.pad.propose(ask).unwrap_or_else(|e| panic!("{row}: {e}"));
    let (base, id, notes) = (made.base, made.id.clone(), made.notes.clone());
    assert!(!h.pad.proposal().expect("it waits").deletes(), "{row}: nothing is taken away");
    h.pad.commit_proposal(base, &id).expect("it commits");
    notes
}

/// How many places of each solid are not where, or not as large as, the lines of the grid would have them.
fn left(h: &House, lines: [[f64; 3]; 2]) -> BTreeMap<String, usize> {
    let live = h.book().parts.iter().filter(|p| !p.meta.deleted);
    let names: Vec<&str> = live.flat_map(|p| p.def.places.iter().map(|_| p.def.name.as_str())).collect();
    let (made, mut wanted) = (standing(h.book()), wanted(200.0, lines));
    assert_eq!((made.len(), wanted.len()), (names.len(), names.len()), "each place is made");
    let mut left = BTreeMap::new();
    for (name, made) in names.into_iter().zip(&made) {
        match wanted.iter().position(|w| made.is(w)) {
            Some(at) => drop(wanted.swap_remove(at)),
            None => *left.entry(name.to_owned()).or_default() += 1,
        }
    }
    left
}

#[test]
fn the_calls_make_the_house() {
    stands(&small(), 200.0);
}

#[test]
fn its_columns_get_twice_as_wide_and_nothing_is_made_anew() {
    let mut h = small();
    let (was, revision) = (known(&h), h.pad.revision());
    let part = |name: &str| h.book().parts.iter().find(|p| p.def.name == name).expect(name).clone();
    let (floor, tiles, column, band) = (part("Floor"), part("Tiles"), part("Column"), part("Band"));
    let (across, up) = (part("Beam across"), part("Beam up"));
    let sized = |id: &str, wide: f64, long: f64| ("rectangle", json!({"item": id, "wide": wide, "long": long}));
    let ring = [&band.def.outline.0, &band.def.holes[0].0];
    let edges: Vec<Value> = ring.iter().flat_map(|id| (0..4).map(move |n| json!({"item": id, "span": n}))).collect();
    let calls = [
        ("box", json!({"part": column.id().0, "wide": 400, "long": 400})),
        sized(&floor.def.outline.0, 8400.0, 8400.0),
        sized(&floor.def.holes[0].0, 3600.0, 3600.0),
        sized(&tiles.def.outline.0, 3600.0, 3600.0),
        sized(&across.def.outline.0, 8400.0, 400.0),
        sized(&up.def.outline.0, 400.0, 3600.0),
        ("move_edge", json!({"edges": edges, "by": 100})),
    ];
    assert!(calls.len() < 10);
    for (row, args) in &calls {
        call(&mut h, row, args);
    }
    stands(&h, 400.0);
    assert_eq!(known(&h), was, "the same solids in the same places");
    assert_eq!(h.pad.revision(), revision + calls.len() as u64, "a step each");
}

/// What follows a line of the grid by itself, and what does not (3.20): a change of value (3.16) has the rest to do.
#[test]
fn a_line_of_the_grid_takes_along_what_is_centred_on_it_and_the_rest_is_known() {
    // Inner lines leave what lies between them, outer ones what reaches to the edge; along the row up the beams between two
    // lines keep their length as well.
    type Case = (&'static str, [usize; 2], &'static str, &'static [(&'static str, usize)]);
    let cases: [Case; 4] = [
        ("2", [0, 1], "takes along Column, Beam up", &[("Floor", 1), ("Roof", 1), ("Tiles", 3)]),
        (
            "3",
            [0, 2],
            "takes along Column, Beam up",
            &[("Band", 1), ("Beam across", 3), ("Floor", 1), ("Roof", 1), ("Tiles", 1)],
        ),
        ("B", [1, 1], "takes along Column, Beam across", &[("Beam up", 6), ("Floor", 1), ("Roof", 1), ("Tiles", 3)]),
        (
            "C",
            [1, 2],
            "takes along Column, Beam across",
            &[("Band", 1), ("Beam up", 3), ("Floor", 1), ("Roof", 1), ("Tiles", 1)],
        ),
    ];
    for (line, [row, nth], goes, rest) in cases {
        let mut h = small();
        let was = known(&h);
        call(&mut h, "grid", &json!({"binds": "all"}));
        let mut lines = LINES;
        lines[row][nth] += 600.0;
        let notes = call(&mut h, "grid", &json!({"grid_line": line, "stands": lines[row][nth]}));
        assert_eq!(notes, [goes], "{line}");
        let rest = rest.iter().map(|&(name, n)| (name.to_owned(), n)).collect();
        assert_eq!(left(&h, lines), rest, "{line}");
        assert_eq!(known(&h), was, "{line}: the same solids in the same places");
    }
}

#[test]
fn with_no_role_nothing_follows_a_line_of_the_grid_and_the_answer_says_so() {
    let mut h = small();
    let notes = call(&mut h, "grid", &json!({"grid_line": "2", "stands": 4600}));
    assert_eq!(notes, ["stays, for nothing binds it (a role does, or `binds`: all): Column, Beam up"]);
    stands(&h, 200.0);
}

/// What stands on the grid, as the steps of a recipe: those of the script after its plan and grid, counted from 0. The width of the
/// columns is a value of it: each corner lies half of one away from a line of the grid, and so goes by half of a change.
fn recipe() -> Value {
    let script: Value = serde_json::from_str(SCRIPT).expect("JSON");
    let chapters = script["chapters"].as_array().expect("chapters").iter();
    let rows = chapters.flat_map(|c| c["steps"].as_array().expect("steps")).skip(LAID);
    let (mut steps, mut goes) = (Vec::new(), Vec::new());
    for (n, row) in rows.enumerate() {
        for (c, corner) in row["args"]["corners"].as_array().into_iter().flatten().enumerate() {
            for (i, v) in corner.as_array().expect("a point").iter().enumerate() {
                let v = v.as_f64().expect("a number");
                let by = (v - (v / BAY).round() * BAY).signum() / 2.0;
                goes.push(json!({"step": n, "at": format!("corners.{c}.{i}"), "by": by}));
            }
        }
        steps.push(json!({"row": row["id"], "args": counted_on(&row["args"])}));
    }
    json!({"name": "House", "text": "A small house on a grid.", "steps": steps,
        "varies": [{"name": "columns", "drawn": 200, "least": 100, "most": 600, "goes": goes}]})
}

/// The steps of the script that lay its plan and its grid.
const LAID: usize = 2;

/// The names of earlier steps, as they are without the first ones.
fn counted_on(args: &Value) -> Value {
    match args {
        Value::String(s) => match s.strip_prefix("step:") {
            Some(at) => {
                let (n, nth) = at.split_once('.').map_or((at, String::new()), |(n, nth)| (n, format!(".{nth}")));
                json!(format!("step:{}{nth}", n.parse::<usize>().expect("a step") - LAID))
            }
            None => args.clone(),
        },
        Value::Array(all) => all.iter().map(counted_on).collect(),
        Value::Object(all) => Value::Object(all.iter().map(|(k, v)| (k.clone(), counted_on(v))).collect()),
        _ => args.clone(),
    }
}

/// The plan and its grid, with the house on it as one run of the recipe.
fn run_of(wide: f64) -> House {
    let mut h = House::of("Small house");
    call(&mut h, "new_figure", &json!({"name": "Plan"}));
    h.open("Plan");
    call(&mut h, "grid", &json!({"steps_across": "2x4000", "steps_up": "2x4000"}));
    call(&mut h, "keep_recipe", &recipe());
    call(&mut h, "recipe", &json!({"name": "House", "values": [{"name": "columns", "to": wide}]}));
    h
}

#[test]
fn as_a_recipe_it_stands_at_any_width_of_its_columns() {
    for wide in [200.0, 400.0] {
        stands(&run_of(wide), wide);
    }
}

/// Gives the columns of the one house another width, and the notes it is done with.
fn widen(h: &mut House, wide: f64) -> Vec<String> {
    let id = h.book().live_uses().next().expect("a run").0.def.made[0].clone();
    call(h, "recipe", &json!({"use": id, "values": [{"name": "columns", "to": wide}]}))
}

/// The columns as a value: all that hangs on them follows, and every solid and place keeps its id.
#[test]
fn another_width_of_its_columns_takes_all_that_hangs_on_them_along() {
    let mut h = run_of(200.0);
    let (was, revision) = (known(&h), h.pad.revision());
    for wide in [400.0, 300.0] {
        assert_eq!(widen(&mut h, wide), [""; 0]);
        stands(&h, wide);
        assert_eq!(known(&h), was, "the same solids in the same places");
    }
    assert_eq!(h.pad.revision(), revision + 2, "a step each");
    h.pad.command(Command::Undo).expect("a step back");
    stands(&h, 400.0);
}

/// Two parts are changed by hand: one where the width reaches it, which is told, and one where it does not.
#[test]
fn what_was_changed_by_hand_stays_when_the_columns_get_wider() {
    let mut h = run_of(200.0);
    let part = |h: &House, name: &str| h.book().parts.iter().find(|p| p.def.name == name).expect(name).clone();
    let (roof, tiles) = (part(&h, "Roof"), part(&h, "Tiles"));
    call(&mut h, "extrude", &json!({"part": roof.id().0, "depth": 250}));
    call(&mut h, "rectangle", &json!({"item": tiles.def.outline.0, "wide": 3000, "long": 3000}));
    let notes = widen(&mut h, 400.0);
    let id = tiles.id().0;
    let why = format!("Tiles {id}: you changed its `outline`, so that stays; `take` it to have it as the recipe does");
    assert_eq!(notes, [why]);
    let high = |h: &House| standing(h.book()).iter().map(|s| s.max[2]).fold(0.0, f64::max);
    assert_eq!(high(&h), 3250.0, "the roof is as thick as it was made by hand");
    call(&mut h, "recipe", &json!({"use": id, "take": [id, roof.id().0]}));
    stands(&h, 400.0);
}
