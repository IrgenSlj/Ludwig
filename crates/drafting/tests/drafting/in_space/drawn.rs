//! What is drawn in 3D lies as high as its first place (2.43, V443): on the top of a solid, on a line that lies there, or where a third
//! number says. From there on it is level, and a place that is higher or lower is taken as it is seen from right above.

use super::lines::{click, with_a_line};
use super::{call, corner, enter, notice, posts, run, sight, stands, tap, typed, wants};
use crate::rig::framed::{commit, framed};
use crate::rig::line::said;
use crate::rig::{Rig, path};
use ludwig_book::edit::Edit;
use ludwig_book::model::{Item, ItemId};
use ludwig_book::section;

/// The things that were drawn after these many, with how high each lies.
fn drawn(r: &Rig, after: usize) -> Vec<(Item, f64)> {
    let on = r.sheet();
    on.live().skip(after).map(|item| (item.clone(), section::height(on, item).unwrap())).collect()
}

fn count(r: &Rig) -> usize {
    r.sheet().live().count()
}

/// Both ends of a drawn line and its height, whole mm.
fn ends((item, high): &(Item, f64)) -> [[i64; 2]; 3] {
    let at = |p: ludwig_book::Point2| [p.x.round() as i64, p.y.round() as i64];
    [at(path(item).start()), at(path(item).end()), [high.round() as i64; 2]]
}

/// A post's top: its corner nearest to the west.
const TOP: [f64; 3] = [2950.0, 0.0, 500.0];

#[test]
fn a_line_begun_on_the_top_of_a_solid_lies_there() {
    let mut r = posts();
    let was = count(&r);
    run(&mut r, "line");
    corner(&mut r, TOP);
    // On its way, and to where the line of sight comes through the plane of the top.
    sight(&mut r, [5000.0, 5000.0, 500.0], false, false);
    let shows = r.pad.space().expect("the line shows on its way").edges;
    assert!(!shows.is_empty() && shows.iter().flatten().all(|p| (p.z - 500.0).abs() < 1e-6), "{shows:?}");
    tap(&mut r, [5000.0, 5000.0, 500.0]);
    // A corner on the ground is taken as it lies under it.
    corner(&mut r, [5000.0, 7000.0, 0.0]);
    tap(&mut r, [9000.0, 7000.0, 500.0]);
    enter(&mut r);
    let lines: Vec<_> = drawn(&r, was).iter().map(ends).collect();
    let high = [500, 500];
    assert_eq!(lines.first(), Some(&[[2950, 0], [5000, 5000], high]), "{}", notice(&mut r));
    assert_eq!(lines.last().map(|l| [l[1], l[2]]), Some([[9000, 7000], high]), "{lines:?}");
    assert!(lines.iter().all(|l| l[2] == high), "{lines:?}");
}

/// Each drawing tool the same: no tool knows of it.
#[test]
fn whatever_is_drawn_from_there_lies_there() {
    for tool in ["polyline", "smooth_curve", "rectangle", "polygon", "circle", "ellipse", "arc", "construction_line"] {
        let mut r = posts();
        let was = count(&r);
        run(&mut r, tool);
        corner(&mut r, TOP);
        for at in [[1000.0, 1000.0], [1500.0, 3000.0], [500.0, 3500.0]] {
            if count(&r) == was {
                tap(&mut r, [at[0], at[1], 500.0]);
            }
        }
        enter(&mut r);
        let heights: Vec<_> = drawn(&r, was).iter().map(|d| d.1).collect();
        assert!(!heights.is_empty() && heights.iter().all(|h| *h == 500.0), "{tool}: {heights:?} {}", notice(&mut r));
    }
}

/// The line of `with_a_line`, 500 up.
fn a_line_up() -> Rig {
    let mut r = with_a_line();
    let id = ItemId(r.sheet().live().last().unwrap().meta.id.clone());
    let sheet = r.pad.active_sheet().clone();
    commit(&mut r, vec![Edit::Lift { sheet, id, high: Some(500.0) }]);
    r.in_3d();
    r
}

#[test]
fn a_line_that_lies_over_the_drawing_is_caught_there() {
    let mut r = a_line_up();
    let was = count(&r);
    run(&mut r, "line");
    // 4 px beside its end, as it is seen; the page knows of no corner there.
    tap(&mut r, [4008.0, 2000.0, 500.0]);
    tap(&mut r, [5000.0, 5000.0, 500.0]);
    enter(&mut r);
    assert_eq!(ends(&drawn(&r, was)[0]), [[4000, 2000], [5000, 5000], [500, 500]], "{}", notice(&mut r));

    // Right over its end as seen from above, on the ground: it is nowhere near.
    let mut r = a_line_up();
    run(&mut r, "line");
    tap(&mut r, [4008.0, 2000.0, 0.0]);
    tap(&mut r, [5000.0, 5000.0, 0.0]);
    enter(&mut r);
    assert_eq!(ends(&drawn(&r, was)[0]), [[4008, 2000], [5000, 5000], [0, 0]], "{}", notice(&mut r));
}

/// Dimension measures lines and takes no corner of a solid: it lies as high as the line it measures.
#[test]
fn a_dimension_lies_as_high_as_what_it_measures() {
    let mut r = a_line_up();
    let (was, line) = (count(&r), ends(&drawn(&r, 0).pop().unwrap()));
    run(&mut r, "dimension");
    for [x, y] in [line[0], line[1], [line[0][0], line[0][1] + 900]] {
        tap(&mut r, [x as f64, y as f64, 500.0]);
    }
    let new = drawn(&r, was);
    assert_eq!(new.iter().map(|d| d.1).collect::<Vec<_>>(), [500.0], "{}", notice(&mut r));
}

#[test]
fn a_third_number_says_how_high_it_begins() {
    for flat in [false, true] {
        let mut r = posts();
        if flat {
            r.in_2d();
        }
        let was = count(&r);
        run(&mut r, "line");
        typed(&mut r, "0,1000,300");
        let why = said(&mut r, "2000,1000,700");
        assert!(why.contains("is level: it lies at 300 mm"), "flat: {flat}, {why}");
        typed(&mut r, "2000,1000");
        typed(&mut r, "@0,500,0");
        enter(&mut r);
        let lines: Vec<_> = drawn(&r, was).iter().map(ends).collect();
        assert_eq!(lines.last().map(|l| [l[1], l[2]]), Some([[2000, 1500], [300, 300]]), "flat: {flat}, {lines:?}");
        assert!(lines.iter().all(|l| l[2] == [300, 300]), "{lines:?}");
        // The next one begins anew.
        run(&mut r, "line");
        typed(&mut r, "0,4000");
        typed(&mut r, "1000,4000");
        enter(&mut r);
        assert_eq!(drawn(&r, was).last().map(|d| d.1), Some(0.0), "flat: {flat}");
    }
}

/// Where two lines cross as seen from above, a click in 3D is on the one that shows there.
#[test]
fn a_command_that_takes_a_line_takes_the_one_that_lies_there() {
    let mut r = a_line_up();
    r.cmd(r#"{"do":"in_view","space":false}"#);
    call(&mut r, "line", r#"{"refs":[[2000,0],[2000,4000]]}"#);
    r.in_3d();
    let was = count(&r);
    run(&mut r, "offset");
    typed(&mut r, "100");
    tap(&mut r, [2000.0, 2000.0, 500.0]);
    tap(&mut r, [2500.0, 2600.0, 500.0]);
    enter(&mut r);
    let made: Vec<_> = drawn(&r, was).iter().map(ends).collect();
    assert_eq!(made, [[[0, 2100], [4000, 2100], [500, 500]]], "{}", notice(&mut r));
}

/// A solid drawn on the top of another: its outline lies there too, so what works on outlines finds it on the solid's own plane.
#[test]
fn a_box_on_a_solid_has_its_outline_there() {
    let mut r = posts();
    let was = count(&r);
    run(&mut r, "box");
    corner(&mut r, TOP);
    tap(&mut r, [1000.0, 1000.0, 500.0]);
    typed(&mut r, "200");
    let made = drawn(&r, was);
    assert_eq!(made.iter().map(|d| d.1).collect::<Vec<_>>(), [500.0], "{}", notice(&mut r));
    let solid = r.pad.book().parts.last().unwrap();
    let foot = solid.def.places.iter().next().unwrap().frame.to_world(ludwig_book::Point2::ORIGIN).unwrap();
    assert_eq!((foot.z, stands(&r).len()), (500.0, 4), "and it stands on the plane of its outline");
}

/// A copy lies as high as what it is of, from whatever place it is taken.
#[test]
fn what_is_made_of_a_line_is_not_lifted_by_the_place_it_is_taken_at() {
    let mut r = with_a_line();
    let was = count(&r);
    click(&mut r, [1000.0, 2000.0, 0.0], None, false);
    run(&mut r, "copy");
    corner(&mut r, TOP);
    corner(&mut r, [2950.0, 1000.0, 500.0]);
    enter(&mut r);
    assert_eq!(drawn(&r, was).iter().map(ends).collect::<Vec<_>>(), [[[0, 3000], [4000, 3000], [0, 0]]]);
}

/// What fills an area finds the one that shows there (2.50): a click inside lines that lie higher is on their plane, not where the line of
/// sight meets the ground behind them.
#[test]
fn an_area_at_a_height_is_found_where_it_shows() {
    for (tool, high) in [("hatch", 0.0), ("hatch", 3000.0), ("boundary", 0.0), ("boundary", 3000.0)] {
        let mut r = posts();
        r.cmd(r#"{"do":"in_view","space":false}"#);
        call(&mut r, "rectangle", r#"{"corners":[[6000,6000],[7000,7000]]}"#);
        let (sheet, id) = (r.sheet().id(), ItemId(r.sheet().live().last().unwrap().meta.id.clone()));
        commit(&mut r, vec![Edit::Lift { sheet, id, high: Some(high) }]);
        r.in_3d();
        let was = count(&r);
        run(&mut r, tool);
        sight(&mut r, [6500.0, 6500.0, high], false, true);
        enter(&mut r);
        let made = drawn(&r, was);
        assert_eq!(made.iter().map(|d| d.1).collect::<Vec<_>>(), [high], "{tool} {high}: {}", notice(&mut r));
    }
}

/// What takes an outline by a click inside it finds the one that shows there as well, and not the one that lies under it on the ground.
#[test]
fn an_outline_at_a_height_is_taken_by_its_inside() {
    for high in [0.0, 3000.0] {
        let mut r = posts();
        r.cmd(r#"{"do":"in_view","space":false}"#);
        call(&mut r, "rectangle", r#"{"corners":[[6000,6000],[7000,7000]]}"#);
        let (sheet, id) = (r.sheet().id(), ItemId(r.sheet().live().last().unwrap().meta.id.clone()));
        commit(&mut r, vec![Edit::Lift { sheet, id: id.clone(), high: Some(high) }]);
        r.in_3d();
        run(&mut r, "extrude");
        sight(&mut r, [6500.0, 6500.0, high], false, true);
        typed(&mut r, "400");
        let part = r.pad.book().parts.last().unwrap();
        assert_eq!(part.def.outline, id, "{high}");
        assert_eq!(part.def.places.iter().next().unwrap().pose.axes().unwrap().0.z, high);
    }
}

/// The same for each of the tools that take one: nothing else is drawn here, so a click that looks on the ground finds none and is refused.
#[test]
fn every_tool_that_takes_an_outline_takes_it_by_its_inside() {
    for tool in ["extrude", "loft", "sweep", "revolve", "roof"] {
        let mut r = framed();
        r.cmd(r#"{"do":"select","sheet":"frame"}"#);
        r.cmd(r#"{"do":"program","program":"ludwig"}"#);
        r.cmd(r#"{"do":"run","id":"select_all"}"#);
        r.cmd(r#"{"do":"run","id":"delete"}"#);
        call(&mut r, "rectangle", r#"{"corners":[[6000,6000],[7000,7000]]}"#);
        let (sheet, id) = (r.sheet().id(), ItemId(r.sheet().live().last().unwrap().meta.id.clone()));
        commit(&mut r, vec![Edit::Lift { sheet, id, high: Some(3000.0) }]);
        r.in_3d();
        run(&mut r, tool);
        let before = wants(&r);
        sight(&mut r, [6500.0, 6500.0, 3000.0], false, true);
        assert_ne!(wants(&r), before, "{tool}: {}", notice(&mut r));
    }
}
