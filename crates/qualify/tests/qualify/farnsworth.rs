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

#[test]
fn the_door_and_the_hopper_windows_fit_their_glass() {
    let s = survey();
    let (floor, ceiling) = (number(&s, "/written/house/floor_z"), number(&s, "/written/house/ceiling_z"));
    let door = &s["scaled"]["entrance"];
    let (bars, leaves, glass) = (numbers(&door["bars"]), numbers(&door["leaves"]), numbers(&door["glass_z"]));
    assert!(0.0 < bars[0] && bars[1] < number(&s, "/written/house/width"), "in the west side");
    near("a bar on each side", leaves[0] - bars[0], bars[1] - leaves[1], 0.25);
    assert!(floor < glass[0] && glass[1] < ceiling, "the leaves reach from floor to ceiling, the glass within");
    let cross = numbers(s.pointer("/scaled/hopper/cross_bar_z").unwrap());
    assert!(floor < cross[0] && cross[0] < cross[1] && cross[1] < ceiling, "the bar lies above the hoppers");
}

#[test]
fn the_edges_of_the_detail_sheet_fit_the_written_levels() {
    let s = survey();
    let roof = |name: &str| number(&s, &format!("/scaled/roof_edge/{name}"));
    let depth = number(&s, "/written/house/girder_depth");
    let steel = number(&s, "/written/house/ceiling_z") + roof("steel_above_ceiling") + depth;
    // The guard ends at the printed level, 5/8 in above where sheet 8 alone would have it.
    let drawn = steel + 4.875;
    near("the top of the cornice", drawn, number(&s, "/written/house/cornice_z"), 0.65);
    assert!(roof("plate/to") == roof("face/to") && roof("face/to") < roof("guard/to"), "each covers the one below");
    // The stones start beyond the steel, and the glass stands on the steel and in the paving's gap.
    let floor = |name: &str| number(&s, &format!("/scaled/floor_edge/{name}"));
    assert!(number(&s, "/scaled/channel/width") < floor("paving_inset"));
    let glass = number(&s, "/scaled/glazing/depth");
    assert!(glass < number(&s, "/scaled/channel/width") && glass < floor("sill_width"));
    assert!(floor("sill_width") < floor("paving_gap_at_glass"));
}
