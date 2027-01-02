//! A house of concrete, very abstract, with round walls, ramps
//! at a slant, ribbon windows and a view of every kind. Its columns stand 4.75 m apart, as built; every other size is a round
//! number of ours, so where each corner lies is known, and each view is held against that.
//!
//! What the views hold is written down in [`HELD`]. A change of how views are made shows there first.

use crate::Chapter;
use crate::build::{House, path};
use ludwig_book::eye::HOME;
use ludwig_book::model::{Anchor, Body};
use ludwig_book::page::{Page, svg::svg};
use ludwig_book::{Point2, Point3, placed};
use serde_json::{Value, json};

const GRID: f64 = 4750.0;
/// The first floor, mm: a box round the columns, west, south, east and north.
const BOX: [f64; 4] = [-1250.0, -250.0, 20250.0, 19250.0];
/// The frame: columns, slabs and ramps of reinforced concrete.
const CONCRETE: &str = "LW-RC";
/// The walls it carries.
const RENDER: &str = "LW-PLASTER";
/// How far a point of a view may lie from where it is known to be, mm: the arithmetic's last digits.
const EXACT: f64 = 1e-6;

/// Each view, and how many lines of it are cut, seen and hidden.
const HELD: [(&str, [usize; 3]); 9] = [
    ("South", [1, 42, 0]),
    ("North", [1, 38, 0]),
    ("East", [1, 45, 0]),
    ("West", [1, 40, 0]),
    ("Along the ramp", [15, 39, 0]),
    ("Across the ramp", [14, 50, 0]),
    ("Ground floor", [31, 7, 0]),
    ("First floor", [5, 22, 0]),
    ("Roof garden", [1, 23, 0]),
];

fn draw(h: &mut House, row: &str, args: &Value) -> String {
    path(&h.call(row, args))
}

fn closed(h: &mut House, corners: &[[f64; 2]]) -> String {
    draw(h, "polyline", &json!({ "refs": corners, "closed": true }))
}

fn rect(h: &mut House, [w, s, e, n]: [f64; 4]) -> String {
    draw(h, "rectangle", &json!({ "corners": [[w, s], [e, n]] }))
}

fn arc(h: &mut House, through: [[f64; 2]; 3]) -> String {
    draw(h, "arc", &json!({ "through": through }))
}

/// A solid on each origin, its holes named.
fn solid(h: &mut House, name: &str, outline: &str, holes: &[&str], depth: f64, origins: &[[f64; 3]]) {
    let args = json!({ "outline": outline, "holes": holes, "depth": depth, "name": name, "origins": origins });
    h.call("extrude", &args);
}

/// What a part is of, and what it is in the building where there is a word for it.
fn say(h: &mut House, name: &str, material: &str, role: Option<&str>) {
    let mut said = json!({ "part": h.part(name).id().0, "material": material });
    if let Some(role) = role {
        said["role"] = json!(role);
    }
    h.call("describe", &said);
}

/// From the north-west, a little above a person's head.
fn home(h: &mut House) {
    let stand = json!({ "middle": [9500, 9500, 3600], "turn": 218, "tilt": 9, "height": 15000, "perspective": true });
    h.view(HOME, &stand);
}

fn columns(h: &mut House) {
    h.figure("Plan");
    let one = draw(h, "circle", &json!({ "center": [0, 0], "radius": 140 }));
    // Five by five, but where the ramp goes up; there the columns stand in pairs beside it.
    let all = (0..25).map(|n| (n / 5, n % 5)).filter(|(i, j)| *i != 2 || *j == 0 || *j == 4);
    let grid = all.map(|(i, j)| [f64::from(i) * GRID, f64::from(j) * GRID, 0.0]);
    let pairs = [7850.0, 11150.0].into_iter().flat_map(|x| [1.0, 2.0, 3.0].map(|j| [x, j * GRID, 0.0]));
    solid(h, "Column", &one, &[], 2800.0, &grid.chain(pairs).collect::<Vec<_>>());
    say(h, "Column", CONCRETE, Some("column"));
}

fn floors_and_box(h: &mut House) {
    let ground = rect(h, [-6000.0, -6000.0, 25000.0, 25000.0]);
    solid(h, "Ground", &ground, &[], 300.0, &[[0.0, 0.0, -300.0]]);
    let (floor, void) = (rect(h, BOX), rect(h, [8100.0, 4000.0, 10900.0, 15500.0]));
    solid(h, "First floor", &floor, &[&void], 300.0, &[[0.0, 0.0, 2800.0]]);
    let [w, s, e, n] = BOX;
    let roof = [
        [w, s],
        [10900.0, s],
        [10900.0, 4000.0],
        [8100.0, 4000.0],
        [8100.0, 15500.0],
        [10900.0, 15500.0],
        [10900.0, 10000.0],
        [e, 10000.0],
        [e, n],
        [w, n],
    ];
    let roof = closed(h, &roof);
    solid(h, "Roof", &roof, &[], 300.0, &[[0.0, 0.0, 6200.0]]);

    let outside = rect(h, BOX);
    let inside = draw(h, "offset", &json!({ "item": outside, "side": "left", "distance": 200 }));
    solid(h, "Box", &outside, &[&inside], 3100.0, &[[0.0, 0.0, 3100.0]]);
    // The ribbon windows: a slab of air each way.
    for (name, air) in
        [("Ribbon 1", [0.0, -1000.0, 19000.0, 20000.0]), ("Ribbon 2", [-2000.0, 1000.0, 21000.0, 18000.0])]
    {
        let air = rect(h, air);
        solid(h, name, &air, &[], 1200.0, &[[0.0, 0.0, 4200.0]]);
        h.combine("subtract", "Box", name);
    }
    say(h, "Ground", "LW-GROUND", None);
    say(h, "First floor", CONCRETE, Some("slab"));
    say(h, "Roof", CONCRETE, Some("roof"));
    say(h, "Box", RENDER, Some("wall"));
}

fn round_walls(h: &mut House) {
    // Below, a U: straight to the south, half round to the north.
    let open = [[3500.0, 12500.0], [3500.0, 1500.0], [15500.0, 1500.0], [15500.0, 12500.0]];
    let wall = draw(h, "polyline", &json!({ "refs": open }));
    let round = arc(h, [[3500.0, 12500.0], [9500.0, 18500.0], [15500.0, 12500.0]]);
    h.call("join", &json!({ "items": [wall, round] }));
    let inside = draw(h, "offset", &json!({ "item": wall, "side": "left", "distance": 150 }));
    solid(h, "Ground floor wall", &wall, &[&inside], 2800.0, &[[0.0, 0.0, 0.0]]);

    // On the roof, a screen: straight, a quarter round, straight.
    let half = std::f64::consts::FRAC_1_SQRT_2;
    let bend = |r: f64| [4000.0 + r * half, 15150.0 + r * half];
    let west = [[4000.0, 17650.0], [2000.0, 17650.0], [2000.0, 17500.0], [4000.0, 17500.0]];
    let south = [[6350.0, 15150.0], [6350.0, 12000.0], [6500.0, 12000.0], [6500.0, 15150.0]];
    let west = draw(h, "polyline", &json!({ "refs": west }));
    let inner = arc(h, [[4000.0, 17500.0], bend(2350.0), [6350.0, 15150.0]]);
    let south = draw(h, "polyline", &json!({ "refs": south }));
    let outer = arc(h, [[6500.0, 15150.0], bend(2500.0), [4000.0, 17650.0]]);
    h.call("join", &json!({ "items": [west, inner, south, outer] }));
    solid(h, "Roof screen", &west, &[], 2300.0, &[[0.0, 0.0, 6500.0]]);
    for name in ["Ground floor wall", "Roof screen"] {
        say(h, name, RENDER, Some("wall"));
    }
}

/// Four flights and two landings, drawn from the side.
fn ramp(h: &mut House) {
    h.section("Ramp side", (8100.0, 0.0), (8100.0, 19000.0));
    let flight = |a: f64, b: f64| vec![[4000.0, a - 200.0], [14000.0, b - 200.0], [14000.0, b], [4000.0, a]];
    let landing = |z: f64| vec![[14000.0, z - 200.0], [15500.0, z - 200.0], [15500.0, z], [14000.0, z]];
    let runs = [
        ("Flight 1", flight(0.0, 1550.0), 8100.0, 1300.0),
        ("Landing 1", landing(1550.0), 8100.0, 2800.0),
        ("Flight 2", flight(3100.0, 1550.0), 9600.0, 1300.0),
        ("Flight 3", flight(3100.0, 4800.0), 8100.0, 1300.0),
        ("Landing 2", landing(4800.0), 8100.0, 2800.0),
        ("Flight 4", flight(6500.0, 4800.0), 9600.0, 1300.0),
    ];
    for (name, corners, x, wide) in runs {
        let side = closed(h, &corners);
        solid(h, name, &side, &[], wide, &[[x, 0.0, 0.0]]);
        say(h, name, CONCRETE, Some("slab"));
    }
}

fn views(h: &mut House) {
    let (lo, hi) = (-7000.0, 26000.0);
    let upright = [
        ("elevation", "South", [lo, -3000.0], [hi, -3000.0]),
        ("elevation", "North", [hi, 22000.0], [lo, 22000.0]),
        ("elevation", "East", [23000.0, lo], [23000.0, hi]),
        ("elevation", "West", [-3000.0, hi], [-3000.0, lo]),
        ("section", "Along the ramp", [8750.0, hi], [8750.0, lo]),
        ("section", "Across the ramp", [lo, 7000.0], [hi, 7000.0]),
    ];
    for (row, name, from, to) in upright {
        h.open("Plan");
        h.call(row, &json!({ "from": from, "to": to, "name": name }));
    }
    for (name, level) in [("Ground floor", 1200.0), ("First floor", 4500.0), ("Roof garden", 7000.0)] {
        h.open("Plan");
        h.call("floor_plan", &json!({ "level": level, "name": name }));
    }
}

/// All the views on one sheet, laid out by one command.
fn sheet(h: &mut House) {
    h.open("Sheet 1");
    h.call("edit_paper", &json!({ "format": "A1", "landscape": true, "scale": null }));
    let title = json!({ "project": "Concrete house", "title": "Plans, sections, elevations", "number": "1" });
    h.call("title_block", &title);
    h.call("lay_out", &json!({}));
}

/// The chapters in their order.
pub const CHAPTERS: [Chapter; 7] = [
    ("Where it is looked at from", home),
    ("The columns", columns),
    ("The floors and the box", floors_and_box),
    ("The round walls", round_walls),
    ("The ramp", ramp),
    ("The views", views),
    ("The sheet", sheet),
];

pub fn house() -> House {
    crate::built(House::of("Concrete house"), &CHAPTERS)
}

/// Every end of a line on a view, where it lies in the house.
fn ends(h: &House, view: &str) -> Vec<Point3> {
    let sheet = h.sheet(view);
    let Anchor::View { frame, .. } = &sheet.head.anchor else { panic!("{view} is no view") };
    let paths = sheet.live().filter_map(|i| if let Body::Path(p) = &i.body { Some(&p.path) } else { None });
    let on: Vec<Point2> = paths.flat_map(|p| p.spans().map(|s| s.to()).chain([p.start()])).collect();
    on.into_iter().map(|p| frame.to_world(p).expect("on the plane")).collect()
}

fn off(ends: &[Point3], [x, y, z]: [f64; 3]) -> f64 {
    let to = Point3::new(x, y, z);
    ends.iter().map(|p| p.distance(to)).fold(f64::INFINITY, f64::min)
}

#[test]
fn every_view_of_the_concrete_house_is_exact() {
    let h = house();
    // Where the cut at x 8750 meets the round wall, 6000 and 5850 from its middle.
    let round = |r: f64| 12500.0 + (r * r - 750.0f64.powi(2)).sqrt();
    // Three tenths up a flight, and where the lowest one passes a height.
    let (low, high) = (1550.0 * 0.3, 6500.0 - 1700.0 * 0.3);
    let known: [(&str, &str, [f64; 3]); 19] = [
        ("Along the ramp", "the round wall, outside", [8750.0, round(6000.0), 0.0]),
        ("Along the ramp", "the round wall, inside", [8750.0, round(5850.0), 2800.0]),
        ("Along the ramp", "the top of flight 1", [8750.0, 14000.0, 1550.0]),
        ("Along the ramp", "the top of flight 3", [8750.0, 14000.0, 4800.0]),
        ("Along the ramp", "the first floor's edge", [8750.0, 4000.0, 3100.0]),
        ("Along the ramp", "the roof's edge", [8750.0, 15500.0, 6500.0]),
        ("Along the ramp", "the window's sill", [8750.0, -250.0, 4200.0]),
        ("Along the ramp", "the window's head", [8750.0, 19250.0, 5400.0]),
        ("Across the ramp", "flight 1", [8100.0, 7000.0, low]),
        ("Across the ramp", "flight 4", [10900.0, 7000.0, high]),
        ("Across the ramp", "the roof's edge", [8100.0, 7000.0, 6500.0]),
        ("Across the ramp", "the box's corner", [20250.0, 7000.0, 3100.0]),
        // Beyond the cuts: a column's side where it comes up behind flight 1, and the screen over the roof.
        ("Along the ramp", "a column behind flight 1", [8750.0, 4750.0 - 140.0, 1550.0 * 0.061]),
        ("Across the ramp", "the roof screen's corner", [6350.0, 7000.0, 8800.0]),
        ("Ground floor", "flight 1 meets the cut", [8100.0, 4000.0 + 10000.0 * 1200.0 / 1550.0, 1200.0]),
        ("Ground floor", "the wall's corner, outside", [3500.0, 1500.0, 1200.0]),
        ("Ground floor", "the wall's corner, inside", [15350.0, 1650.0, 1200.0]),
        ("First floor", "a window's jamb", [19000.0, -250.0, 4500.0]),
        ("First floor", "flight 3 meets the cut", [8100.0, 4000.0 + 10000.0 * 1400.0 / 1700.0, 4500.0]),
    ];
    let missed: Vec<String> = known
        .iter()
        .map(|(view, what, at)| (view, what, off(&ends(&h, view), *at)))
        .filter(|(_, _, miss)| *miss > EXACT)
        .map(|(view, what, miss)| format!("{view}, {what}: {miss} mm off"))
        .collect();
    assert_eq!(missed, Vec::<String>::new());
}

#[test]
fn every_view_of_the_concrete_house_holds_what_it_held() {
    let h = house();
    let count = |view: &str, kind: &str| h.sheet(view).live().filter(|i| i.meta.id.starts_with(kind)).count();
    let held = HELD.map(|(view, _)| (view, ["cut/", "seen/", "hidden/"].map(|kind| count(view, kind))));
    assert_eq!(held, HELD);
}

#[test]
fn a_longer_box_reaches_every_view_that_shows_it() {
    let mut h = house();
    let east = |h: &House, view: &str| ends(h, view).iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
    assert_eq!(east(&h, "Across the ramp"), 25000.0, "the ground");
    let corner = [20250.0, 7000.0, 3100.0];
    assert!(off(&ends(&h, "Across the ramp"), corner) <= EXACT);
    h.open("Plan");
    h.call("stretch", &json!({ "corners": [[20000, -1000], [20500, 20000]], "base": [0, 0], "target": [1000, 0] }));
    for (view, y) in [("Across the ramp", 7000.0), ("South", -3000.0)] {
        let now = ends(&h, view);
        assert!(off(&now, [21250.0, y, 3100.0]) <= EXACT, "{view} follows");
        assert!(off(&now, [20250.0, y, 3100.0]) > 1.0, "{view} keeps nothing of before");
    }
}

#[test]
fn it_is_seen_from_its_kept_view_and_only_what_is_built_in_touches() {
    let mut h = house();
    assert_eq!(h.under(HOME, [1500.0, 950.0], [0.5, 0.5]), "Box", "the middle of the picture");
    // The ramp starts in the ground: its foot is the one thing that two solids share.
    let shared = h.clashes();
    assert!(!shared.is_empty(), "the foot of the ramp");
    for both in shared {
        assert!(both.contains("Ground 0") && both.contains("Flight 1 0"), "{both}");
    }
}

/// Nine views and no overlap, each inside the page, and nothing of them is left out.
#[test]
fn its_views_are_issued_on_one_sheet() {
    let h = house();
    let paper = h.sheet("Plans, sections, elevations");
    let page = paper.head.rect.expect("a size");
    let on: Vec<_> = placed::views(paper)
        .into_iter()
        .map(|item| {
            let Body::View(view) = &item.body else { panic!("a view") };
            let figure = placed::figure(h.book(), item).expect("its figure");
            (figure.head.name.clone(), placed::shown(h.book(), figure, view, item.place).expect("it shows something"))
        })
        .collect();
    assert!(HELD.iter().all(|(view, _)| on.iter().any(|(name, _)| name == view)), "every view is placed");
    for (i, (name, at)) in on.iter().enumerate() {
        let inside = at.min.x > page.min.x && at.max.x < page.max.x && at.min.y > page.min.y && at.max.y < page.max.y;
        assert!(inside && on[..i].iter().all(|b| !b.1.overlaps(at)), "{name} lies on the page and on no other");
    }
    let issued = Page::of(h.book(), paper).expect("a page");
    assert_eq!((issued.size.x, issued.size.y), (841.0, 594.0));
    assert!(issued.left_out.is_empty() && svg(&issued).len() > 10_000);
}
