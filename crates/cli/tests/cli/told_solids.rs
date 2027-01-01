//! An answer tells each solid that a change makes or changes by its volume, its box and its pieces (LC2), so that a wrong depth or a
//! part in two is seen without a second call.

use super::no_solid::{Shop, id};
use serde_json::{Value, json};

/// What the answer tells of one solid.
fn told(answer: &Value, part: &str) -> Value {
    let all = answer["solids"].as_array().unwrap_or_else(|| panic!("no solids: {answer}"));
    let mut own = all.iter().find(|s| s["id"] == part).unwrap_or_else(|| panic!("not told: {answer}")).clone();
    // It is called as in the list of parts: by its id and its name.
    let own_fields = own.as_object_mut().unwrap();
    assert!(own_fields.remove("name").is_some_and(|name| name.as_str().is_some_and(|n| !n.is_empty())), "{answer}");
    own_fields.remove("id");
    own
}

/// A box of 100 by 80 by 60, and what the answer that made it tells.
fn block(shop: &Shop) -> (String, String, Value) {
    let outline = shop.drawn("rectangle", json!({"corners": [[0, 0], [100, 80]]}));
    let made = shop.draw("extrude", json!({"outline": outline, "depth": 60, "name": "Box"}));
    (id(&made["parts"][0]), outline, made)
}

#[test]
fn a_solid_made_and_changed_is_told_by_volume_and_box() {
    let shop = Shop::new("told");
    let (part, outline, made) = block(&shop);
    assert_eq!(told(&made, &part), json!({"volume": 480_000, "box": [0, 0, 0, 100, 80, 60]}));
    let deeper = shop.draw("extrude", json!({"part": part, "depth": 100}));
    assert_eq!(told(&deeper, &part), json!({"volume": 800_000, "box": [0, 0, 0, 100, 80, 100]}));
    // Its outline goes, and it goes along.
    let moved = shop.draw("move", json!({"items": [outline], "base": [0, 0], "target": [10, 0]}));
    assert_eq!(told(&moved, &part)["box"], json!([10, 0, 0, 110, 80, 100]));
    // A line beside it changes no solid.
    let line = shop.draw("line", json!({"refs": [[0, 300], [50, 300]]}));
    assert!(line.get("solids").is_none(), "{line}");
}

#[test]
fn a_solid_cut_in_two_says_so_and_what_cut_it_is_not_told() {
    let shop = Shop::new("pieces");
    let (part, _, _) = block(&shop);
    let outline = shop.drawn("rectangle", json!({"corners": [[40, -10], [60, 90]]}));
    let slab = shop.solid("extrude", json!({"outline": outline, "depth": 70, "name": "Slab"}));
    let cut = shop.draw("subtract", json!({"part": part, "with": [slab]}));
    assert_eq!(told(&cut, &part), json!({"volume": 384_000, "box": [0, 0, 0, 100, 80, 60], "pieces": 2}));
    assert_eq!(cut["solids"].as_array().unwrap().len(), 1, "{cut}");
}

/// A solid is taken away: what it held up is named, and stays as it is (V463).
#[test]
fn what_stood_against_a_solid_that_goes_is_named() {
    let shop = Shop::new("bared");
    let (part, _, _) = block(&shop);
    let on = |name: &str, [x, y, u, v]: [i32; 4], foot: i32| {
        let outline = shop.drawn("rectangle", json!({"corners": [[x, y], [u, v]]}));
        shop.solid("extrude", json!({"outline": outline, "depth": 20, "origins": [[0, 0, foot]], "name": name}))
    };
    let lid = on("Lid", [0, 0, 100, 80], 60);
    on("Shelf", [0, 90, 100, 200], 0);
    // Nobody is there to say yes, so both still stand: the question names what would be left.
    for (goes, left) in [(&part, format!("Lid ({lid})")), (&lid, format!("Box ({part})"))] {
        let asked = shop.checked("delete_solid", json!({"parts": [goes]}), json!([])).unwrap_err();
        assert!(asked.contains(&format!("removes a solid; what stood against it stays: {left}; ")), "{asked}");
    }
}

#[test]
fn a_solid_in_several_places_has_the_box_round_all_and_the_volume_of_one() {
    let shop = Shop::new("places");
    let (part, _, _) = block(&shop);
    let row = shop.draw("array", json!({"part": part, "columns": 3, "rows": 1, "spacing": [200, 0]}));
    assert_eq!(told(&row, &part), json!({"volume": 480_000, "box": [0, 0, 0, 500, 80, 60]}));
}

#[test]
fn a_solid_that_stands_askew_has_its_exact_box_or_none() {
    let shop = Shop::new("askew");
    let (part, _, _) = block(&shop);
    // By 3, 4 and 5 the corners stay on whole numbers: 100 along (0.6, 0.8), 80 across.
    let two = shop.draw("array", json!({"part": part, "base": [0, 0], "count": 2, "degrees": 53.13010235415598}));
    assert_eq!(told(&two, &part)["box"], json!([-64, 0, 0, 100, 128, 60]));
    // A round one's corners do not say how far it reaches.
    let post = shop.post("Post", 300.0);
    let two = shop.draw("array", json!({"part": post, "base": [0, 0], "count": 2, "degrees": 30}));
    assert_eq!(told(&two, &post), json!({"volume": 125_663.7}));
}

/// The floor of a small house made 300 mm higher in one call: walls grow, one with a door cut out of it, the slab and the roof go up
/// whole, and a box without a role stays and is named (LC3, V236).
#[test]
fn a_house_grows_by_a_floor_that_is_made_higher() {
    let shop = Shop::new("grows");
    for (name, at) in [("Ground", 0), ("Eaves", 2800)] {
        shop.draw("level", json!({"name": name, "level": at}));
    }
    let stand = |name: &str, role: Option<&str>, [x, y, to_x, to_y]: [i32; 4], [foot, top]: [i32; 2]| {
        let outline = shop.drawn("rectangle", json!({"corners": [[x, y], [to_x, to_y]]}));
        let of = json!({"outline": outline, "holes": [], "depth": top - foot, "name": name, "origins": [[0, 0, foot]]});
        let part = shop.solid("extrude", of);
        if let Some(role) = role {
            shop.draw("describe", json!({"part": part, "role": role}));
        }
        part
    };
    let front = stand("Front", Some("wall"), [0, 0, 6000, 200], [0, 2600]);
    let back = stand("Back", Some("wall"), [0, 4800, 6000, 5000], [0, 2600]);
    let slab = stand("Slab", Some("slab"), [0, 0, 6000, 5000], [2600, 2800]);
    let roof = stand("Roof", Some("roof"), [-500, -500, 6500, 5500], [2800, 3000]);
    let store = stand("Store", None, [1000, 1000, 2000, 2000], [0, 2600]);
    let door = stand("Door", None, [1000, 0, 2000, 200], [0, 2100]);
    shop.draw("subtract", json!({"part": front, "with": [door]}));

    let grown = shop.draw("level", json!({"name": "Ground", "storey": 3100}));
    let volume = |part: &str| told(&grown, part)["volume"].as_f64().unwrap();
    assert_eq!(volume(&back), 6000.0 * 200.0 * 2900.0);
    assert_eq!(volume(&front), 6000.0 * 200.0 * 2900.0 - 1000.0 * 200.0 * 2100.0);
    assert_eq!(told(&grown, &slab), json!({"volume": 6_000_000_000_i64, "box": [0, 0, 2900, 6000, 5000, 3100]}));
    assert_eq!(told(&grown, &roof), json!({"volume": 8_400_000_000_i64, "box": [-500, -500, 3100, 6500, 5500, 3300]}));
    let said = grown.to_string();
    assert!(said.contains("nothing binds it") && said.contains("Store"), "{said}");
    assert!(grown["solids"].as_array().unwrap().iter().all(|s| s["id"] != *store), "{said}");
}
