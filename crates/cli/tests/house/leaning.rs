//! A leaning lattice tower, very rough: what bars in space are for (OC15a). Two spirals in short straight pieces climb round a
//! leaning axis, and posts carry them. Every size is ours. Each bar is held against its formula, and the plan and the
//! elevation against where the bars are known to pass.

use crate::build::{House, near};
use ludwig_book::Point2;
use ludwig_book::model::{Body, How};
use ludwig_math::interval::Box2;
use ludwig_math::num::{cos, sin};
use serde_json::{Value, json};
use std::f64::consts::{PI, TAU};

/// The tower's height, and how far its axis has gone sideways at the top, mm.
const HIGH: f64 = 40_000.0;
const LEAN: f64 = 12_000.0;
/// The spirals' distance from the axis at the foot and at the top.
const WIDE: [f64; 2] = [12_000.0, 4_000.0];
const TURNS: f64 = 2.0;
/// Straight pieces of a spiral.
const PIECES: usize = 48;
/// The bars' radius, and the posts'.
const RADIUS: f64 = 200.0;
const POST: f64 = 300.0;
/// The plan is cut at this height, halfway up a piece of each spiral.
const LEVEL: f64 = 10_400.0;
/// How far a middle may lie from where it is known to be, mm: the arithmetic's last digits.
const EXACT: f64 = 1e-6;

/// The spiral that starts at an angle, where it is at a share of the height.
fn at(start: f64, share: f64) -> [f64; 3] {
    let (r, a) = (WIDE[0] + (WIDE[1] - WIDE[0]) * share, start + TAU * TURNS * share);
    [LEAN * share + r * cos(a), r * sin(a), HIGH * share]
}

fn spiral(start: f64) -> Vec<[f64; 3]> {
    (0..=PIECES).map(|i| at(start, i as f64 / PIECES as f64)).collect()
}

/// A post from the foot to the top, straight: where the axis leans, so does it.
fn post(angle: f64) -> [[f64; 3]; 2] {
    [0.0, 1.0].map(|share| {
        let r = WIDE[0] + (WIDE[1] - WIDE[0]) * share;
        [LEAN * share + r * cos(angle), r * sin(angle), HIGH * share]
    })
}

fn posts() -> Vec<[[f64; 3]; 2]> {
    (0..6).map(|i| post(TAU * f64::from(i) / 6.0)).collect()
}

fn tower() -> House {
    let mut h = House::of("Leaning tower");
    h.figure("Plan");
    h.call("bar", &json!({ "radius": RADIUS, "name": "Spiral", "lines": [spiral(0.0), spiral(PI)] }));
    h.call("bar", &json!({ "radius": POST, "wall": 20.0, "name": "Post", "lines": posts() }));
    h
}

fn length([a, b]: [[f64; 3]; 2]) -> f64 {
    let [x, y, z] = [0, 1, 2].map(|i| b[i] - a[i]);
    (x * x + y * y + z * z).sqrt()
}

#[test]
fn a_bar_at_any_slant_has_its_profiles_area_times_its_length() {
    let mut h = House::of("Bars");
    h.figure("Plan");
    let ways =
        [[3000.0, 0.0, 0.0], [0.0, 0.0, 3000.0], [0.0, 0.0, -3000.0], [1.0, 2.0, 3000.0], [-700.0, 1900.0, 2300.0]];
    let foot = [5000.0, -2000.0, 100.0];
    for (i, way) in ways.into_iter().enumerate() {
        let to = [0, 1, 2].map(|k| foot[k] + way[k]);
        let long = length([foot, to]);
        let made = |h: &mut House, name: &str, mut args: Value| {
            args["lines"] = json!([[foot, to]]);
            args["name"] = json!(name);
            h.call("bar", &args);
            h.shape(name).measures.volume_mm3
        };
        let round = made(&mut h, &format!("Round {i}"), json!({ "radius": 50 }));
        near("a round bar", round, PI * 2500.0 * long);
        let tube = made(&mut h, &format!("Tube {i}"), json!({ "radius": 50, "wall": 4 }));
        near("a tube", tube, PI * (2500.0 - 46.0 * 46.0) * long);
        // An angle of steel, drawn anywhere on the figure.
        let corners = [[900, 0], [980, 0], [980, 8], [908, 8], [908, 80], [900, 80]];
        let angle = crate::build::path(&h.call("polyline", &json!({ "refs": corners, "closed": true })));
        let angle = made(&mut h, &format!("Angle {i}"), json!({ "outline": angle }));
        near("an angle", angle, (80.0 * 8.0 + 72.0 * 8.0) * long);
    }
}

/// The box round each path a view draws of one kind, on its sheet.
fn drawn(h: &House, view: &str, kind: &str) -> Vec<Box2> {
    let items = h.sheet(view).live().filter(|i| i.meta.id.starts_with(kind));
    let paths = items.filter_map(|i| if let Body::Path(p) = &i.body { Some(&p.path) } else { None });
    paths.filter_map(|p| Box2::around(p.curves().iter().map(|c| c.bbox()).flat_map(|b| [b.min, b.max]))).collect()
}

/// Where a line from point to point passes a height.
fn passes([a, b]: [[f64; 3]; 2], z: f64) -> Point2 {
    let t = (z - a[2]) / (b[2] - a[2]);
    Point2::new(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)
}

#[test]
fn the_tower_is_cut_in_a_plan_and_seen_in_an_elevation() {
    let mut h = tower();
    let bars: usize = h.book().parts.iter().map(|p| p.def.places.len()).sum();
    assert_eq!(bars, 2 * PIECES + 6);
    assert!(h.book().parts.iter().all(|p| matches!(p.def.how, How::Depth(d) if d > 0.0)));
    h.cut();
    h.call("floor_plan", &json!({ "level": LEVEL, "name": "At ten metres" }));
    h.open("Plan");
    h.call("elevation", &json!({ "from": [-20_000, -30_000], "to": [40_000, -30_000], "name": "South" }));
    h.cut();

    // The plan cuts each bar in an ellipse whose middle is where the bar's own passes the level: six posts, two spirals.
    let cut = drawn(&h, "At ten metres", "cut/");
    let step = (LEVEL / HIGH * PIECES as f64) as usize;
    let climbs = [spiral(0.0), spiral(PI)].map(|s| [s[step], s[step + 1]]);
    let missed: Vec<Point2> = posts()
        .into_iter()
        .chain(climbs)
        .map(|bar| passes(bar, LEVEL))
        .filter(|m| !cut.iter().any(|b| (b.min + (b.max - b.min) * 0.5).distance(*m) < EXACT))
        .collect();
    assert_eq!(missed, [], "{cut:?}");
    // The elevation holds all of it, from the ground to the top.
    let seen = drawn(&h, "South", "seen/");
    let (low, high) = seen.iter().fold((f64::INFINITY, 0.0f64), |(a, b), p| (a.min(p.min.y), b.max(p.max.y)));
    assert!((-POST..=0.0).contains(&low) && (HIGH..HIGH + POST).contains(&high), "{low} to {high}");
}
