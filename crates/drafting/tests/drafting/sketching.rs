//! Sketching over what one sees (V267, V274, ON5): in Ludwig's Sketch a mark never lands on a drawing. The first one lays a sketch
//! over it, and the next ones go on with it.

use crate::rig::Rig;
use ludwig_book::json;
use ludwig_book::model::{Body, Image, Item, Sheet, SheetKind};
use ludwig_book::view::Viewport;
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::{Config, Pad};
use ludwig_sketchbook::tool::catalogue::Catalogue;

/// A new Ludwig, in Sketch.
fn ludwig() -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    r.pad =
        Pad::new(Config { project: "test".into(), seed: 7, epoch_ms: 1.0e12, catalogue: Catalogue::with(&ENTRIES) });
    r.cmd(r#"{"do":"resize","width":800,"height":600}"#);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    r
}

fn live(r: &Rig) -> Vec<&Sheet> {
    r.pad.book().sheets.iter().filter(|s| !s.head.meta.deleted).collect()
}

/// Each sheet from the bottom up: its name and how much lies on it, a star at the one in hand.
fn stack(r: &Rig) -> String {
    let on = r.pad.active_sheet().clone();
    let one = |s: &&Sheet| format!("{} {}{}", s.head.name, s.live().count(), if s.id() == on { "*" } else { "" });
    live(r).iter().map(one).collect::<Vec<_>>().join(", ")
}

/// The sheet point at these shares of the screen, from its top left.
fn at(r: &Rig, x: f64, y: f64) -> Point2 {
    r.pad.viewport().to_sheet(Point2::new(800.0 * x, 600.0 * y))
}

fn stroke(r: &mut Rig, from: (f64, f64), to: (f64, f64)) {
    let (a, b) = (at(r, from.0, from.1), at(r, to.0, to.1));
    r.drag(a, b);
}

#[test]
fn the_first_mark_lays_a_sketch_and_the_next_goes_on_with_it() {
    let mut r = ludwig();
    assert_eq!(stack(&r), "Plan 0*");
    let view = *r.pad.viewport();
    stroke(&mut r, (0.4, 0.4), (0.6, 0.5));
    assert_eq!(stack(&r), "Plan 0, Sketch 1 1*");
    stroke(&mut r, (0.4, 0.6), (0.6, 0.6));
    assert_eq!(stack(&r), "Plan 0, Sketch 1 2*");
    assert_eq!(*r.pad.viewport(), view, "nothing moves");

    // It is half see-through and nine tenths of the screen, about its middle.
    let head = &live(&r)[1].head;
    assert_eq!((head.kind, head.veil), (SheetKind::Trace, 0.5));
    let rect = head.rect.expect("it has a size");
    let (a, b) = (view.to_screen(rect.min), view.to_screen(rect.max));
    let whole = Point2::new(800.0, 600.0);
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    assert!(near(b.x - a.x, whole.x * 0.9) && near(a.y - b.y, whole.y * 0.9), "{a:?} {b:?}");
    assert!(near(a.x + b.x, whole.x) && near(a.y + b.y, whole.y), "{a:?} {b:?}");
}

#[test]
fn a_locked_drawing_is_sketched_over_too_and_a_shape_as_a_pencil_line() {
    let mut r = ludwig();
    let plan = r.pad.active_sheet().0.clone();
    r.cmd(&format!(r#"{{"do":"sheet_state","sheet":"{plan}","locked":true}}"#));
    r.cmd(r#"{"do":"pick","tool":"circle"}"#);
    let (a, b) = (at(&r, 0.5, 0.5), at(&r, 0.6, 0.5));
    r.pick(a);
    r.pick(b);
    assert_eq!(stack(&r), "Plan 0, Sketch 1 1*");
}

#[test]
fn a_mark_by_the_edge_lies_on_the_paper() {
    let mut r = ludwig();
    stroke(&mut r, (0.01, 0.01), (0.3, 0.3));
    let at = at(&r, 0.01, 0.01);
    let rect = live(&r)[1].head.rect.unwrap();
    assert!(rect.min.x < at.x && rect.max.y > at.y, "{rect:?} {at:?}");
}

#[test]
fn back_on_the_drawing_the_topmost_sketch_there_is_taken_up() {
    let mut r = ludwig();
    let plan = r.pad.active_sheet().0.clone();
    stroke(&mut r, (0.4, 0.4), (0.6, 0.5));
    r.cmd(r#"{"do":"new_sheet","kind":"trace"}"#);
    r.cmd(&format!(r#"{{"do":"select","sheet":"{plan}"}}"#));
    stroke(&mut r, (0.4, 0.4), (0.6, 0.5));
    assert_eq!(stack(&r), "Plan 0, Sketch 1 1, Sketch 2 1*");
    // One that is locked or out of sight is left alone.
    let top = r.pad.active_sheet().0.clone();
    r.cmd(&format!(r#"{{"do":"sheet_state","sheet":"{top}","locked":true}}"#));
    r.cmd(&format!(r#"{{"do":"select","sheet":"{plan}"}}"#));
    stroke(&mut r, (0.4, 0.4), (0.6, 0.5));
    assert_eq!(stack(&r), "Plan 0, Sketch 1 2*, Sketch 2 1");
}

#[test]
fn two_dimensions_draw_on_the_drawing_again_and_undo_goes_back_to_it() {
    let mut r = ludwig();
    r.cmd(r#"{"do":"new_figure"}"#);
    stroke(&mut r, (0.4, 0.4), (0.6, 0.5));
    let with = stack(&r);
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    let on = |r: &Rig| r.pad.book().sheet(r.pad.active_sheet()).unwrap().head.name.clone();
    assert_eq!(on(&r), "Drawing 2", "{with}");
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    stroke(&mut r, (0.4, 0.5), (0.6, 0.6));
    assert_eq!(on(&r), "Sketch 1");
    // The marks go one by one, the first with the sketch it laid, and the drawing under it is in hand.
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(on(&r), "Sketch 1");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(stack(&r), "Plan 0, Drawing 2 0*");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(stack(&r), "Plan 0*");
}

#[test]
fn a_sketch_nothing_came_onto_goes_when_it_is_left() {
    let mut r = ludwig();
    let plan = r.pad.active_sheet().0.clone();
    let turned = format!(r#"{{"do":"select","sheet":"{plan}"}}"#);
    for (tool, leave) in [("circle", turned.as_str()), ("line", r#"{"do":"mode","mode":"design"}"#)] {
        r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
        r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
        let a = at(&r, 0.5, 0.5);
        r.pick(a);
        r.cmd(r#"{"do":"cancel"}"#);
        assert_eq!(stack(&r), "Plan 0, Sketch 1 0*", "{leave}");
        r.cmd(leave);
        assert_eq!(stack(&r), "Plan 0*", "{leave}");
        assert!(!r.pad.chrome().can_redo && !r.pad.chrome().can_undo, "it is no step either");
    }
}

/// V278: the drawing is never changed from Sketch.
#[test]
fn a_shape_of_the_drawing_is_hatched_on_the_sketch() {
    for tool in ["hatch", "circle_hatch"] {
        let mut r = ludwig();
        r.cmd(r#"{"do":"mode","mode":"design"}"#);
        r.cmd(r#"{"do":"pick","tool":"rectangle"}"#);
        let (a, b) = (at(&r, 0.4, 0.4), at(&r, 0.6, 0.6));
        r.pick(a);
        r.pick(b);
        r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
        r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
        let p = at(&r, 0.5, 0.5);
        r.tap(p);
        r.t += 700.0;
        r.pad.tick(r.t);
        assert_eq!(stack(&r), "Plan 1, Sketch 1 1*", "{tool}");
        let Body::Hatch(h) = &live(&r)[1].live().next().unwrap().body else { panic!("{tool} lays a hatch") };
        assert_eq!(h.boundary.len(), 4);
        r.cmd(r#"{"do":"undo"}"#);
        assert_eq!(stack(&r), "Plan 1*", "{tool}");
    }
}

const CAMERA: &str =
    r#"{"kind":"camera","eye":[0,-5000,1500],"forward":[0,1,0],"up":[0,0,1],"half_height":0.42857142857142855}"#;
const SLANTED: &str = r#"{"kind":"plane","origin":[0,0,1000],"u":[1,0,0],"v":[0,0.6,0.8]}"#;

fn over(r: &mut Rig, frame: &str, half: f64, more: &str) {
    r.cmd(&format!(r#"{{"do":"sketch_view","frame":{frame},"half":{half}{more}}}"#));
}

/// ON5 b: a sketch over the model lies as large as the window shows it, and is taken up again from the same place.
#[test]
fn a_view_of_the_model_is_sketched_over() {
    for (frame, half) in [(CAMERA, 1.0), (SLANTED, 2500.0)] {
        let mut r = ludwig();
        over(&mut r, frame, half, "");
        assert_eq!(stack(&r), "Plan 0, Sketch 1 0*");
        let view = *r.pad.viewport();
        let near = |a: Point2, b: Point2| (a - b).length() < 1e-6;
        assert!(near(view.to_screen(Point2::ORIGIN), Point2::new(400.0, 300.0)), "the middle in the middle");
        assert!(near(view.to_screen(Point2::new(0.0, half)), Point2::new(400.0, 0.0)), "and its height the window's");
        assert!((r.pad.chrome().zoom - 1.0).abs() < 1e-9, "that is its hundred per cent: {}", r.pad.chrome().zoom);
        let head = &live(&r)[1].head;
        let rect = head.rect.unwrap();
        assert!(near(view.to_screen(rect.min), Point2::new(40.0, 570.0)), "nine tenths of it: {rect:?}");
        assert_eq!((head.kind, head.veil), (SheetKind::Trace, 0.5));
        let shown = r.pad.chrome().sheets.iter().find(|s| s.name == "Sketch 1").unwrap().clone();
        assert!(shown.under.is_some() && !shown.figure && shown.scale.is_none(), "it is no drawing: {shown:?}");

        stroke(&mut r, (0.4, 0.4), (0.6, 0.5));
        over(&mut r, SLANTED, 700.0, "");
        let two = if frame == SLANTED { "Plan 0, Sketch 1 1*" } else { "Plan 0, Sketch 1 1, Sketch 2 0*" };
        assert_eq!(stack(&r), two, "one from the same place is gone on with, however much of it is seen");
        over(&mut r, frame, half, r#","anew":true"#);
        assert!(stack(&r).ends_with("0*") && stack(&r).contains("Sketch 1 1,"), "{}", stack(&r));

        // It is the same after it was saved.
        let kept = json::to_string(&r.pad.book().to_json());
        let mut again = ludwig();
        again.cmd(&format!(r#"{{"do":"load","book":{kept}}}"#));
        again.cmd(r#"{"do":"mode","mode":"sketch"}"#);
        assert!(stack(&again).starts_with("Plan 0*"), "a drawing is in hand: {}", stack(&again));
        let sketch = live(&again)[1].id().0;
        again.cmd(&format!(r#"{{"do":"select","sheet":"{sketch}"}}"#));
        let same = |a: &Viewport, b: &Viewport| {
            near(a.to_screen(Point2::ORIGIN), b.to_screen(Point2::ORIGIN))
                && (a.px_per_unit / b.px_per_unit - 1.0).abs() < 1e-6
        };
        assert!(same(again.pad.viewport(), &view), "it opens as it was laid: {:?} {view:?}", again.pad.viewport());
        over(&mut again, frame, half, "");
        assert_eq!(live(&again).len(), live(&r).len(), "{}", stack(&again));
    }
}

#[test]
fn leaving_a_sketch_over_the_model_takes_the_drawing_from_before() {
    let mut r = ludwig();
    r.cmd(r#"{"do":"new_figure","name":"Front"}"#);
    let plan = live(&r)[0].id().0;
    r.cmd(&format!(r#"{{"do":"select","sheet":"{plan}"}}"#));
    over(&mut r, CAMERA, 1.0, "");
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    assert_eq!(stack(&r), "Plan 0*, Front 0", "an empty one goes");
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    over(&mut r, CAMERA, 1.0, "");
    stroke(&mut r, (0.4, 0.4), (0.6, 0.5));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(stack(&r), "Plan 0, Front 0, Sketch 1 0*", "one mark back, and the model still in sight");
    r.cmd(r#"{"do":"redo"}"#);
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    assert_eq!(stack(&r), "Plan 0*, Front 0, Sketch 1 1");
    // Picked in the list, it is sketched on: no tool of 2D finds a drawing there.
    let sketch = live(&r)[2].id().0;
    r.cmd(&format!(r#"{{"do":"select","sheet":"{sketch}"}}"#));
    assert!(r.pad.chrome().modes.iter().any(|m| m.on && m.id == "sketch"));
}

#[test]
fn a_project_keeps_a_drawing_beside_its_sketches_over_the_model() {
    let mut r = ludwig();
    let plan = r.pad.active_sheet().0.clone();
    over(&mut r, CAMERA, 1.0, "");
    stroke(&mut r, (0.4, 0.4), (0.6, 0.5));
    let sketch = r.pad.active_sheet().0.clone();
    let delete = |sheet: &str| json::from_str(&format!(r#"{{"do":"delete_sheet","sheet":"{sheet}"}}"#)).unwrap();
    assert!(r.pad.command(delete(&plan)).is_err());
    r.pad.command(delete(&sketch)).unwrap();
    assert_eq!(stack(&r), "Plan 0*");
}

/// The picture kept on the sheet in hand: how many there are, whether it lies under every mark, and its layer.
fn behind(r: &Rig) -> (usize, bool, Vec<(String, bool)>) {
    let sheet = r.pad.book().sheet(r.pad.active_sheet()).unwrap();
    let is = |i: &&Item| matches!(i.body, Body::Image(_));
    let all: Vec<&Item> = sheet.live().collect();
    let layers =
        r.pad.book().layers.iter().filter(|l| !l.meta.deleted).map(|l| (l.def.name.clone(), l.def.locked)).collect();
    (all.iter().filter(|i| is(i)).count(), all.first().is_some_and(is), layers)
}

#[test]
fn what_is_behind_a_sketch_is_kept_on_it_under_the_marks() {
    let keep = |hash: char| {
        let hash = hash.to_string().repeat(64);
        json::from_str(&format!(r#"{{"do":"keep_behind","hash":"{hash}","w":400,"h":300,"at":[40,30],"across":720}}"#))
            .unwrap()
    };
    for camera in [false, true] {
        let mut r = ludwig();
        assert!(r.pad.command(keep('a')).is_err(), "a drawing keeps none");
        if camera {
            over(&mut r, CAMERA, 1.0, "");
        }
        stroke(&mut r, (0.4, 0.4), (0.6, 0.5));
        r.pad.command(keep('a')).unwrap();
        assert_eq!(behind(&r), (1, true, vec![("Behind".into(), true)]));
        // It lies where the screen showed it, whatever the sketch's scale.
        let sheet = r.pad.book().sheet(r.pad.active_sheet()).unwrap();
        let (image, place) = sheet.live().find_map(|i| Some((as_image(i)?, i.place))).unwrap();
        let shown: Vec<Point2> = image.corners().iter().map(|&p| r.pad.viewport().to_screen(place.apply(p))).collect();
        assert!(near(shown[0], 40.0, 30.0) && near(shown[2], 760.0, 570.0), "{shown:?}");
        // Taken again it takes the place of the one before; an undo brings that back, another one takes it off.
        r.pad.command(keep('b')).unwrap();
        assert_eq!(behind(&r).0, 1);
        assert_eq!(r.pad.chrome().pictures, ["b".repeat(64)]);
        r.cmd(r#"{"do":"undo"}"#);
        assert_eq!(r.pad.chrome().pictures, ["a".repeat(64)]);
        r.cmd(r#"{"do":"undo"}"#);
        assert_eq!(behind(&r), (0, false, vec![]));
    }
}

fn near(p: Point2, x: f64, y: f64) -> bool {
    (p - Point2::new(x, y)).length() < 1e-9
}

fn as_image(item: &Item) -> Option<&Image> {
    if let Body::Image(image) = &item.body { Some(image) } else { None }
}

#[test]
fn a_place_that_is_none_lays_no_sketch() {
    let mut r = ludwig();
    let flat = r#"{"kind":"plane","origin":[0,0,0],"u":[1,0,0],"v":[1,0,0]}"#;
    for (frame, half) in [(flat, "1"), (CAMERA, "0"), (CAMERA, "-2")] {
        let cmd = format!(r#"{{"do":"sketch_view","frame":{frame},"half":{half}}}"#);
        assert!(r.pad.command(json::from_str(&cmd).unwrap()).is_err(), "{cmd}");
    }
    assert_eq!(stack(&r), "Plan 0*");
}

#[test]
fn what_changes_a_mark_lays_none() {
    let mut r = ludwig();
    for tool in ["select", "eraser", "pan"] {
        r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
        stroke(&mut r, (0.4, 0.4), (0.6, 0.5));
        assert_eq!(stack(&r), "Plan 0*", "{tool}");
    }
}
