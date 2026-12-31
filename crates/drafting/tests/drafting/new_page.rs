//! A new page of Ludwig's: cut to a size from the start (V114d), with its corners in what a program reads (V114e), and
//! lettered in the heights of drawing practice (V103).

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::inspect;
use ludwig_book::json;
use ludwig_book::model::{Body, CAPITAL, Item};
use ludwig_book::page::Page;
use ludwig_book::paper::LETTERING;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;

fn ludwig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r
}

fn paper(r: &mut Rig, name: &str) -> (String, &'static str, bool) {
    r.cmd(&format!(r#"{{"do":"new_sheet","kind":"paper","name":"{name}"}}"#));
    size(r)
}

fn size(r: &Rig) -> (String, &'static str, bool) {
    let chrome = r.pad.chrome();
    let sheet = chrome.sheets.into_iter().find(|s| s.id == chrome.sheet).unwrap();
    (sheet.id, sheet.format, sheet.landscape)
}

#[test]
fn a_new_page_is_a3_lying_until_another_size_is_chosen() {
    let mut r = ludwig();
    let (one, format, lies) = paper(&mut r, "One");
    assert_eq!((format, lies), ("A3", true));
    assert!(Page::of(r.pad.book(), r.sheet()).is_ok(), "it can be issued at once");
    r.cmd(&format!(r#"{{"do":"look","sheet":"{one}","format":"A4","landscape":false}}"#));
    let (two, format, lies) = paper(&mut r, "Two");
    assert_eq!((format, lies), ("A4", false), "as the last page was given");
    // A figure has no size of its own, so changing its stock says nothing of a page's.
    r.cmd(r#"{"do":"look","sheet":"frame","paper":"satin"}"#);
    assert_eq!(paper(&mut r, "Three").1, "A4");
    // One told to be endless is; the next has a size again.
    r.cmd(&format!(r#"{{"do":"look","sheet":"{two}","format":"endless"}}"#));
    r.cmd(&format!(r#"{{"do":"select","sheet":"{two}"}}"#));
    assert_eq!(size(&r).1, "endless");
    assert_eq!(paper(&mut r, "Four").1, "A3");
    r.cmd(r#"{"do":"new_sheet","kind":"trace","name":"Trace"}"#);
    assert_eq!(size(&r).1, "custom", "a sketch is as large as what one sees");
}

#[test]
fn a_program_reads_a_pages_corners_and_none_of_a_figure() {
    let mut r = ludwig();
    r.cmd(r#"{"do":"pan_view","dx":130,"dy":-70}"#);
    let (page, ..) = paper(&mut r, "One");
    let rect = r.sheet().head.rect.unwrap();
    let said = |id: &str| json::to_string(&inspect::sheet(r.pad.book(), id).unwrap());
    let [x0, y0, x1, y1] = <[f64; 4]>::from(rect).map(|x| json::to_string(&x));
    assert!(said(&page).contains(&format!(r#""paper":[{x0},{y0},{x1},{y1}]"#)), "{}", said(&page));
    assert!(!said("frame").contains("paper"), "{}", said("frame"));
}

/// Whether all of the page worked on is in the window.
fn whole(r: &Rig) -> bool {
    let (rect, view) = (r.sheet().head.rect.unwrap(), r.pad.viewport());
    let room = (view.at - Point2::ORIGIN) * 2.0;
    [rect.min, rect.max]
        .map(|p| view.to_screen(p))
        .iter()
        .all(|p| (0.0..=room.x).contains(&p.x) && (0.0..=room.y).contains(&p.y))
}

fn select(r: &mut Rig, sheet: &str) {
    r.cmd(&format!(r#"{{"do":"select","sheet":"{sheet}"}}"#));
}

#[test]
fn a_new_page_starts_at_nought_and_is_shown_whole() {
    let mut r = ludwig();
    r.cmd(r#"{"do":"pan_view","dx":13000,"dy":-7000}"#);
    let (one, ..) = paper(&mut r, "One");
    let lies = |r: &Rig| <[f64; 4]>::from(r.sheet().head.rect.unwrap());
    assert_eq!((lies(&r), whole(&r)), ([0.0, 0.0, 420.0, 297.0], true));
    // So does the next, made from close up on the first one.
    r.cmd(r#"{"do":"zoom","k":8}"#);
    r.cmd(r#"{"do":"pan_view","dx":300,"dy":200}"#);
    let near = *r.pad.viewport();
    assert!(!whole(&r));
    paper(&mut r, "Two");
    assert_eq!((lies(&r), whole(&r)), ([0.0, 0.0, 420.0, 297.0], true));
    // Another size keeps the corner.
    let two = r.sheet().head.meta.id.clone();
    r.cmd(&format!(r#"{{"do":"look","sheet":"{two}","format":"A4","landscape":false}}"#));
    assert_eq!(lies(&r), [0.0, 0.0, 210.0, 297.0]);
    // Each page is seen again as it was left.
    select(&mut r, &one);
    assert_eq!(*r.pad.viewport(), near);
}

#[test]
fn the_pages_of_a_set_lie_on_no_other() {
    let mut r = ludwig();
    let shown = |r: &Rig| r.pad.book().shown(r.pad.active_sheet()).map(|s| s.head.name.clone()).collect::<Vec<_>>();
    let (one, ..) = paper(&mut r, "One");
    let (two, ..) = paper(&mut r, "Two");
    assert_eq!(shown(&r), ["Two"]);
    // The lower one is drawn on, and a trace over it stays with it.
    select(&mut r, &one);
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    r.pick(Point2::new(20.0, 20.0));
    r.pick(Point2::new(90.0, 20.0));
    assert_eq!((r.sheet().live().count(), shown(&r)), (1, vec!["One".to_owned()]), "{:?}", r.pad.chrome().notice);
    r.cmd(r#"{"do":"new_sheet","kind":"trace","name":"Over one"}"#);
    let trace = r.sheet().head.meta.id.clone();
    assert_eq!(shown(&r), ["One", "Over one"]);
    select(&mut r, &two);
    assert_eq!(shown(&r), ["Two"]);
    select(&mut r, &one);
    assert_eq!(shown(&r), ["One", "Over one"]);
    // Hidden, a page still parts what lies over it from the page below.
    r.cmd(&format!(r#"{{"do":"sheet_state","sheet":"{one}","hidden":true}}"#));
    select(&mut r, &trace);
    assert_eq!(shown(&r), ["Over one"]);
    select(&mut r, &two);
    assert_eq!(shown(&r), ["Two"]);
}

/// Capital heights of what is typed or measured by hand, at the zoom `k` times this one.
fn heights(r: &mut Rig, k: f64) -> [f64; 2] {
    r.cmd(&format!(r#"{{"do":"zoom","k":{k:?}}}"#));
    r.cmd(r#"{"do":"pick","tool":"text"}"#);
    let at = |r: &Rig, x: f64, y: f64| r.pad.viewport().to_sheet(Point2::new(x, y));
    let p = at(r, 100.0, 100.0);
    r.pick(p);
    r.cmd(r#"{"do":"text","text":"Oak"}"#);
    r.cmd(r#"{"do":"finish"}"#);
    r.cmd(r#"{"do":"pick","tool":"dimension"}"#);
    for (x, y) in [(200.0, 300.0), (400.0, 300.0), (300.0, 250.0)] {
        let p = at(r, x, y);
        r.pick(p);
    }
    r.cmd(r#"{"do":"finish"}"#);
    let mut em = [0.0; 2];
    for item in r.sheet().live() {
        match &item.body {
            Body::Note(n) => em[0] = n.em * CAPITAL,
            Body::Dimension(d) => em[1] = d.em * CAPITAL,
            _ => {}
        }
    }
    em
}

#[test]
fn lettering_set_by_hand_on_a_page_has_a_standard_height() {
    let mut r = ludwig();
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    paper(&mut r, "One");
    r.cmd(r#"{"do":"zoom","k":0.4}"#);
    let mut seen = Vec::new();
    for size in [0.5, 1.0, 1.0, 1.5, 2.0, 3.0] {
        r.cmd(&format!(r#"{{"do":"style","size":{size:?}}}"#));
        let [label, number] = heights(&mut r, 1.3);
        let nearest = LETTERING.into_iter().find(|h| (h - label).abs() < 1e-9);
        assert!(nearest.is_some() && (label - number).abs() < 1e-9, "{label} {number}");
        seen.extend(nearest.filter(|h| !seen.contains(h)));
    }
    assert!(seen.len() >= 4, "it follows the pen's size: {seen:?}");
    // On a figure it is one of the same heights at the figure's scale, in model mm.
    r.cmd(r#"{"do":"style","size":1.0}"#);
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    let [_, number] = heights(&mut r, 1.0);
    assert!((number - 3.5 * 50.0).abs() < 1e-9, "{number}");
}

/// Edit paper on a page of a set: the page starts at 0, 0 however it is dragged, and on the screen nothing jumps.
#[test]
fn a_page_cut_by_hand_still_starts_at_nought() {
    let mut r = ludwig();
    paper(&mut r, "One");
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    r.pick(Point2::new(100.0, 100.0));
    r.pick(Point2::new(200.0, 100.0));
    let ends = |r: &Rig| match &r.drawn()[..] {
        [Item { body: Body::Path(p), place, .. }] => {
            [p.path.start(), p.path.spans().next().unwrap().to()].map(|p| r.pad.viewport().to_screen(place.apply(p)))
        }
        other => panic!("{other:?}"),
    };
    let was = ends(&r);
    r.cmd(r#"{"do":"pick","tool":"edit_paper"}"#);
    let px = |r: &Rig, x: f64, y: f64| r.pad.viewport().to_screen(Point2::new(x, y));
    let drag = |r: &mut Rig, from: Point2, to: Point2| {
        r.ev(Phase::Down, from);
        r.ev(Phase::Move, from.lerp(to, 0.5));
        r.ev(Phase::Move, to);
        r.ev(Phase::Up, to);
    };
    let (from, to) = (px(&r, 0.0, 150.0), px(&r, 60.0, 150.0));
    drag(&mut r, from, to);
    let rect = r.sheet().head.rect.unwrap();
    assert!(rect.min == Point2::ORIGIN && (rect.max.x - 360.0).abs() < 1e-6 && rect.max.y == 297.0, "{rect:?}");
    let now = ends(&r);
    assert!(was.iter().zip(&now).all(|(a, b)| a.distance(*b) < 1e-6), "{was:?} {now:?}");
    // Moved whole it stays, as there is nothing it lies beside.
    let before = r.pad.book().clone();
    let (from, to) = (px(&r, 180.0, 250.0), px(&r, 220.0, 200.0));
    drag(&mut r, from, to);
    assert_eq!(r.pad.book(), &before);
}

/// A program's new page, proposed and taken.
fn page(r: &mut Rig, args: &str) -> Result<(), String> {
    let made = r.pad.call("new_sheet", &json::parse(args).unwrap(), vec![]).map_err(|e| e.to_string())?;
    assert!(made.summary("new_sheet", "it").contains("makes the drawing"), "{}", made.summary("new_sheet", "it"));
    let id = made.id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).map(|_| ()).map_err(|e| e.to_string())
}

/// New sheet and New figure typed by name do what their keys in the sheets do (B1), and a program's new page is the hand's.
#[test]
fn a_page_is_made_by_its_name_and_by_a_call() {
    let mut r = ludwig();
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    r.cmd(r#"{"do":"line","open":true}"#);
    let named = |r: &Rig| r.sheet().head.name.clone();
    for (typed, name) in [("new sheet", "Paper 2"), ("ns", "Paper 3"), ("new figure", "Drawing 3")] {
        r.cmd(&format!(r#"{{"do":"typed","text":"{typed}"}}"#));
        assert_eq!(named(&r), name);
    }
    r.cmd(r#"{"do":"undo"}"#);
    let sheet = |r: &Rig, name: &str| r.pad.book().sheets.iter().find(|s| s.head.name == name).unwrap().head.clone();
    let open = r.pad.active_sheet().clone();
    page(&mut r, r#"{"name":"Plans"}"#).unwrap();
    assert_eq!(r.pad.active_sheet(), &open, "a program's page does not turn the person's");
    let (hand, call) = (sheet(&r, "Paper 3"), sheet(&r, "Plans"));
    assert_eq!((hand.rect, hand.paper, hand.print, hand.edge), (call.rect, call.paper, call.print, call.edge));
    page(&mut r, r#"{"name":"Tall","format":"A4","landscape":false}"#).unwrap();
    assert_eq!(<[f64; 4]>::from(sheet(&r, "Tall").rect.unwrap()), [0.0, 0.0, 210.0, 297.0]);
    assert!(page(&mut r, r#"{"name":"Odd","format":"A9"}"#).unwrap_err().contains("A9"));
    assert!(page(&mut r, r#"{"name":" "}"#).is_err());
}

/// In 3D the page turns the solids: the line asks for the degrees, as a space ends the name, and hands them over.
#[test]
fn orbit_asks_for_its_degrees_in_3d() {
    let mut r = ludwig();
    r.cmd(r#"{"do":"mode","mode":"3d"}"#);
    r.cmd(r#"{"do":"line","open":true}"#);
    let mut typed = |text: &str| {
        r.cmd(&format!(r#"{{"do":"typed","text":"{text}"}}"#));
        let line = r.pad.chrome().line;
        (line.asks.is_some(), line.ask, line.with)
    };
    assert_eq!(typed("orbit"), (true, None, vec![]), "it asks");
    assert_eq!(typed("30"), (false, Some((1, "orbit")), vec![30.0]));
    assert_eq!(typed("o"), (true, Some((1, "orbit")), vec![30.0]));
    assert!(typed("30,").0 && typed("1,2,3").0, "still asked for");
    assert_eq!(typed("-30,15.5"), (false, Some((2, "orbit")), vec![-30.0, 15.5]));
    // With nothing typed it turns as its key does.
    typed("orbit");
    assert_eq!(typed(""), (false, Some((3, "orbit")), vec![]));
    // Pasted, name and degrees are one line; another command is run instead.
    assert_eq!(typed("orbit 45, 5"), (false, Some((4, "orbit")), vec![45.0, 5.0]));
    typed("orbit");
    assert_eq!(typed("zoom fit"), (false, Some((5, "zoom_fit")), vec![]));
}
