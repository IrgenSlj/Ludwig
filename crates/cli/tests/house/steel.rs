//! Chapter 1, the steel: twelve columns of one section, and the channels round both floors and the roof.

use crate::build::{House, Outline};
use crate::survey::Rect;

/// A wide flange section round its middle, its web along y: across the house.
fn wide_flange(depth: f64, width: f64, flange: f64, web: f64) -> Vec<(f64, f64)> {
    let (a, b, c, g) = (width / 2.0, web / 2.0, depth / 2.0, depth / 2.0 - flange);
    let half = [(a, -c), (a, -g), (b, -g), (b, g), (a, g), (a, c)];
    half.into_iter().chain(half.map(|(x, y)| (-x, -y))).collect()
}

/// The channels stand on edge round a floor, webs outward: one ring for the webs, one for the flanges, below and above.
fn channels(h: &mut House, name: &str, edge: Rect, from: f64) {
    let [depth, width, web, flange] = channel(h);
    h.solid(
        &format!("{name}, web"),
        "beam",
        &Outline::Rect(edge),
        Some(edge.inset(web)),
        (from, from + depth),
        &[(0.0, 0.0, 0.0)],
    );
    let (inner, top) = (edge.inset(web), depth - flange);
    let both = [(0.0, 0.0, 0.0), (0.0, 0.0, top)];
    h.solid(
        &format!("{name}, flanges"),
        "beam",
        &Outline::Rect(inner),
        Some(edge.inset(width)),
        (from, from + flange),
        &both,
    );
}

fn channel(h: &House) -> [f64; 4] {
    ["/written/house/girder_depth", "/assumed/channel/width", "/assumed/channel/web", "/assumed/channel/flange"]
        .map(|at| h.survey.size(at))
}

fn section(h: &House) -> [f64; 4] {
    ["depth", "flange_width", "flange", "web"].map(|n| h.survey.size(&format!("/scaled/column/{n}")))
}

/// The levels a column stands between: the ground, and a little below the top of what it carries.
fn stands(h: &House, girder_top: f64) -> (f64, f64) {
    (h.survey.size("/scaled/ground_z"), girder_top - h.survey.size("/scaled/column/top_below_girder_top"))
}

pub fn build(h: &mut House) {
    let [depth, width, flange, web] = section(h);
    let profile = Outline::Corners(wide_flange(depth, width, flange, web));
    let (xs, ys) = (h.survey.sizes("/derived/house_columns_x"), h.survey.sizes("/derived/house_columns_y"));
    let house: Vec<_> = xs.iter().flat_map(|&x| ys.iter().map(move |&y| (x, y, 0.0))).collect();
    let terrace: Vec<_> = h.survey.points("/derived/terrace_columns").into_iter().map(|(x, y)| (x, y, 0.0)).collect();
    let roof = h.survey.sizes("/assumed/roof_girder_z");

    h.figure("Column");
    let (long, short) = (stands(h, roof[1]), stands(h, h.survey.size("/written/terrace/floor_z")));
    h.solid("House column", "column", &profile, None, long, &house);
    h.solid("Terrace column", "column", &profile, None, short, &terrace);

    h.figure("Girders");
    let deep = h.survey.size("/written/house/girder_depth");
    channels(h, "Floor girder", h.survey.house(), h.survey.size("/written/house/floor_z") - deep);
    channels(h, "Roof girder", h.survey.house(), roof[0]);
    channels(h, "Terrace girder", h.survey.terrace(), h.survey.size("/written/terrace/floor_z") - deep);
}

fn near(what: &str, got: f64, want: f64) {
    assert!((got - want).abs() <= 1e-9 * want.abs(), "{what}: {got} for {want}");
}

#[test]
fn the_steel_stands_where_the_survey_has_it() {
    let mut h = House::new();
    build(&mut h);
    assert_eq!(
        h.rows(),
        ["describe", "extrude", "new_figure", "polyline", "rectangle"],
        "the commands this chapter proves"
    );

    // One section for all twelve columns: eight of the house, which carry the terrace's edge too, and the terrace's four.
    let [depth, width, flange, web] = section(&h);
    let area = 2.0 * width * flange + (depth - 2.0 * flange) * web;
    let roof = h.survey.sizes("/assumed/roof_girder_z");
    let tall = stands(&h, roof[1]);
    for (name, count, (from, to)) in [("House column", 8, tall), ("Terrace column", 4, stands(&h, 0.0))] {
        assert_eq!(h.part(name).def.places.len(), count, "{name}");
        let made = h.shape(name).measures;
        near(name, made.volume_mm3, area * (to - from));
        near(name, made.max[0] - made.min[0], width);
        assert!(made.verified, "{name}");
    }

    // A ring of channels is one steel section all round, mitred at the corners.
    let [deep, broad, thin, thick] = channel(&h);
    for (name, edge) in
        [("Floor girder", h.survey.house()), ("Roof girder", h.survey.house()), ("Terrace girder", h.survey.terrace())]
    {
        let ring = |outer: Rect, by: f64| outer.area() - outer.inset(by).area();
        near(name, h.shape(&format!("{name}, web")).measures.volume_mm3, ring(edge, thin) * deep);
        near(
            name,
            h.shape(&format!("{name}, flanges")).measures.volume_mm3,
            ring(edge.inset(thin), broad - thin) * thick,
        );
        assert_eq!(h.part(&format!("{name}, flanges")).def.places.len(), 2, "{name}: below and above");
    }
}
