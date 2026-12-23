//! The surveyed sizes of the Farnsworth House agree with each other, so that a drawing built from them can be judged
//! by them (`fixtures/modeling/farnsworth-house.md`).

use serde_json::Value;

fn survey() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/modeling/farnsworth-house.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn number(v: &Value, at: &str) -> f64 {
    v.pointer(at).and_then(Value::as_f64).unwrap_or_else(|| panic!("no number at {at}"))
}

fn numbers(v: &Value) -> Vec<f64> {
    v.as_array().unwrap().iter().map(|n| n.as_f64().unwrap()).collect()
}

fn near(what: &str, a: f64, b: f64, within: f64) {
    assert!((a - b).abs() <= within, "{what}: {a} and {b} differ by more than {within} in");
}

#[test]
fn each_chain_adds_up_to_its_total() {
    let s = survey();
    let chains = s.pointer("/written/chains").unwrap().as_array().unwrap();
    assert_eq!(chains.len(), 6);
    for c in chains {
        let sum: f64 = numbers(&c["parts"]).iter().sum();
        near(c["of"].as_str().unwrap(), sum, c["total"].as_f64().unwrap() + c["off"].as_f64().unwrap(), 0.0);
    }
}

#[test]
fn the_places_follow_from_the_written_sizes() {
    let s = survey();
    let (length, width) = (number(&s, "/written/house/length"), number(&s, "/written/house/width"));
    let half = number(&s, "/scaled/column/depth") / 2.0;

    let spans = numbers(s.pointer("/written/chains/0/parts").unwrap());
    let mut x = 0.0;
    for (column, span) in numbers(&s["derived"]["house_columns_x"]).into_iter().zip(spans) {
        x += span;
        near("a house column", column, x, 0.0);
    }
    assert_eq!(numbers(&s["derived"]["house_columns_y"]), [-half, width + half]);

    let (tx, ty) = (numbers(&s["derived"]["terrace_x"]), numbers(&s["derived"]["terrace_y"]));
    near("the terrace's east edge", tx[1], length - number(&s, "/written/terrace/east_edge_to_house_east_edge"), 0.0);
    near("the terrace's length", tx[1] - tx[0], number(&s, "/written/terrace/length"), 0.0);
    near("the terrace's width", ty[1] - ty[0], number(&s, "/written/terrace/width"), 0.0);
    near("the gap", -ty[1], number(&s, "/written/terrace/gap_to_house"), 0.0);

    // Two of the terrace's six columns are the house's own, so the two rows of columns must line up.
    let own: Vec<Vec<f64>> = s["derived"]["terrace_columns"].as_array().unwrap().iter().map(numbers).collect();
    near("the shared columns", own[1][0], number(&s, "/derived/house_columns_x/0"), 0.5);
    near("the shared columns", own[2][0], number(&s, "/derived/house_columns_x/1"), 0.5);
    assert_eq!(own[3], [own[0][0], ty[1] + half], "the north-west column, which the survey's plan leaves out");
}

#[test]
fn the_paving_and_the_stairs_fit_their_floors() {
    let s = survey();
    let (ew, ns) = (number(&s, "/written/paving/east_west"), number(&s, "/written/paving/north_south"));
    // What is left over is the steel edge: under half a foot on each side.
    for (floor, columns, rows) in [("house", 28.0, 14.0), ("terrace", 20.0, 11.0)] {
        let over_x = number(&s, &format!("/written/{floor}/length")) - columns * ew;
        let over_y = number(&s, &format!("/written/{floor}/width")) - rows * ns;
        assert!(
            (0.0..12.0).contains(&over_x) && (0.0..12.0).contains(&over_y),
            "{floor}: {over_x} × {over_y} left over"
        );
    }
    let up = &s["scaled"]["upper_stair"];
    near(
        "the upper stair's rise",
        number(up, "/treads") * number(up, "/riser"),
        number(&s, "/written/house/floor_z"),
        0.01,
    );
    let run = number(up, "/landing_run") + (number(up, "/treads") - 1.0) * number(up, "/tread_run");
    near("the upper stair's run", run, number(&s, "/written/stairs/upper_run"), 0.5);
    let low = &s["scaled"]["lower_stair"];
    near(
        "the lower stair's run",
        number(low, "/treads") * number(low, "/tread_run"),
        number(&s, "/written/stairs/lower_run"),
        0.01,
    );
}
