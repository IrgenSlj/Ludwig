//! Paper and scale: a sheet's stock, size and edge; the next sheet cut as the last one was; a dimension typed where
//! there is no scale and taking its length at the scale of the page under a trace; steps through the standard
//! scales; calibration; and what a session hands the next one.

use crate::rig::Rig;
use ludwig_book::json;
use ludwig_book::model::{Body, Edge, SheetHead, SheetKind};
use ludwig_book::paper::Stock;
use ludwig_book::scale;
use ludwig_sketchbook::pad::{Command, Prefs};

fn active(r: &Rig) -> ludwig_sketchbook::pad::SheetView {
    let c = r.pad.chrome();
    c.sheets.into_iter().find(|s| s.id == c.sheet).unwrap()
}

/// The numbers of the active sheet's dimensions.
fn numbers(r: &Rig) -> Vec<String> {
    let sheet = r.pad.book().sheet(r.pad.active_sheet()).unwrap();
    let number = |b: &Body| if let Body::Dimension(d) = b { Some(d.text.clone()) } else { None };
    sheet.live().filter_map(|i| number(&i.body)).collect()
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
    assert!(refused(&mut r, r#"{"do":"look","sheet":"sheet-1","paper":"detail"}"#), "a drawing hides what is under it");
    assert!(refused(&mut r, &format!(r#"{{"do":"look","sheet":"{}","format":"B7"}}"#, t.id)));
    r.cmd(&format!(r#"{{"do":"look","sheet":"{}","paper":"detail","veil":0.6}}"#, t.id));
    r.cmd(r#"{"do":"new_sheet","kind":"trace","name":"Trace 2"}"#);
    assert_eq!((active(&r).paper, active(&r).veil), (Stock::Detail, 0.6));
}

/// A sketch lies on any paper (7.6). An opaque one is there in full until it is thinned, and hides the drawing under it only when that is
/// asked; the next sketch is on tracing paper again, and a drawing made of the sketch keeps its paper.
#[test]
fn a_sketch_lies_on_any_paper() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"new_sheet","kind":"trace","name":"Trace 1"}"#);
    let id = active(&r).id;
    let look = |r: &mut Rig, rest: &str| r.cmd(&format!(r#"{{"do":"look","sheet":"{id}",{rest}}}"#));
    let now = |r: &Rig| {
        r.pad.book().sheet(r.pad.active_sheet()).map(|s| (s.head.stock(), s.head.veil, s.head.covers())).unwrap()
    };
    let (_, half, _) = now(&r);
    for (name, stock) in [
        ("watercolour", Stock::Watercolour),
        ("brown", Stock::Brown),
        ("grey", Stock::Grey),
        ("smooth", Stock::Smooth),
        ("blueprint", Stock::Blueprint),
    ] {
        look(&mut r, &format!(r#""paper":"{name}""#));
        assert_eq!(now(&r), (stock, 1.0, false), "the drawing under it still shows");
    }
    r.cmd(&format!(r#"{{"do":"sheet_state","sheet":"{id}","below":0}}"#));
    assert!(now(&r).2, "until one says that it does not");
    look(&mut r, r#""veil":0.7"#);
    look(&mut r, r#""paper":"brown""#);
    assert_eq!(now(&r), (Stock::Brown, 0.7, false), "another opaque one is as thin");
    look(&mut r, r#""paper":"detail""#);
    assert_eq!(now(&r), (Stock::Detail, half, false));
    look(&mut r, r#""paper":"brown""#);
    r.cmd(r#"{"do":"new_sheet","kind":"trace","name":"Trace 2"}"#);
    assert_eq!(now(&r), (Stock::Detail, half, false), "the tracing paper last used");
    r.cmd(&format!(r#"{{"do":"select","sheet":"{id}"}}"#));
    look(&mut r, r#""kind":"paper""#);
    assert_eq!(now(&r).0, Stock::Brown);
    look(&mut r, r#""kind":"trace""#);
    assert!(now(&r).0.look().trace && now(&r).1 <= 0.9);
}

#[test]
fn a_paper_setup_matches_the_sheet_panel_and_is_one_undo_step() {
    let mut hand = Rig::new();
    hand.cmd(r#"{"do":"look","sheet":"sheet-1","format":"A4","landscape":true}"#);
    hand.cmd(r#"{"do":"scale","sheet":"sheet-1","n":50}"#);

    let mut typed = Rig::new();
    let before = typed.pad.book().to_json();
    let bad = json::parse(r#"{"format":"A4","scale":-50}"#).unwrap();
    assert!(typed.pad.call("edit_paper", &bad, vec![]).is_err());
    assert_eq!(typed.pad.book().to_json(), before);
    let args = json::parse(r#"{"format":"A4","landscape":true,"scale":50}"#).unwrap();
    let proposed = typed.pad.call("edit_paper", &args, vec![]).unwrap();
    let (base, id) = (proposed.base, proposed.id.clone());
    assert_eq!(typed.pad.book().to_json(), before);
    typed.pad.commit_proposal(base, &id).unwrap();
    let head = &typed.pad.book().sheets[0].head;
    let expected = &hand.pad.book().sheets[0].head;
    assert_eq!((&head.rect, &head.anchor), (&expected.rect, &expected.anchor));
    typed.cmd(r#"{"do":"undo"}"#);
    assert_eq!((active(&typed).format, active(&typed).scale), ("endless", None));
    typed.cmd(r#"{"do":"redo"}"#);
    assert_eq!((active(&typed).format, active(&typed).scale), ("A4", Some(50.0)));
}

#[test]
fn a_dimension_is_typed_where_there_is_no_scale_and_takes_its_length_where_there_is() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"dimension"}"#);
    r.drag((100.0, 300.0), (200.0, 300.0));
    let typing = r.pad.chrome().status.editing.expect("with no scale the number opens to be typed");
    assert_eq!(typing.text, "");
    assert_eq!(numbers(&r), [""], "it is kept at once, its number empty");
    r.cmd(r#"{"do":"text","text":"1 200\n"}"#);
    r.settle();
    r.click(600.0, 500.0);
    assert_eq!(numbers(&r), ["1 200"], "a press elsewhere keeps it, on one line");
    r.settle();
    r.click(150.0, 300.0);
    assert_eq!(r.pad.chrome().status.editing.map(|e| e.text).as_deref(), Some("1 200"), "a tap opens it");
    r.cmd(r#"{"do":"text","text":"1 250"}"#);
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!(numbers(&r), ["1 250"]);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(numbers(&r), ["1 200"], "retyping is one step");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(numbers(&r), [""], "and typing the first number another");
    assert!(refused(&mut r, r#"{"do":"scale","sheet":"sheet-1","n":-5}"#));

    r.cmd(r#"{"do":"scale","sheet":"sheet-1","n":100}"#);
    r.cmd(r#"{"do":"new_sheet","kind":"trace","name":"Trace 1"}"#);
    assert_eq!(active(&r).scale, Some(100.0), "a trace lies in the frame of the page under it");
    r.drag((100.0, 300.0), (200.0, 300.0));
    let mm = 100.0 / r.pad.chrome().px_per_unit * 100.0;
    assert_eq!(numbers(&r), [scale::length(mm)], "at scale it is kept at once, its number the length");
    assert!(r.pad.chrome().status.editing.is_none());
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
    // Paper above that shows through does not cover.
    r.cmd(&format!(r#"{{"do":"sheet_state","sheet":"{top}","opacity":0.5}}"#));
    r.cmd(r#"{"do":"select","sheet":"sheet-1"}"#);
    r.drag((100.0, 350.0), (300.0, 350.0));
    assert_eq!(r.items(), 2, "drawn under a paper at half opacity");
    assert!(refused(&mut r, &format!(r#"{{"do":"sheet_state","sheet":"{top}","opacity":-0.01}}"#)));
    assert!(refused(&mut r, &format!(r#"{{"do":"sheet_state","sheet":"{top}","opacity":1.5}}"#)));
    let text = r.pad.book().to_json();
    let back = ludwig_book::model::Book::from_json(&text).unwrap();
    assert_eq!(back.sheets[1].head.opacity, 0.5, "the opacity is kept in the file");
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(r.pad.book().sheets[1].head.opacity, 1.0, "an opacity change is one step");
    r.cmd(r#"{"do":"new_sheet","kind":"trace","name":"Trace 1"}"#);
    r.drag((100.0, 400.0), (300.0, 400.0));
    assert_eq!(r.items(), 1, "drawn on the trace over the paper");
    // A sized paper above covers only its page.
    r.cmd(&format!(r#"{{"do":"look","sheet":"{top}","format":"A4"}}"#));
    r.cmd(r#"{"do":"select","sheet":"sheet-1"}"#);
    r.cmd(r#"{"do":"home"}"#);
    r.cmd(r#"{"do":"zoom","k":0.3}"#);
    let page = r.pad.book().sheet(&ludwig_book::model::SheetId(top.clone())).unwrap().head.rect.unwrap();
    let [a, b, c, d, e, f] = r.pad.view();
    let px = |x: f64, y: f64| (a * x + c * y + e, b * x + d * y + f);
    let (mid, off) = (px(page.min.x.midpoint(page.max.x), page.min.y.midpoint(page.max.y)), px(page.max.x, page.max.y));
    let before = r.items();
    r.drag(mid, (mid.0 + 5.0, mid.1 + 5.0));
    assert_eq!(r.items(), before, "on the page above: refused");
    r.drag((off.0 + 20.0, off.1 + 20.0), (off.0 + 60.0, off.1 + 20.0));
    assert_eq!(r.items(), before + 1, "beside it: drawn");
}

#[test]
fn the_torn_edge_leaves_the_paper_below_writable_up_to_its_visible_boundary() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Torn paper"}"#);
    let id = active(&r).id;
    r.cmd(&format!(r#"{{"do":"look","sheet":"{id}","format":"A4","edge":"torn"}}"#));
    r.cmd(r#"{"do":"select","sheet":"sheet-1"}"#);
    let head = &r.pad.book().sheets[1].head;
    let rect = head.rect.unwrap();
    let x = rect.min.x.midpoint(rect.max.x);
    let along_torn_edge = rect.max.y - 0.1;
    let inside = rect.max.y - 2.0;
    let [a, b, c, d, e, f] = r.pad.view();
    let px = |x: f64, y: f64| (a * x + c * y + e, b * x + d * y + f);
    r.drag(px(x, along_torn_edge), px(x + 20.0, along_torn_edge));
    assert_eq!(r.items(), 1, "the torn strip exposes the underlying paper");
    r.drag(px(x, inside), px(x + 20.0, inside));
    assert_eq!(r.items(), 1, "the opaque paper still covers its interior");
    assert_eq!(notice(&r), "Sheet 1 is under Torn paper");
}

/// A sheet turned into a trace is the same sheet with its drawing, but what lies under it shows; the trace's own
/// opacity touches nothing drawn. Turned back, and undone, it is as it was.
#[test]
fn a_sheet_turns_into_a_trace_and_back_with_its_drawing() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Plan"}"#);
    let id = active(&r).id;
    r.cmd(&format!(r#"{{"do":"look","sheet":"{id}","paper":"satin","format":"A3","landscape":true,"edge":"torn"}}"#));
    r.drag((380.0, 300.0), (420.0, 300.0));
    let head = |r: &Rig| r.pad.book().sheets[1].head.clone();
    let items = |r: &Rig| r.pad.book().sheets[1].items.clone();
    let (paper, drawn) = (head(&r), items(&r));
    assert_eq!(drawn.len(), 1);
    r.pad.take_scene();

    let turn = |r: &mut Rig, kind: &str| r.cmd(&format!(r#"{{"do":"look","sheet":"{id}","kind":"{kind}"}}"#));
    turn(&mut r, "trace");
    let trace = head(&r);
    assert_eq!((trace.kind, trace.stock()), (SheetKind::Trace, Stock::Tracing));
    let same = |a: &SheetHead, b: &SheetHead| {
        (a.rect, a.edge, a.veil, a.opacity) == (b.rect, b.edge, b.veil, b.opacity)
            && (&a.name, &a.anchor, &a.meta.order) == (&b.name, &b.anchor, &b.meta.order)
    };
    assert!(same(&trace, &paper), "{trace:?}");
    assert_eq!(items(&r), drawn, "the drawing is untouched");
    assert!(r.pad.take_scene().upserts.is_empty(), "nor is it painted anew");

    // Its opacity is the trace's alone, and the sheet below is drawn on through it.
    r.cmd(&format!(r#"{{"do":"look","sheet":"{id}","veil":0.8}}"#));
    let sent = r.pad.take_scene();
    assert!(sent.upserts.is_empty() && sent.layers.is_some_and(|l| l[1].ground.tone.0 & 0xff == 204));
    r.cmd(r#"{"do":"select","sheet":"sheet-1"}"#);
    r.drag((380.0, 320.0), (420.0, 320.0));
    assert_eq!((r.items(), notice(&r)), (1, String::new()));

    // Back to paper, which hides what lies below again; each turn is one undo step.
    turn(&mut r, "paper");
    assert_eq!((head(&r).kind, head(&r).covers()), (SheetKind::Paper, true));
    turn(&mut r, "paper");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(head(&r).kind, SheetKind::Trace, "turning paper into paper was no step");
    for _ in 0..3 {
        r.cmd(r#"{"do":"undo"}"#);
    }
    assert!(same(&head(&r), &paper) && head(&r).stock() == Stock::Satin && head(&r).kind == SheetKind::Paper);

    // A turn alone says nothing of how the next sheet of either kind is cut.
    let mut r = Rig::new();
    r.cmd(r#"{"do":"look","sheet":"sheet-1","format":"A3","edge":"torn"}"#);
    r.cmd(r#"{"do":"look","sheet":"sheet-1","kind":"trace"}"#);
    r.cmd(r#"{"do":"new_sheet","kind":"trace","name":"Trace 1"}"#);
    assert_eq!((active(&r).format, active(&r).edge), ("endless", Edge::Cut));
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

/// Edit paper: a corner and an edge resize the paper alone, a drag inside moves a page with its drawing; each drag
/// is one step, and the layers show the drag before it is kept.
#[test]
fn the_paper_is_edited_by_hand_and_a_page_carries_its_drawing() {
    use ludwig_sketchbook::Point2;
    let mut r = Rig::new();
    r.cmd(r#"{"do":"look","sheet":"sheet-1","format":"A4","landscape":true}"#);
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    let rect = |r: &Rig| r.pad.book().sheet(r.pad.active_sheet()).unwrap().head.rect.unwrap();
    let px = |r: &Rig, p: Point2| {
        let q = r.pad.viewport().to_screen(p);
        (q.x, q.y)
    };
    let mid = rect(&r).min.lerp(rect(&r).max, 0.5);
    let (mx, my) = px(&r, mid);
    r.drag((mx - 40.0, my), (mx + 40.0, my));
    let line = |r: &Rig| r.pad.book().sheet(r.pad.active_sheet()).unwrap().live().next().unwrap().place;

    let _ = r.pad.take_scene();
    r.cmd(r#"{"do":"run","id":"edit_paper"}"#);
    assert_eq!(r.pad.chrome().tool, "edit_paper");
    let handles = |r: &mut Rig| r.pad.take_scene().draft.map(|d| d.parts.len());
    assert_eq!(handles(&mut r), Some(3), "the paper's handles show as soon as the tool is in hand");
    assert_eq!(handles(&mut r), None, "and are not sent again while nothing changed");
    let before = (rect(&r), line(&r));
    let corner = px(&r, Point2::new(before.0.max.x, before.0.min.y));
    r.down(corner.0, corner.1);
    r.mv(corner.0 + 20.0, corner.1 + 20.0);
    let shown = r.pad.take_scene();
    assert!(shown.layers.is_some(), "the drag shows the paper where it goes");
    assert_eq!(rect(&r), before.0, "nothing is kept while the drag lasts");
    r.up(corner.0 + 30.0, corner.1 + 30.0);
    let after = rect(&r);
    assert!(after.max.x > before.0.max.x && after.min.y < before.0.min.y, "the corner went right and down (y is up)");
    assert_eq!((after.min.x, after.max.y), (before.0.min.x, before.0.max.y), "the opposite edges stay");
    assert_eq!(line(&r), before.1, "a resize leaves the drawing");

    let (cx, cy) = px(&r, after.min.lerp(after.max, 0.5));
    r.drag((cx, cy + 60.0), (cx + 50.0, cy + 60.0));
    let moved = rect(&r);
    let d = moved.min - after.min;
    assert!(d.x > 0.0 && d.y.abs() < 1e-9, "the page moved right");
    assert!((moved.max - after.max - d).length() < 1e-9, "a move keeps the size");
    let carried = line(&r).apply(Point2::new(0.0, 0.0)) - before.1.apply(Point2::new(0.0, 0.0));
    assert!((carried - d).length() < 1e-9, "the drawing moved with its page");

    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((rect(&r), line(&r)), (after, before.1), "a move is one step");
    let _ = r.pad.take_scene();
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(rect(&r), before.0, "a resize is one step");
    assert_eq!(handles(&mut r), Some(3), "the handles follow the paper back");

    // A rule laid across the middle does not take the press there: in edit paper the paper comes first.
    r.cmd(r#"{"do":"pick","tool":"rule"}"#);
    assert_eq!((r.pad.chrome().tool, r.pad.chrome().desk), ("edit_paper", vec!["rule"]));
    r.drag((400.0, 300.0), (440.0, 300.0));
    assert!(rect(&r).min.x > before.0.min.x, "the paper moved under the rule");
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    assert!(r.pad.chrome().desk.is_empty(), "Esc takes the rule off first");
    let _ = r.pad.take_scene();
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!((r.pad.chrome().tool, handles(&mut r)), ("select", Some(0)), "and go with the tool on Esc");
}
