//! Chapter 6, where the house is looked at from: it opens outside, over the terrace, on the kept view called Home.

use crate::build::House;
use crate::survey::Rect;
use ludwig_book::eye::HOME;
use serde_json::json;

/// A screen to look on, px.
const SCREEN: [f64; 2] = [1500.0, 950.0];

pub fn build(h: &mut House) {
    // From the south-west, a little above a person's head: the middle is where the upper stair meets the terrace.
    let Rect(_, _, _, north) = h.survey.terrace();
    let stairs = h.survey.sizes("/derived/stairs_x");
    let up = h.survey.size("/written/house/floor_z") * 2.0;
    let middle = [(stairs[0] + stairs[1]) / 2.0, north, up];
    h.view(HOME, &json!({ "middle": middle, "turn": 226, "tilt": 8, "height": 13500, "perspective": true }));
}

#[test]
fn the_house_opens_outside_over_the_terrace() {
    let mut h = crate::whole();
    let under = |h: &mut House, across: f64, down: f64| h.under(HOME, SCREEN, [across, down].map(|n| n / 100.0));
    assert_eq!(under(&mut h, 50.0, 85.0), "Terrace paving", "in front");
    assert_eq!(under(&mut h, 28.0, 55.0), "Porch paving", "above it, the porch");
    assert_eq!(under(&mut h, 90.0, 5.0), "", "the sky");
    // As much height is seen on every screen: on a narrow one the terrace is still in front.
    assert_eq!(h.under(HOME, [390.0, 844.0], [0.5, 0.85]), "Terrace paving", "on a phone");
}
