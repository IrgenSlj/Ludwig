//! The building's grid where it is drawn (A3, V228): on every plan, on what stands square to its lines, in 3D and in the file.

use crate::rig::framed::{commit, framed, sid};
use crate::rig::{Rig, path};
use ludwig_book::cache::Derived;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::grid::shown::{self, LAYER};
use ludwig_book::hit::{Bounds, Shape};
use ludwig_book::model::{Anchor, Body, Item, ItemId, Place, SheetKind, View};
use ludwig_book::placed;
use ludwig_book::{Point2, Point3, beside, dxf, figures, json};
use ludwig_sketchbook::pad::Request;

fn call(r: &mut Rig, row: &str, args: &str) {
    let ask = Request { id: row.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    let id = r.pad.propose(ask).unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
}

/// Two lines across, 6000 apart, and two up, 5000 apart, from the model's zero.
fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    call(&mut r, "grid", r#"{"steps_across":"6000","steps_up":"5000"}"#);
    r
}

fn made(r: &Rig, sheet: &str) -> Vec<Item> {
    beside::items(r.pad.book(), r.pad.book().sheet(&sid(sheet)).unwrap())
}

fn names(items: &[Item]) -> Vec<&str> {
    items.iter().filter_map(|i| if let Body::Note(n) = &i.body { Some(&*n.text) } else { None }).collect()
}

fn boxed(r: &Rig, item: &Item) -> Bounds {
    Shape::of(r.pad.book(), item).bounds().unwrap()
}

#[test]
fn every_plan_shows_the_grid_and_no_sheet_holds_it() {
    let mut r = rig();
    let held = |r: &Rig, id| r.pad.book().sheet(&sid(id)).unwrap().live().count();
    assert_eq!((held(&r, "frame"), held(&r, "sill")), (2, 0), "a grid is no item of a drawing");
    for id in ["frame", "sill"] {
        assert_eq!(names(&made(&r, id)), ["1", "2", "A", "B"], "{id}");
    }
    // Line 2 stands at 6000 and runs past A and B.
    let items = made(&r, "sill");
    let line = boxed(&r, &items[3]);
    assert!((line.min.x - 6000.0).abs() < 50.0 && (line.max.x - 6000.0).abs() < 50.0, "{line:?}");
    assert!(line.min.y < 0.0 && line.max.y > 5000.0, "{line:?}");
    let pages = r.pad.book().sheets.iter().filter(|s| !placed::is_figure(s));
    assert!(pages.flat_map(|s| beside::items(r.pad.book(), s)).count() == 0, "a page shows it through its views");
    r.cmd(r#"{"do":"undo"}"#);
    assert!(made(&r, "sill").is_empty());
}

/// A screen draws the names itself, at one size (DS6): it has the lines alone, and is told where each ends.
#[test]
fn a_screen_has_the_lines_alone_and_is_told_where_the_names_stand() {
    let mut r = rig();
    call(&mut r, "grid", r#"{"grid_line":"2","held":true}"#);
    let ends = |r: &Rig, id| shown::ends(r.pad.book(), r.pad.book().sheet(&sid(id)).unwrap());
    let items = beside::on_screen(r.pad.book(), r.pad.book().sheet(&sid("sill")).unwrap());
    assert_eq!((items.len(), names(&items).len()), (4, 0));
    let all = ends(&r, "sill");
    let said: Vec<_> = all.iter().map(|e| (&*e.line.name, e.line.held)).collect();
    assert_eq!(said, [("1", false), ("2", true), ("A", false), ("B", false)]);
    // Each ends where the line is drawn to: 2 over B, A to the left of 1.
    let line = boxed(&r, &items[1]);
    assert!(
        (all[1].to.y - line.max.y).abs() < 20.0 && (all[1].from.y - line.min.y).abs() < 20.0,
        "{line:?} {:?}",
        all[1].to
    );
    assert!(all[1].to.y > 5000.0 && all[2].to.x < 0.0);
    call(&mut r, "layer", r#"{"layer":"Grid","hidden":true}"#);
    assert!(ends(&r, "sill").is_empty());
}

#[test]
fn a_turned_grid_stands_turned_with_its_names_upright() {
    let mut r = rig();
    call(&mut r, "grid", r#"{"turned":90,"corner":[100,200]}"#);
    let items = made(&r, "sill");
    // Line 2 lies along x now, 6000 above the corner.
    let line = boxed(&r, &items[3]);
    assert!((line.min.y - 6200.0).abs() < 50.0 && (line.max.y - 6200.0).abs() < 50.0, "{line:?}");
    assert!(items.iter().all(|i| i.place == Place::IDENTITY));
}

#[test]
fn it_is_hidden_with_its_one_layer() {
    let mut r = rig();
    let layers = |r: &Rig| r.pad.book().live_layers().filter(|l| l.def.name == LAYER).count();
    assert_eq!(layers(&r), 1);
    call(&mut r, "grid", r#"{"steps_across":"7000"}"#);
    assert_eq!(layers(&r), 1);
    let seen = |r: &Rig| {
        let shows = |i: &Item| !Derived::of(r.pad.book(), i).parts.is_empty();
        (made(r, "sill").iter().filter(|i| shows(i)).count(), figures::loose(r.pad.book()).is_empty())
    };
    assert_eq!(seen(&r).0, 12);
    call(&mut r, "layer", r#"{"layer":"Grid","hidden":true}"#);
    assert_eq!(seen(&r).0, 0);
}

#[test]
fn what_stands_shows_the_lines_square_to_it_over_what_it_draws() {
    let mut r = rig();
    let front = Frame::Plane {
        origin: Point3::new(1000.0, 0.0, 0.0),
        u: ludwig_book::Vec3::new(1.0, 0.0, 0.0),
        v: ludwig_book::Vec3::new(0.0, 0.0, 1.0),
    };
    let anchor = Anchor::View { view: "front".into(), frame: front };
    commit(&mut r, vec![Edit::AddSheet { id: sid("front"), name: "Front".into(), kind: SheetKind::Paper, anchor }]);
    assert!(made(&r, "front").is_empty(), "nothing tells how high the lines are");
    r.cmd(r#"{"do":"select","sheet":"front"}"#);
    call(&mut r, "circle", r#"{"center":[2000,1500],"radius":1500}"#);
    let items = made(&r, "front");
    assert_eq!(names(&items), ["1", "2"]);
    let line = boxed(&r, &items[3]);
    assert!((line.min.x - 5000.0).abs() < 50.0, "seen from 1000 on: {line:?}");
    assert!(line.min.y < 0.0 && line.max.y > 3000.0, "{line:?}");
}

#[test]
fn a_view_on_a_page_shows_it_as_large_as_paper_wants_at_every_scale() {
    let r = rig();
    let book = r.pad.book();
    let sill = book.sheet(&sid("sill")).unwrap();
    for n in [50.0, 100.0] {
        let b = placed::shown(book, sill, &View::whole(sid("sill"), n), Place::IDENTITY).unwrap();
        // The steps at the scale, and the ends and circles round them: the same mm at each.
        let over = [b.max.x - b.min.x - 6000.0 / n, b.max.y - b.min.y - 5000.0 / n];
        assert!(over.iter().all(|o| (*o - over[0]).abs() < 1e-6 && (15.0..30.0).contains(o)), "1:{n}: {over:?}");
    }
}

#[test]
fn space_shows_it_once_and_the_file_has_it() {
    let r = rig();
    let book = r.pad.book();
    // The ends of line 2 before A, on the ground.
    let near = |p: &Point3| (p.x - 6000.0).abs() < 1e-3 && (p.y + 500.0).abs() < 1.0 && p.z == 0.0;
    let count = |all: &[figures::Piece3]| all.iter().filter(|p| p.ends.iter().any(near)).count();
    assert!(count(&figures::loose(book)) > 0);
    assert_eq!(count(&figures::loose(book)), count(&figures::pieces(book)), "once, not on each plan");
    let file = dxf::dxf(book, book.sheet(&sid("sill")).unwrap()).unwrap();
    let text = String::from_utf8(file.bytes).unwrap();
    assert!(text.contains("\nGrid\r\n") || text.contains("\nGrid\n"), "its layer is in the file");
}

#[test]
fn a_view_is_drawn_anew_when_the_grid_or_its_layer_changes() {
    let mut r = rig();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Sheet 1"}"#);
    let page = r.pad.active_sheet().clone();
    let view = Body::View(View::whole(sid("sill"), 50.0));
    let pen = r.pad.style().pen;
    let id = ItemId("view".into());
    commit(&mut r, vec![Edit::Add { sheet: page.clone(), id: id.clone(), pen, layer: None, body: view }]);
    let state = |r: &Rig| {
        let book = r.pad.book();
        let item = book.sheet(&page).unwrap().item(&id).unwrap();
        (placed::seen(book, Default::default(), item), Derived::of(book, item).parts.len())
    };
    let first = state(&r);
    assert!(first.1 >= 12, "an empty plan shows the grid alone: {first:?}");
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    call(&mut r, "grid", r#"{"grid_line":"C","row":"up","stands":9000}"#);
    let more = state(&r);
    assert!(more.0 != first.0 && more.1 >= first.1 + 3, "{more:?}");
    call(&mut r, "layer", r#"{"layer":"Grid","weight":35}"#);
    assert_ne!(state(&r).0, more.0);
    let file = dxf::dxf(r.pad.book(), r.pad.book().sheet(&page).unwrap()).unwrap();
    assert_eq!(String::from_utf8(file.bytes).unwrap().matches("CIRCLE").count(), 5, "the page's file has it too");
}

#[test]
fn a_name_is_in_the_middle_of_its_circle_and_a_long_one_fits() {
    let mut r = rig();
    call(&mut r, "grid", r#"{"grid_line":"2","rename":"North 12"}"#);
    let items = made(&r, "sill");
    for (n, name) in [(1, 2), (4, 5), (7, 8), (10, 11)] {
        let round = boxed(&r, &items[n]);
        let all: Vec<_> = Derived::of(r.pad.book(), &items[name]).parts.iter().flat_map(|p| p.points()).collect();
        let text = Bounds::of(all).unwrap();
        let off = text.min.lerp(text.max, 0.5) - round.min.lerp(round.max, 0.5);
        // What the strokes do not reach of a glyph's cell: under a third of a mm on paper.
        assert!(off.length() < 0.35 * 50.0, "{n}: {off:?}");
        assert!(text.min.x > round.min.x && text.max.x < round.max.x, "{n}: {text:?} in {round:?}");
    }
}

/// Draws a line on the empty plan by two clicks, each some px off its place, and says where it runs.
fn line(r: &mut Rig, ends: [[f64; 2]; 2]) -> [[f64; 2]; 2] {
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    r.cmd(r#"{"do":"run","id":"line"}"#);
    for [x, y] in ends {
        r.pick(Point2::new(x, y));
    }
    r.cmd(r#"{"do":"finish"}"#);
    let sheet = r.pad.book().sheet(&sid("sill")).unwrap();
    let curve = path(sheet.live().last().unwrap()).curves()[0];
    [curve.at(0.0), curve.at(1.0)].map(|p| [p.x, p.y])
}

#[test]
fn a_click_lands_on_a_crossing_and_on_a_line_of_the_grid() {
    let mut r = rig();
    call(&mut r, "grid", r#"{"steps_across":"400","steps_up":"300"}"#);
    assert_eq!(line(&mut r, [[0.0, 0.0], [400.0, 300.0]]), [[0.0, 0.0], [400.0, 300.0]]);
    // On a line: its own x to the bit, the other as clicked.
    let [_, on] = line(&mut r, [[0.0, 0.0], [400.0, 130.0]]);
    assert!(on[0] == 400.0 && (on[1] - 130.0).abs() < 60.0, "{on:?}");
    // Past the ends of what is drawn there is nothing.
    let [_, past] = line(&mut r, [[0.0, 0.0], [400.0, 3000.0]]);
    assert!(past[0] != 400.0, "{past:?}");
    let mut r = rig();
    call(&mut r, "grid", r#"{"steps_across":"400","steps_up":"300"}"#);
    call(&mut r, "layer", r#"{"layer":"Grid","hidden":true}"#);
    let [_, hidden] = line(&mut r, [[10.0, 200.0], [400.0, 130.0]]);
    assert!(hidden[0] != 400.0, "what is hidden takes no click: {hidden:?}");
}

#[test]
fn a_dimension_on_a_page_reads_from_one_line_of_the_grid_to_the_next() {
    let mut r = rig();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Sheet 1"}"#);
    let page = r.pad.active_sheet().clone();
    let view = View::whole(sid("sill"), 100.0);
    let place = Place::translate(ludwig_book::Vec2::new(100.0, 100.0));
    let pen = r.pad.style().pen;
    let id = ItemId("view".into());
    commit(
        &mut r,
        vec![
            Edit::Add { sheet: page.clone(), id: id.clone(), pen, layer: None, body: Body::View(view) },
            Edit::Place { sheet: page.clone(), id, place },
        ],
    );
    r.cmd(r#"{"do":"run","id":"dimension"}"#);
    // Lines 1 and 2 where A crosses them, 60 mm apart on paper, then where the dimension stands.
    for [x, y] in [[100.0, 100.0], [160.0, 100.0], [130.0, 80.0]] {
        r.pick(Point2::new(x, y));
    }
    let sheet = r.pad.book().sheet(&page).unwrap();
    let said = sheet.live().find_map(|i| if let Body::Dimension(d) = &i.body { Some(d.text.clone()) } else { None });
    assert_eq!(said.as_deref(), Some("6000"));
}
