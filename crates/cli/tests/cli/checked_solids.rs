//! A call can say what its solids should come to: this point is filled, that one is empty, this volume, this box (LC4). One check
//! that fails, and nothing is drawn.

use super::no_solid::Shop;
use serde_json::{Value, json};

/// A wall 4000 long, 200 thick and 2600 high, with a door leaf's opening to cut from it, and the call that cuts it at `x`.
fn wall(name: &str) -> (Shop, String) {
    let shop = Shop::new(name);
    let outline = shop.drawn("rectangle", json!({"corners": [[0, 0], [4000, 200]]}));
    let wall = shop.solid("extrude", json!({"outline": outline, "holes": [], "depth": 2600, "name": "Wall"}));
    (shop, wall)
}

/// The volume and the box of the wall with its door, and points in the door and in the wall on both sides of it.
fn as_meant(wall: &str) -> Value {
    json!([
        {"part": wall, "volume": 4000_u64 * 200 * 2600 - 900 * 200 * 2100},
        {"part": wall, "box": [0, 0, 0, 4000, 200, 2600]},
        {"empty": [1450, 100, 1000]},
        {"filled": [500, 100, 1000]},
        {"filled": [2500, 100, 1000]},
    ])
}

#[test]
fn a_door_that_stands_a_metre_aside_is_refused() {
    let cut = |name: &str, x: i32| {
        let (shop, wall) = wall(name);
        let outline = shop.drawn("rectangle", json!({"corners": [[x, 0], [x + 900, 200]]}));
        let door = shop.solid("extrude", json!({"outline": outline, "holes": [], "depth": 2100, "name": "Door"}));
        let args = json!({"part": wall, "with": [door]});
        (shop, args, as_meant(&wall))
    };
    let (shop, args, checks) = cut("aside", 2000);
    shop.fails("subtract", args.clone(), checks.clone(), "[1450, 100, 1000] is inside");
    // Its volume and its box are right all the same.
    let (_, said) = shop.checked("subtract", args, json!([checks[0], checks[1]])).unwrap();
    assert!(said.contains("2 checks passed"), "{said}");
    let (shop, args, checks) = cut("in-place", 1000);
    shop.checked("subtract", args, checks).unwrap();
}

#[test]
fn a_roof_the_wrong_way_round_is_refused() {
    let shop = Shop::new("round");
    let slope = |top: i32| shop.drawn("polyline", json!({"refs": [[0, 0], [5000, 0], [top, 2000]], "closed": true}));
    let roof = |top| json!({"outline": slope(top), "holes": [], "depth": 3000, "name": "Roof"});
    let checks = json!([
        {"part": "step:0", "volume": 15_000_000_000_u64},
        {"part": "step:0", "box": [0, 0, 0, 5000, 2000, 3000]},
        {"filled": [200, 1800, 1500]},
        {"empty": [4800, 1800, 1500]},
    ]);
    shop.fails("extrude", roof(5000), checks.clone(), "nothing is at [200, 1800, 1500]");
    shop.checked("extrude", roof(0), checks).unwrap();
}

#[test]
fn a_check_that_cannot_be_met_says_what_is_there() {
    let (shop, wall) = wall("told-why");
    let line = || json!({"refs": [[0, 900], [50, 900]]});
    for (check, why) in [
        (json!({"part": wall, "volume": 2_000_000_000_u64}), "holds 2080000000 mm³, not 2000000000"),
        (
            json!({"part": wall, "box": [0, 0, 0, 4000, 200, 2500]}),
            "stands in [0, 0, 0, 4000, 200, 2600], not [0, 0, 0, 4000, 200, 2500]",
        ),
        (json!({"part": "gone", "volume": 1}), "`gone` is no part with a solid"),
        (json!({"filled": [500, 0, 1000]}), "is on a face of"),
        (json!({"empty": [500, 0, 1000]}), "is on a face of"),
        (json!({"part": "step:3", "volume": 1}), "no earlier step has this number"),
    ] {
        shop.fails("line", line(), json!([check]), why);
    }
    // A step that touches no solid may still ask what stands.
    shop.checked("line", line(), json!([{"filled": [500, 100, 1000]}, {"empty": [500, 100, 3000]}])).unwrap();
}

#[test]
fn a_solid_in_several_places_is_asked_where_each_stands() {
    let (shop, wall) = wall("each");
    let row = json!({"part": wall, "columns": 1, "rows": 3, "spacing": [0, 1000]});
    let points = json!([{"filled": [500, 2100, 1000]}, {"empty": [500, 1500, 1000]}]);
    shop.checked("array", row, points).unwrap();
}
