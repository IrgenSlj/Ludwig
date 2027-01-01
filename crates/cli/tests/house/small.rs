//! A small house on a grid (`fixtures/agent/small-house.json`), written by calls: what hangs on the width of its columns is changed
//! in place, with no part made anew (3.15, V463). The answer is what stands, calculated from the width.

use crate::build::House;
use crate::tasks::{Stands, standing};

use ludwig_book::json;
use ludwig_sketchbook::pad::{Play, Request};
use serde_json::{Value, json};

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

/// What stands where the columns are `wide`.
fn wanted(wide: f64) -> Vec<Stands> {
    let (half, all, patio) = (wide / 2.0, 2.0 * BAY + wide, [BAY - wide; 2]);
    let (low, high) = (-half, 2.0 * BAY + half);
    let mut out = vec![
        block([low, low, -200.0], [high, high, 0.0], patio),
        block([low, low, 3000.0], [high, high, 3150.0], patio),
        block([low - 200.0, low - 200.0, 2700.0], [high + 200.0, high + 200.0, 3150.0], [all; 2]),
    ];
    for [x, y] in [[0.0, 0.0], [BAY, 0.0], [0.0, BAY]] {
        out.push(block([x + half, y + half, 0.0], [x + BAY - half, y + BAY - half, 20.0], [0.0; 2]));
    }
    for i in 0..3 {
        let x = BAY * f64::from(i);
        out.push(block([low, x - half, 2700.0], [high, x + half, 3000.0], [0.0; 2]));
        for j in 0..3 {
            let y = BAY * f64::from(j);
            out.push(block([x - half, y - half, 0.0], [x + half, y + half, 2700.0], [0.0; 2]));
            if j < 2 {
                out.push(block([x - half, y + half, 2700.0], [x + half, y + BAY - half, 3000.0], [0.0; 2]));
            }
        }
    }
    out
}

/// Whether these solids stand and no others; says the first that does not.
fn stands(h: &House, wide: f64) {
    let (mut made, wanted) = (standing(h.book()), wanted(wide));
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
        let args = json::parse(&args.to_string()).expect("JSON");
        let ask = Request { id: (*row).into(), args, checks: vec![], layer: None };
        let made = h.pad.propose(ask).unwrap_or_else(|e| panic!("{row}: {e}"));
        let (base, id) = (made.base, made.id.clone());
        assert!(!h.pad.proposal().expect("it waits").deletes(), "{row}: nothing is taken away");
        h.pad.commit_proposal(base, &id).expect("it commits");
    }
    stands(&h, 400.0);
    assert_eq!(known(&h), was, "the same solids in the same places");
    assert_eq!(h.pad.revision(), revision + calls.len() as u64, "a step each");
}
