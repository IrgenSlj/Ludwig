//! Paper and scale: a sheet's stock, size and edge; the next sheet cut as the last one was; a trace measuring at
//! the scale of the page under it; steps through the standard scales; calibration; and what a session hands the
//! next one.

mod rig;

use ludwig_sketchbook::json;
use ludwig_sketchbook::model::Edge;
use ludwig_sketchbook::pad::{Command, Prefs};
use ludwig_sketchbook::paper::Stock;
use ludwig_sketchbook::scale;
use rig::Rig;

fn active(r: &Rig) -> ludwig_sketchbook::pad::SheetView {
    let c = r.pad.chrome();
    c.sheets.into_iter().find(|s| s.id == c.sheet).unwrap()
}

fn refused(r: &mut Rig, json: &str) -> bool {
    r.pad.command(json::from_str(json).unwrap()).is_err()
}

#[test]
fn a_look_cuts_the_next_sheet_of_its_kind_the_same_way() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"look","sheet":"sheet-1","paper":"satin","format":"A3","landscape":true,"edge":"taped"}"#);
    let s = active(&r);
    assert_eq!((s.paper, s.format, s.landscape, s.edge), (Stock::Satin, "A3", true, Edge::Taped));
    // Turning the sheet keeps its size.
    r.cmd(r#"{"do":"look","sheet":"sheet-1","landscape":false}"#);
    assert_eq!((active(&r).format, active(&r).landscape), ("A3", false));

    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Sheet 2"}"#);
    let s = active(&r);
    assert_eq!((s.paper, s.format, s.landscape, s.edge), (Stock::Satin, "A3", false, Edge::Taped), "as last cut");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(r.pad.chrome().sheets.len(), 1, "a new sheet and its cut are one step");

    r.cmd(r#"{"do":"new_sheet","kind":"trace","name":"Trace 1"}"#);
    let t = active(&r);
    assert_eq!((t.paper, t.format), (Stock::Tracing, "endless"), "trace keeps its own blank");
    assert!(refused(&mut r, &format!(r#"{{"do":"look","sheet":"{}","paper":"blueprint"}}"#, t.id)));
    assert!(refused(&mut r, &format!(r#"{{"do":"look","sheet":"{}","format":"B7"}}"#, t.id)));
    r.cmd(&format!(r#"{{"do":"look","sheet":"{}","paper":"detail","veil":0.6}}"#, t.id));
    r.cmd(r#"{"do":"new_sheet","kind":"trace","name":"Trace 2"}"#);
    assert_eq!((active(&r).paper, active(&r).veil), (Stock::Detail, 0.6));
}

#[test]
fn a_trace_over_a_scaled_page_measures_at_its_scale() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"measure"}"#);
    r.drag((100.0, 300.0), (200.0, 300.0));
    let notice = r.pad.chrome().notice.map(|n| n.text).unwrap_or_default();
    assert_eq!(notice, "Sheet 1 is not to scale");
    assert!(refused(&mut r, r#"{"do":"scale","sheet":"sheet-1","n":-5}"#));

    r.cmd(r#"{"do":"scale","sheet":"sheet-1","n":100}"#);
    r.cmd(r#"{"do":"new_sheet","kind":"trace","name":"Trace 1"}"#);
    assert_eq!(active(&r).scale, Some(100.0), "a trace lies in the frame of the page under it");
    r.cmd(r#"{"do":"pick","tool":"measure"}"#);
    r.drag((100.0, 300.0), (200.0, 300.0));
    let c = r.pad.chrome();
    let mm = 100.0 / c.px_per_unit * 100.0;
    assert_eq!(c.status.reading.as_deref(), Some(scale::length(mm).as_str()), "the reading stays after the drag");
    assert_eq!(r.items(), 0, "a measure leaves no mark");
}

#[test]
fn steps_walk_the_standard_scales_and_calibration_keeps_the_scale_shown() {
    let mut r = Rig::new();
    let shown = |r: &Rig| r.pad.chrome().scale.map(|n| (n * 1000.0).round() / 1000.0);
    r.cmd(r#"{"do":"scale","sheet":"sheet-1","n":100}"#);
    r.cmd(r#"{"do":"home"}"#);
    assert_eq!(shown(&r), Some(100.0), "home shows paper at actual size");
    r.cmd(r#"{"do":"step","by":1}"#);
    assert_eq!(shown(&r), Some(50.0));
    r.cmd(r#"{"do":"step","by":-1}"#);
    r.cmd(r#"{"do":"step","by":-1}"#);
    assert_eq!(shown(&r), Some(200.0));
    let bar = r.pad.chrome().bar.unwrap();
    assert!(bar.px <= 150.0 && bar.label.ends_with(" m"), "{bar:?}");

    r.cmd(r#"{"do":"calibrate","px_per_mm":5.0}"#);
    assert_eq!((shown(&r), r.pad.chrome().px_per_mm), (Some(200.0), 5.0));
    assert!(refused(&mut r, r#"{"do":"calibrate","px_per_mm":400}"#));

    r.cmd(r#"{"do":"scale","sheet":"sheet-1"}"#);
    assert_eq!((shown(&r), r.pad.chrome().bar.is_none()), (None, true), "not to scale: no scale, no bar");
    let z = r.pad.chrome().zoom;
    r.cmd(r#"{"do":"step","by":1}"#);
    assert!(r.pad.chrome().zoom > z, "zoom steps where there is no scale");
}

#[test]
fn prefs_hand_the_next_session_what_was_used_last() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"marker"}"#);
    r.cmd(r#"{"do":"look","sheet":"sheet-1","paper":"blueprint","format":"A2","edge":"torn"}"#);
    r.cmd(r#"{"do":"scale","sheet":"sheet-1","n":50}"#);
    r.cmd(r#"{"do":"calibrate","px_per_mm":4.5}"#);
    let prefs: Prefs = r.pad.chrome().prefs;
    assert_eq!((prefs.scale, prefs.px_per_mm), (Some(50.0), 4.5));

    let mut next = Rig::new();
    let json = json::to_string(&prefs);
    next.cmd(&format!(r#"{{"do":"prefs","prefs":{json}}}"#));
    let c = next.pad.chrome();
    let s = active(&next);
    assert_eq!((c.tool, c.px_per_mm, c.scale.map(f64::round)), ("marker", 4.5, Some(50.0)));
    assert_eq!((s.paper, s.format, s.edge, s.scale), (Stock::Blueprint, "A2", Edge::Torn, Some(50.0)));
    assert!(!c.can_undo, "the first sheet starts as handed, not as an edit to undo");

    // A book with work in it keeps its own paper.
    let mut busy = Rig::new();
    busy.drag((100.0, 100.0), (200.0, 120.0));
    busy.pad.command(Command::Prefs { prefs: Box::new(prefs) }).unwrap();
    assert_eq!((active(&busy).paper, busy.pad.chrome().tool), (Stock::Matte, "marker"));
}

fn notice(r: &Rig) -> String {
    r.pad.chrome().notice.map(|n| n.text).unwrap_or_default()
}

/// A pad never draws where the drawing would not show: a press on a sheet that a shown paper sheet above it covers
/// is refused with a notice, and nothing of that contact reaches the sheet.
#[test]
fn a_sheet_under_paper_is_not_drawn_on_blind() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Sheet 2"}"#);
    let top = active(&r).id;
    r.cmd(r#"{"do":"select","sheet":"sheet-1"}"#);
    r.drag((100.0, 300.0), (300.0, 300.0));
    assert_eq!((r.items(), notice(&r)), (0, "Sheet 1 is under Sheet 2".to_owned()));
    // A trace sheet above lets what is under it show.
    r.cmd(&format!(r#"{{"do":"sheet_state","sheet":"{top}","hidden":true}}"#));
    r.drag((100.0, 300.0), (300.0, 300.0));
    assert_eq!(r.items(), 1, "with the paper above hidden, the stroke shows and is kept");
    r.cmd(&format!(r#"{{"do":"sheet_state","sheet":"{top}","hidden":false}}"#));
    r.cmd(r#"{"do":"new_sheet","kind":"trace","name":"Trace 1"}"#);
    r.drag((100.0, 400.0), (300.0, 400.0));
    assert_eq!(r.items(), 1, "drawn on the trace over the paper");
    // A sized paper above covers only its page.
    r.cmd(&format!(r#"{{"do":"look","sheet":"{top}","format":"A4"}}"#));
    r.cmd(r#"{"do":"select","sheet":"sheet-1"}"#);
    r.cmd(r#"{"do":"home"}"#);
    r.cmd(r#"{"do":"zoom","k":0.3}"#);
    let page = r.pad.book().sheet(&ludwig_sketchbook::model::SheetId(top.clone())).unwrap().head.rect.unwrap();
    let [a, b, c, d, e, f] = r.pad.view();
    let px = |x: f64, y: f64| (a * x + c * y + e, b * x + d * y + f);
    let (mid, off) = (px(page.min.x.midpoint(page.max.x), page.min.y.midpoint(page.max.y)), px(page.max.x, page.max.y));
    let before = r.items();
    r.drag(mid, (mid.0 + 5.0, mid.1 + 5.0));
    assert_eq!(r.items(), before, "on the page above: refused");
    r.drag((off.0 + 20.0, off.1 + 20.0), (off.0 + 60.0, off.1 + 20.0));
    assert_eq!(r.items(), before + 1, "beside it: drawn");
}

/// After a load the pad works on the topmost sheet that shows; a stored record takes it back to the sheet last
/// worked on if the book still has it.
#[test]
fn a_load_works_on_the_top_sheet_and_a_record_on_the_last_one() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Sheet 2"}"#);
    r.cmd(r#"{"do":"new_sheet","kind":"trace","name":"Trace 1"}"#);
    let trace = active(&r).id;
    r.cmd(&format!(r#"{{"do":"sheet_state","sheet":"{trace}","hidden":true}}"#));
    r.cmd(r#"{"do":"select","sheet":"sheet-1"}"#);
    let prefs = r.pad.chrome().prefs;
    assert_eq!(prefs.sheet.as_deref(), Some("sheet-1"), "the record keeps the sheet worked on");
    let book = r.pad.book().to_json();

    let mut next = Rig::new();
    next.pad.command(Command::Load { book: book.clone() }).unwrap();
    assert_eq!(active(&next).name, "Sheet 2", "the topmost that shows, not the bottom one");
    next.pad.command(Command::Prefs { prefs: Box::new(prefs.clone()) }).unwrap();
    assert_eq!(active(&next).id, "sheet-1", "the record takes it back");

    let mut gone = Rig::new();
    gone.pad.command(Command::Load { book }).unwrap();
    let elsewhere = Prefs { sheet: Some("sheet-404".into()), ..prefs };
    gone.pad.command(Command::Prefs { prefs: Box::new(elsewhere) }).unwrap();
    assert_eq!(active(&gone).name, "Sheet 2", "a sheet the book lacks is not taken");
}
