//! Views laid out on a page (PLAN G1): every drawing of a building on one sheet, at one scale, clear of each other and of the
//! title block. The building has the size of a long pavilion on a terrace.

use crate::rig::Rig;
use crate::rig::framed::{commit, sid};
use crate::rig::line::ludwig;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::hit::Bounds;
use ludwig_book::json;
use ludwig_book::model::{Body, Item, ItemId, Path};
use ludwig_book::placed::{self, Seen};
use ludwig_book::section::{self, Shows};
use ludwig_book::view_title;
use ludwig_book::{Point2, Point3, Vec3, title};
use ludwig_drafting::refs::TOL;
use ludwig_ops::modes::Mode;
use ludwig_plane::path::{Path as PlanePath, Span};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

/// A drawing of the building, called and shown as `seen`, with a box in its own mm. One that stands upright has its x axis
/// `low` mm over the ground.
fn drawing(name: &str, seen: Seen, low: f64, [x0, y0, x1, y1]: [f64; 4]) -> [Edit; 2] {
    let frame = match seen {
        Seen::Plan => Frame::plan(Point3::new(0.0, 0.0, 1000.0)),
        _ => Frame::Plane {
            origin: Point3::new(0.0, 0.0, low),
            u: Vec3::new(1.0, 0.0, 0.0),
            v: Vec3::new(0.0, 0.0, 1.0),
        },
    };
    let spans = [p(x1, y0), p(x1, y1), p(x0, y1), p(x0, y0)].map(|to| Span::Line { to });
    let path = Body::Path(Path::new(PlanePath::new(p(x0, y0), &spans, TOL).unwrap(), 1.0));
    let (sheet, id) = (sid(name), ItemId("box".into()));
    [
        Edit::AddView { id: sheet.clone(), name: name.into(), frame, shows: Shows::new(seen) },
        Edit::Add { sheet, id, pen: Default::default(), layer: None, body: path },
    ]
}

const LONG: [f64; 4] = [0.0, 0.0, 23_600.0, 4_900.0];
const SHORT: [f64; 4] = [0.0, 0.0, 15_500.0, 4_900.0];

/// The house's plan, a section and four elevations, made in another order than they are laid out, and an A1 page with a
/// title block.
fn house() -> Rig {
    let mut r = ludwig(Mode::Design);
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"House"}"#);
    let mut edits = Vec::new();
    for (name, seen, shape) in [
        ("South", Seen::Elevation, LONG),
        ("West", Seen::Elevation, SHORT),
        ("Section", Seen::Section, SHORT),
        ("North", Seen::Elevation, LONG),
        ("Plan", Seen::Plan, [0.0, 0.0, 23_600.0, 15_500.0]),
        ("East", Seen::Elevation, SHORT),
    ] {
        edits.extend(drawing(name, seen, 0.0, shape));
    }
    commit(&mut r, edits);
    run(&mut r, "edit_paper", r#"{"format":"A1","landscape":true,"scale":null}"#).unwrap();
    run(&mut r, "title_block", r#"{"project":"House"}"#).unwrap();
    r
}

fn run(r: &mut Rig, row: &str, args: &str) -> Result<String, String> {
    let made = r.pad.call(row, &json::parse(args).unwrap(), vec![]).map_err(|e| e.to_string())?;
    let (base, id, said) = (made.base, made.id.clone(), made.notes.join("; "));
    r.pad.commit_proposal(base, &id).map(|_| said).map_err(|e| e.to_string())
}

fn views(r: &Rig) -> Vec<Item> {
    placed::views(r.sheet()).into_iter().cloned().collect()
}

/// Each view's figure, its scale, and what it takes up on the page without its title.
fn laid(r: &Rig) -> Vec<(String, f64, Bounds)> {
    let of = |item: &Item| {
        let (book, Body::View(view)) = (r.pad.book(), &item.body) else { panic!("a view") };
        let figure = placed::figure(book, item).unwrap();
        (figure.head.name.clone(), view.scale, placed::shown(book, figure, view, item.place).unwrap())
    };
    views(r).iter().map(of).collect()
}

fn find<'a>(all: &'a [(String, f64, Bounds)], name: &str) -> &'a Bounds {
    &all.iter().find(|v| v.0 == name).unwrap().2
}

/// They lie on the page inside its margin, titles and all, and nothing lies on another or on the title block.
fn clear(r: &Rig) {
    let book = r.pad.book();
    let strip = title::items(book, r.sheet());
    let strip = Bounds::of(
        strip.iter().filter_map(|i| ludwig_book::hit::Shape::of(book, i).bounds()).flat_map(|b| [b.min, b.max]),
    );
    let page = r.sheet().head.rect.unwrap();
    let mut boxes: Vec<Bounds> = strip.into_iter().collect();
    for (name, scale, b) in laid(r) {
        let title = view_title::size(&name, scale);
        let all = Bounds {
            min: b.min - ludwig_book::Vec2::new(0.0, title.y),
            max: p(b.max.x.max(b.min.x + title.x), b.max.y),
        };
        let inside = all.min.x >= page.min.x + 9.99 && all.min.y >= page.min.y + 9.99;
        assert!(inside && all.max.x <= page.max.x - 9.99 && all.max.y <= page.max.y - 9.99, "{name}: {all:?}");
        assert!(boxes.iter().all(|b| !b.overlaps(&all)), "{name}: {all:?} on one of {boxes:?}");
        boxes.push(all);
    }
}

#[test]
fn the_drawings_of_a_building_fill_one_page_at_the_largest_scale() {
    let mut r = house();
    let said = run(&mut r, "lay_out", "{}").unwrap();
    assert!(said.contains("6 views at 1:50"), "{said}");
    let all = laid(&r);
    let names: Vec<&str> = all.iter().map(|v| &*v.0).collect();
    assert_eq!(names, ["Plan", "Section", "South", "West", "North", "East"], "plans, then sections, then elevations");
    assert!(all.iter().all(|v| v.1 == 50.0));
    clear(&r);
    // The long elevations stand under the plan, in line with it; the first short drawings stand one over the other beside it.
    let at = |name: &str| find(&all, name);
    let (plan, south) = (at("Plan"), at("South"));
    assert!((plan.min.x - south.min.x).abs() < 1e-9 && (plan.min.x - at("North").min.x).abs() < 1e-9);
    assert!(plan.min.y > south.max.y && south.min.y > at("North").max.y);
    let (section, west) = (at("Section"), at("West"));
    assert!(section.min.y > west.max.y && (section.min.x - west.min.x).abs() < 1e-9 && section.min.x > plan.max.x);
    assert!((section.max.y - plan.max.y).abs() < 1e-9 && (west.min.y - plan.min.y).abs() < 1e-9, "as high as the plan");
    assert!((at("East").min.y - south.min.y).abs() < 1e-9 && at("East").min.x > south.max.x, "on one ground");
    assert!(views(&r).iter().all(|i| matches!(&i.body, Body::View(v) if v.titled)));

    // Again it moves the same views; one undo takes the whole step back.
    let ids = |r: &Rig| views(r).iter().map(|i| i.meta.id.clone()).collect::<Vec<_>>();
    let first = ids(&r);
    let said = run(&mut r, "lay_out", r#"{"scale":100}"#).unwrap();
    assert!(said.contains("6 views at 1:100") && ids(&r) == first, "{said}");
    clear(&r);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(laid(&r).iter().map(|v| v.1).collect::<Vec<_>>(), [50.0; 6]);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(views(&r), []);
}

#[test]
fn what_does_not_fit_takes_the_next_scale_or_is_refused_by_name() {
    let mut r = house();
    commit(&mut r, drawing("Long section", Seen::Section, 0.0, LONG).into());
    let said = run(&mut r, "lay_out", r#"{"scale":50}"#).unwrap_err();
    assert!(said.contains("1:100"), "the scale that fits is named: {said}");
    assert!(run(&mut r, "lay_out", "{}").unwrap().contains("7 views at 1:100"));
    clear(&r);
    r.cmd(r#"{"do":"undo"}"#);

    let said = run(&mut r, "lay_out", r#"{"figures":["South","Plan"]}"#).unwrap();
    assert!(said.contains("2 views at 1:50"), "{said}");
    assert_eq!(laid(&r).iter().map(|v| &*v.0).collect::<Vec<_>>(), ["South", "Plan"], "in the order asked for");
    clear(&r);
    assert!(run(&mut r, "lay_out", r#"{"figures":["Attic"]}"#).unwrap_err().contains("Attic is not a figure"));
    assert!(run(&mut r, "lay_out", r#"{"scale":0}"#).unwrap_err().contains("above zero"));
}

/// Side by side, elevations stand on one ground, whatever their lowest lines are.
#[test]
fn drawings_beside_each_other_have_the_ground_at_one_height() {
    let mut r = ludwig(Mode::Design);
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Fronts"}"#);
    let mut edits = Vec::new();
    // The first is measured from the ground, the second from a floor 1.6 m over it, with a foundation.
    edits.extend(drawing("Front", Seen::Elevation, 0.0, [0.0, 0.0, 5_000.0, 4_000.0]));
    edits.extend(drawing("Side", Seen::Elevation, 1_600.0, [0.0, -2_600.0, 4_000.0, 2_400.0]));
    commit(&mut r, edits);
    run(&mut r, "edit_paper", r#"{"format":"A3","landscape":true,"scale":null}"#).unwrap();
    run(&mut r, "lay_out", "{}").unwrap();
    clear(&r);
    let all = laid(&r);
    let n = all[0].1;
    let ground = [find(&all, "Front").min.y, find(&all, "Side").min.y + 1_000.0 / n];
    assert!((ground[0] - ground[1]).abs() < 1e-9 && find(&all, "Front").max.x < find(&all, "Side").min.x, "{all:?}");
}

#[test]
fn by_hand_the_page_s_settings_lay_them_out_and_without_a_view_it_says_so() {
    let mut r = house();
    let page = r.pad.active_sheet().0.clone();
    r.cmd(&format!(r#"{{"do":"row","id":"lay_out","sheet":"{page}","args":{{}}}}"#));
    assert_eq!(laid(&r).len(), 6);
    clear(&r);
    let mut r = ludwig(Mode::Design);
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Empty"}"#);
    assert!(run(&mut r, "lay_out", "{}").unwrap_err().contains("no section, elevation or floor plan"));
}

/// Views are listed, and laid out, in the order they were made; under the drawings, so a book opens on none of them.
#[test]
fn views_stand_in_the_order_they_were_made() {
    let mut r = ludwig(Mode::Design);
    let last = r.pad.book().sheets.last().unwrap().id();
    for name in ["South", "North", "East"] {
        run(&mut r, "elevation", &format!(r#"{{"from":[0,-1000],"to":[2000,-1000],"name":"{name}"}}"#)).unwrap();
    }
    let names: Vec<&str> = section::views(r.pad.book()).map(|(s, ..)| &*s.head.name).collect();
    assert_eq!(names, ["South", "North", "East"]);
    assert_eq!(r.pad.book().sheets.last().unwrap().id(), last);
}
