//! Chapter 7, the drawings: a floor plan, the section through both stairs and four elevations on one A1 sheet, drawn from
//! the solids, laid out by one command and issued.

use crate::build::{House, near};
use crate::survey::Rect;
use ludwig_book::hit::Bounds;
use ludwig_book::model::{Body, Sheet};
use ludwig_book::page::{Page, svg::svg};
use ludwig_book::placed;
use ludwig_math::sorted::sort_by;
use serde_json::json;

/// The page a project starts with, and its name once the title block has one.
const PAGE: &str = "Sheet 1";
const SHEET: &str = "Plan, section and elevations";
/// Between the building and the line it is seen from, mm.
const OFF: f64 = 1000.0;
/// As a floor plan is read: windows, doors and the core are cut, mm over the floor.
const CUT: f64 = 1000.0;

/// All that is built, by its outer edges on the plan: from the terrace to the house's east edge, and from the end of the
/// lower stair to the outer faces of the house's north columns.
fn round(h: &House) -> Rect {
    let s = &h.survey;
    let (house, terrace) = (s.house(), s.terrace());
    let stair = |n: &str| s.size(&format!("/scaled/lower_stair/{n}"));
    let steps = s.count("/scaled/lower_stair/treads") as f64;
    let south = terrace.1 - steps * stair("tread_run") - stair("tread_over");
    let north = s.sizes("/derived/house_columns_y")[1] + s.size("/scaled/column/depth") / 2.0;
    Rect(terrace.0, south, house.2, north)
}

pub fn build(h: &mut House) {
    h.open("Column");
    let floor = h.survey.size("/written/house/floor_z");
    h.call("floor_plan", &json!({ "level": floor + CUT, "name": "Floor plan" }));
    let Rect(w, s, e, n) = round(h);
    let (w, s, e, n) = (w - OFF, s - OFF, e + OFF, n + OFF);
    // What lies to the left of the line is seen.
    for (name, from, to) in [
        ("South elevation", (w, s), (e, s)),
        ("North elevation", (e, n), (w, n)),
        ("West elevation", (w, n), (w, s)),
        ("East elevation", (e, s), (e, n)),
    ] {
        h.open("Column");
        h.call("elevation", &json!({ "from": from, "to": to, "name": name }));
    }
    // What only solids are made from is the model's: the project keeps the drawings that one looks at.
    let made = |s: &&Sheet| placed::is_figure(s) && s.head.shows.is_none();
    let outlines: Vec<String> = h.book().sheets.iter().filter(made).map(|s| s.head.name.clone()).collect();
    for name in outlines {
        h.open(&name);
        h.call("sheet", &json!({ "remove": true }));
    }
    h.open(PAGE);
    h.call("edit_paper", &json!({ "format": "A1", "landscape": true, "scale": null }));
    let title = json!({ "project": "Steel house", "title": SHEET, "number": "1" });
    h.call("title_block", &title);
    h.call("lay_out", &json!({}));
}

/// The sheet's views: each one's figure, its scale and the box of what it shows, in the figure's mm and on paper.
fn views(h: &House) -> Vec<(String, f64, Bounds, Bounds)> {
    let of = |item: &ludwig_book::model::Item| {
        let Body::View(view) = &item.body else { panic!("a view") };
        let figure = placed::figure(h.book(), item).expect("its figure");
        let on = placed::shown(h.book(), figure, view, item.place).expect("it shows something");
        let own = ludwig_book::model::View { scale: 1.0, ..view.clone() };
        let own = placed::shown(h.book(), figure, &own, ludwig_book::model::Place::IDENTITY).expect("as before");
        (figure.head.name.clone(), view.scale, own, on)
    };
    placed::views(h.sheet(SHEET)).into_iter().map(of).collect()
}

#[test]
fn the_house_is_drawn_and_issued_on_one_sheet() {
    let h = crate::whole();
    let rows = ["edit_paper", "elevation", "floor_plan", "lay_out", "section", "sheet", "title_block"];
    assert!(rows.iter().all(|r| h.rows().contains(r)), "the commands this chapter proves");
    let all = views(&h);
    let names: Vec<&str> = all.iter().map(|v| v.0.as_str()).collect();
    let four = ["South elevation", "North elevation", "West elevation", "East elevation"];
    assert_eq!(names, [&["Floor plan", "Section through the stairs"][..], &four].concat());

    let listed: Vec<&str> =
        h.book().sheets.iter().filter(|s| placed::listed(s)).map(|s| s.head.name.as_str()).collect();
    assert_eq!(listed.len(), 7, "the six and their page: {listed:?}");

    // The drawings have the survey's sizes, and the sheet has them at one scale.
    let Rect(w, s, e, n) = round(&h);
    // The roof's guard stands out over the house, above the plan's cut. The hoods on the roof are the highest.
    let top = h.survey.boxes("/scaled/services").iter().map(|b| b.1.to).fold(0.0, f64::max);
    let guard = h.survey.size("/scaled/roof_edge/guard/to");
    for (name, scale, own, on) in &all {
        let (wide, high) = (own.max.x - own.min.x, own.max.y - own.min.y);
        assert_eq!(*scale, 100.0, "with its terrace the house is 30 m long: at 1:50 the six are wider than A1");
        near(name, (on.max.x - on.min.x) * scale, wide);
        match &**name {
            "Floor plan" => {
                near("the plan's length", wide, e - w);
                near("its depth", high, n - s);
            }
            "South elevation" | "North elevation" => near(name, wide, e + guard - w),
            "West elevation" | "East elevation" => near(name, wide, n - s),
            _ => {}
        }
        if name != "Floor plan" {
            near(&format!("{name}, its top"), own.max.y, top);
        }
    }
    let page = h.sheet(SHEET).head.rect.expect("a size");
    for (i, (name, .., on)) in all.iter().enumerate() {
        assert!(
            on.min.x > page.min.x && on.max.x < page.max.x && on.min.y > page.min.y && on.max.y < page.max.y,
            "{name}"
        );
        assert!(all[..i].iter().all(|b| !b.3.overlaps(on)), "{name} lies on no other");
    }

    let issued = Page::of(h.book(), h.sheet(SHEET)).expect("a page");
    assert_eq!((issued.size.x, issued.size.y), (841.0, 594.0));
    assert!(issued.left_out.is_empty() && svg(&issued).len() > 10_000);
}

/// How long a change takes to reach all six drawings, printed: `cargo test --release -p ludwig-cli --test house -- --ignored
/// --nocapture a_change_reaches`.
#[test]
#[ignore = "it measures"]
fn a_change_reaches_every_drawing_in() {
    let mut h = crate::whole();
    h.open("Floors");
    let edge = h.sheet("Floors").live().find(|i| matches!(&i.body, Body::Path(p) if p.path.spans().count() == 4));
    let edge = edge.expect("an outline").meta.id.clone();
    let mut took: Vec<f64> = (0..10)
        .map(|n| {
            let by = if n % 2 == 0 { 10 } else { -10 };
            let from = std::time::Instant::now();
            h.call("move_edge", &json!({ "edges": [{ "item": edge, "span": 0 }], "by": by }));
            from.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    sort_by(&mut took, f64::total_cmp);
    println!("a change reaches every drawing in {:.1} ms, the slowest in {:.1} ms", took[5], took[9]);
}
