//! A refusal for a size names the most that works (LC6): that much is made, and a little more is refused again.

use super::no_solid::Shop;
use serde_json::{Value, json};

/// The number or the pair after "up to" in a refusal.
fn most(said: &str) -> Value {
    let after = said.split("up to ").nth(1).unwrap_or_else(|| panic!("no size named: {said}"));
    let end = if after.starts_with('[') { after.find(']').unwrap() + 1 } else { after.find(' ').unwrap() };
    serde_json::from_str(&after[..end]).unwrap()
}

/// Refused with `size`, and again with 0.02 more than what the refusal names; that much itself is made.
fn holds(shop: &Shop, row: &str, args: impl Fn(&Value) -> Value, size: Value, near: f64) {
    let refused = |size: &Value| shop.call(row, &args(size)).expect_err(row);
    let said = most(&refused(&size));
    let first = |v: &Value| v.as_f64().or_else(|| v[0].as_f64()).unwrap();
    assert!((first(&said) - near).abs() < 0.02, "{row}: {said}, not about {near}");
    let more = match &said {
        Value::Array(all) => all.iter().map(|n| json!(n.as_f64().unwrap() + 0.02)).collect(),
        n => json!(n.as_f64().unwrap() + 0.02),
    };
    assert_eq!(first(&most(&refused(&more))), first(&said), "{row}");
    shop.draw(row, args(&said));
}

fn slab(shop: &Shop) -> (String, String) {
    let outline = shop.drawn("rectangle", json!({"corners": [[0, 0], [100, 80]]}));
    let part = shop.solid("extrude", json!({"outline": outline, "depth": 60, "name": "Box", "holes": []}));
    (outline, part)
}

#[test]
fn a_wall_too_thick_is_told_the_thickest() {
    let shop = Shop::new("wall-most");
    let (_, part) = slab(&shop);
    holds(&shop, "shell", |t| json!({"part": part, "thick": t, "open": ["front"]}), json!(45), 40.0);
}

#[test]
fn a_rim_too_wide_is_told_the_widest() {
    let shop = Shop::new("rim-most");
    let (_, part) = slab(&shop);
    holds(&shop, "rim", |s| json!({"part": part, "face": "front", "cut": s}), json!(300), 40.0);
    let post = shop.post("Post", 300.0);
    holds(&shop, "rim", |s| json!({"part": post, "face": "back", "round": s}), json!(35), 20.0);
}

#[test]
fn an_offset_and_a_chamfer_too_far_are_told_how_far() {
    let shop = Shop::new("line-most");
    let outline = shop.drawn("rectangle", json!({"corners": [[0, 0], [100, 80]]}));
    let inside = |d: &Value| json!({"at": [50, 40], "side": "inside", "distance": d});
    holds(&shop, "offset", inside, json!(55), 40.0);
    let inside = |d: &Value| json!({"item": outline, "side": "left", "distance": d});
    holds(&shop, "offset", inside, json!(55), 40.0);
    let [a, b] = [[[200, 0], [200, 50]], [[200, 0], [300, 0]]].map(|refs| shop.drawn("line", json!({"refs": refs})));
    let pick = |id: &str, near: [i32; 2]| json!({"curve": {"item": id}, "near": near});
    let cut = |s: &Value| json!({"picks": [pick(&a, [200, 40]), pick(&b, [280, 0])], "setbacks": s});
    holds(&shop, "chamfer", cut, json!([90, 90]), 50.0);
}

#[test]
fn a_size_is_not_named_where_none_would_do() {
    let shop = Shop::new("no-most");
    let arc = shop.drawn("arc", json!({"start": [100, 0], "center": [0, 0], "end": [-100, 0], "ccw": true}));
    let line = shop.drawn("line", json!({"refs": [[-100, 0], [100, 0]]}));
    shop.draw("join", json!({"items": [arc, line]}));
    let part = shop.solid("extrude", json!({"outline": arc, "depth": 60, "name": "Half", "holes": []}));
    let said = shop.call("rim", &json!({"part": part, "face": "front", "round": 5})).unwrap_err();
    assert!(said.contains("sharp corner beside an arc") && !said.contains("up to"), "{said}");
}

#[test]
fn an_unknown_row_is_told_the_nearest() {
    let shop = Shop::new("near");
    for (wrong, near) in [("extrud", "extrude"), ("chamfre", "chamfer"), ("bezier", "smooth_curve")] {
        let said = shop.call(wrong, &json!({})).unwrap_err();
        assert!(said.contains(&format!("no row `{wrong}`")) && said.contains(near), "{said}");
    }
}
