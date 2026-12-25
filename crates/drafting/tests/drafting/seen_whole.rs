//! What is drawn by its profile and leans or lies is seen whole on its figure (OC18d): from the solid, so never out of date.

use crate::rig::Rig;
use crate::rig::framed::{framed, sid};
use ludwig_book::model::{Body, Item, Place, View};
use ludwig_book::pen::Pen;
use ludwig_book::{beside, dxf, json, placed};
use ludwig_math::sorted::sort_by;
use ludwig_sketchbook::Point2;

fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"sheet_state","sheet":"sill","hidden":true}"#);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    r
}

fn call(r: &mut Rig, args: &str) {
    let made = r.pad.call("bar", &json::parse(args).unwrap(), vec![]).unwrap();
    let (base, id) = (made.base, made.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
}

/// What the figure draws beside its own lines.
fn seen(r: &Rig) -> Vec<Item> {
    let book = r.pad.book();
    beside::items(book, book.sheet(&sid("frame")).unwrap())
}

/// The corners of a line drawn round a solid.
fn corners(item: &Item) -> Vec<[f64; 2]> {
    let Body::Path(p) = &item.body else { panic!("a path") };
    assert!(p.path.closed());
    p.path.spans().map(|s| [s.to().x.round() + 0.0, s.to().y.round() + 0.0]).collect()
}

/// The box round one, to a tenth of a mm.
fn boxed(item: &Item) -> [f64; 4] {
    let Body::Path(p) = &item.body else { panic!("a path") };
    let to: Vec<Point2> = p.path.spans().map(|s| s.to()).collect();
    let over = |f: fn(&Point2) -> f64, pick: fn(f64, f64) -> f64| to.iter().map(f).reduce(pick).unwrap();
    [over(|p| p.x, f64::min), over(|p| p.y, f64::min), over(|p| p.x, f64::max), over(|p| p.y, f64::max)]
        .map(|n| (n * 10.0).round() / 10.0)
}

#[test]
fn a_bar_that_lies_or_leans_shows_its_whole_length() {
    let mut r = rig();
    // It lies: as long as it is and as wide as its profile, exactly.
    call(&mut r, r#"{"radius":40,"lines":[[[0,0,500],[4000,0,500]]]}"#);
    let all = seen(&r);
    assert_eq!(all.len(), 1);
    let mut round = corners(&all[0]);
    sort_by(&mut round, |a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    assert_eq!(round, [[0.0, -40.0], [0.0, 40.0], [4000.0, -40.0], [4000.0, 40.0]]);

    // Two that lean are one part in two places, and each is seen.
    call(&mut r, r#"{"radius":30,"lines":[[[2000,300,0],[2600,300,800],[3200,300,0]]]}"#);
    let all = seen(&r);
    assert_eq!(all.len(), 3);
    assert_eq!(boxed(&all[1]), [1976.0, 270.0, 2624.0, 330.0]);
    assert_eq!(boxed(&all[2]), [2576.0, 270.0, 3224.0, 330.0]);

    // It goes with the solid.
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(seen(&r).len(), 1);
}

#[test]
fn what_stands_on_its_drawing_is_not_drawn_twice() {
    let mut r = rig();
    call(&mut r, r#"{"radius":40,"lines":[[[300,200,0],[300,200,3000]]]}"#);
    // Nor is what is no longer than it is wide: its drawing shows it.
    call(&mut r, r#"{"radius":40,"lines":[[[300,200,0],[350,200,50]]]}"#);
    assert_eq!(seen(&r), []);
}

#[test]
fn a_view_on_a_page_and_the_file_show_it_too() {
    let mut r = rig();
    let view = View::whole(sid("frame"), 50.0);
    let told = |r: &Rig| {
        let book = r.pad.book();
        let figure = book.sheet(&sid("frame")).unwrap();
        let parts = placed::parts(book, None, &view, Place::IDENTITY, Pen::default(), None).len();
        let reach = placed::shown(book, figure, &view, Place::IDENTITY).unwrap().max.x;
        (parts, reach, dxf::dxf(book, figure).unwrap().bytes.len())
    };
    let before = told(&r);
    // One circle more is its foot, and one line more all of it.
    call(&mut r, r#"{"radius":40,"lines":[[[0,0,500],[50000,0,500]]]}"#);
    let after = told(&r);
    assert_eq!(after.0, before.0 + 2);
    assert!((after.1 - 1000.0).abs() < 0.1, "{after:?}");
    let foot = {
        let mut r = rig();
        call(&mut r, r#"{"radius":40,"lines":[[[0,0,500],[0,0,50500]]]}"#);
        told(&r).2
    };
    assert!(after.2 > foot + 100, "{after:?} {foot}");
}
