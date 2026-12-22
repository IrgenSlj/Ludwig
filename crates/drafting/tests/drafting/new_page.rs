//! A new page of Ludwig's: cut to a size from the start (V114d), with its corners in what a program reads (V114e), and
//! lettered in the heights of drawing practice (V103).

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::inspect;
use ludwig_book::json;
use ludwig_book::model::{Body, CAPITAL};
use ludwig_book::page::Page;
use ludwig_book::paper::LETTERING;
use ludwig_sketchbook::Point2;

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
    assert_eq!(size(&r).1, "endless", "a trace is to draw on");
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
    for _ in 0..8 {
        let [label, number] = heights(&mut r, 1.3);
        let nearest = LETTERING.into_iter().find(|h| (h - label).abs() < 1e-9);
        assert!(nearest.is_some() && (label - number).abs() < 1e-9, "{label} {number}");
        seen.extend(nearest.filter(|h| !seen.contains(h)));
    }
    assert!(seen.len() >= 4, "it follows the zoom: {seen:?}");
    // On a figure the height is as it stood on the screen, in model mm.
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    let [_, number] = heights(&mut r, 1.0);
    assert!(number > 11.0, "{number}");
}
