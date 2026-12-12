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
