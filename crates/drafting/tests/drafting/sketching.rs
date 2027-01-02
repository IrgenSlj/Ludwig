//! Sketching over what one sees (V267, V274, ON5): in Ludwig's Sketch a mark never lands on a drawing. The first one lays a sketch
//! over it, and the next ones go on with it.

use crate::rig::Rig;
use crate::rig::framed::{commit, framed};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_book::model::{Body, Definition, How, Image, Item, ItemId, PartId, Sheet, SheetId, SheetKind};
use ludwig_book::view::Viewport;
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::pad::{Command, Config, Pad};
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
    assert_eq!(stack(&r), "Top 0*");
    let view = *r.pad.viewport();
    stroke(&mut r, (0.4, 0.4), (0.6, 0.5));
    assert_eq!(stack(&r), "Top 0, Sketch 1 1*");
    stroke(&mut r, (0.4, 0.6), (0.6, 0.6));
    assert_eq!(stack(&r), "Top 0, Sketch 1 2*");
    assert_eq!(*r.pad.viewport(), view, "nothing moves");

    // It is half see-through and the screen but for a margin, as wide all round, about its middle.
    let head = &live(&r)[1].head;
    assert_eq!((head.kind, head.veil), (SheetKind::Trace, 0.5));
    let rect = head.rect.expect("it has a size");
    let (a, b) = (view.to_screen(rect.min), view.to_screen(rect.max));
    let whole = Point2::new(800.0, 600.0);
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let margin = 0.1 * whole.x.min(whole.y);
    assert!(near(b.x - a.x, whole.x - margin) && near(a.y - b.y, whole.y - margin), "{a:?} {b:?}");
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
    assert_eq!(stack(&r), "Top 0, Sketch 1 1*");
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
    assert_eq!(stack(&r), "Top 0, Sketch 1 1, Sketch 2 1*");
    // One that is locked or out of sight is left alone.
    let top = r.pad.active_sheet().0.clone();
    r.cmd(&format!(r#"{{"do":"sheet_state","sheet":"{top}","locked":true}}"#));
    r.cmd(&format!(r#"{{"do":"select","sheet":"{plan}"}}"#));
    stroke(&mut r, (0.4, 0.4), (0.6, 0.5));
    assert_eq!(stack(&r), "Top 0, Sketch 1 2*, Sketch 2 1");
}

#[test]
fn two_dimensions_draw_on_the_drawing_again_and_undo_goes_back_to_it() {
    let mut r = ludwig();
    r.cmd(r#"{"do":"new_figure"}"#);
    stroke(&mut r, (0.4, 0.4), (0.6, 0.5));
    let with = stack(&r);
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    let on = |r: &Rig| r.pad.book().sheet(r.pad.active_sheet()).unwrap().head.name.clone();
    assert_eq!(on(&r), "Drawing 1", "{with}");
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    stroke(&mut r, (0.4, 0.5), (0.6, 0.6));
    assert_eq!(on(&r), "Sketch 1");
    // The marks go one by one, the first with the sketch it laid, and the drawing under it is in hand.
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(on(&r), "Sketch 1");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(stack(&r), "Top 0, Drawing 1 0*");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(stack(&r), "Top 0*");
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
        assert_eq!(stack(&r), "Top 0, Sketch 1 0*", "{leave}");
        r.cmd(leave);
        assert_eq!(stack(&r), "Top 0*", "{leave}");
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
        assert_eq!(stack(&r), "Top 1, Sketch 1 1*", "{tool}");
        let Body::Hatch(h) = &live(&r)[1].live().next().unwrap().body else { panic!("{tool} lays a hatch") };
        assert_eq!(h.boundary.len(), 4);
        r.cmd(r#"{"do":"undo"}"#);
        assert_eq!(stack(&r), "Top 1*", "{tool}");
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
        assert_eq!(stack(&r), "Top 0, Sketch 1 0*");
        let view = *r.pad.viewport();
        let near = |a: Point2, b: Point2| (a - b).length() < 1e-6;
        assert!(near(view.to_screen(Point2::ORIGIN), Point2::new(400.0, 300.0)), "the middle in the middle");
        assert!(near(view.to_screen(Point2::new(0.0, half)), Point2::new(400.0, 0.0)), "and its height the window's");
        assert!((r.pad.chrome().zoom - 1.0).abs() < 1e-9, "that is its hundred per cent: {}", r.pad.chrome().zoom);
        let head = &live(&r)[1].head;
        let rect = head.rect.unwrap();
        assert!(near(view.to_screen(rect.min), Point2::new(30.0, 570.0)), "a margin of 30 px all round: {rect:?}");
        assert_eq!((head.kind, head.veil), (SheetKind::Trace, 0.5));
        let shown = r.pad.chrome().sheets.iter().find(|s| s.name == "Sketch 1").unwrap().clone();
        assert!(shown.under.is_some() && !shown.figure && shown.scale.is_none(), "it is no drawing: {shown:?}");

        stroke(&mut r, (0.4, 0.4), (0.6, 0.5));
        over(&mut r, SLANTED, 700.0, "");
        let two = if frame == SLANTED { "Top 0, Sketch 1 1*" } else { "Top 0, Sketch 1 1, Sketch 2 0*" };
        assert_eq!(stack(&r), two, "one from the same place is gone on with, however much of it is seen");
        over(&mut r, frame, half, r#","anew":true"#);
        assert!(stack(&r).ends_with("0*") && stack(&r).contains("Sketch 1 1,"), "{}", stack(&r));

        // It is the same after it was saved.
        let kept = json::to_string(&r.pad.book().to_json());
        let mut again = ludwig();
        again.cmd(&format!(r#"{{"do":"load","book":{kept}}}"#));
        again.cmd(r#"{"do":"mode","mode":"sketch"}"#);
        assert!(stack(&again).starts_with("Top 0*"), "a drawing is in hand: {}", stack(&again));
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
    assert_eq!(stack(&r), "Top 0*, Front 0", "an empty one goes");
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    over(&mut r, CAMERA, 1.0, "");
    stroke(&mut r, (0.4, 0.4), (0.6, 0.5));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(stack(&r), "Top 0, Front 0, Sketch 1 0*", "one mark back, and the model still in sight");
    r.cmd(r#"{"do":"redo"}"#);
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    assert_eq!(stack(&r), "Top 0*, Front 0, Sketch 1 1");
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
    assert_eq!(stack(&r), "Top 0*");
}

/// The picture kept on a sheet: how many there are, whether it lies under every mark, and the layers, each with whether it is locked.
fn behind(r: &Rig, sheet: &SheetId) -> (usize, bool, String) {
    let sheet = r.pad.book().sheet(sheet).unwrap();
    let is = |i: &&Item| matches!(i.body, Body::Image(_));
    let all: Vec<&Item> = sheet.live().collect();
    let layers = r.pad.book().layers.iter().filter(|l| !l.meta.deleted);
    let layers = layers.map(|l| format!("{}/{} {}", l.def.system.as_deref().unwrap_or("-"), l.def.name, l.def.locked));
    (all.iter().filter(|i| is(i)).count(), all.first().is_some_and(is), layers.collect::<Vec<_>>().join(","))
}

/// Keeps a picture named by `hash` on `sheet`, where the window shows it now: its corner at (40, 30), 720 px across.
fn keep(r: &Rig, sheet: &SheetId, hash: char) -> Command {
    let place = json::to_string(&r.pad.viewport().lay(Point2::new(40.0, 30.0), 720.0, 400));
    let (sheet, hash) = (&sheet.0, hash.to_string().repeat(64));
    json::from_str(&format!(
        r#"{{"do":"keep_behind","sheet":"{sheet}","hash":"{hash}","w":400,"h":300,"place":{place}}}"#
    ))
    .unwrap()
}

#[test]
fn what_is_behind_a_sketch_is_kept_on_it_under_the_marks() {
    for camera in [false, true] {
        let mut r = ludwig();
        let plan = r.pad.active_sheet().clone();
        let on_a_drawing = keep(&r, &plan, 'a');
        assert!(r.pad.command(on_a_drawing).is_err(), "a drawing keeps none");
        if camera {
            over(&mut r, CAMERA, 1.0, "");
        }
        stroke(&mut r, (0.4, 0.4), (0.6, 0.5));
        let on = r.pad.active_sheet().clone();
        let (a, b) = (keep(&r, &on, 'a'), keep(&r, &on, 'b'));
        r.pad.command(a).unwrap();
        assert_eq!(behind(&r, &on), (1, true, "Behind/Sketch 1 true".into()));
        // It lies where the screen showed it, whatever the sketch's scale.
        let sheet = r.pad.book().sheet(&on).unwrap();
        let (image, place) = sheet.live().find_map(|i| Some((as_image(i)?, i.place))).unwrap();
        let shown: Vec<Point2> = image.corners().iter().map(|&p| r.pad.viewport().to_screen(place.apply(p))).collect();
        assert!(near(shown[0], 40.0, 30.0) && near(shown[2], 760.0, 570.0), "{shown:?}");
        // Taken again it takes the place of the one before; an undo brings that back, another one takes it off.
        r.pad.command(b).unwrap();
        assert_eq!(behind(&r, &on).0, 1);
        assert_eq!(r.pad.chrome().pictures, ["b".repeat(64)]);
        r.cmd(r#"{"do":"undo"}"#);
        assert_eq!(r.pad.chrome().pictures, ["a".repeat(64)]);
        r.cmd(r#"{"do":"undo"}"#);
        assert_eq!(behind(&r, &on), (0, false, String::new()));
    }
}

/// V284: each sketch has its own, told with it, to be hidden and unlocked by itself.
#[test]
fn each_sketch_has_a_background_of_its_own() {
    let mut r = ludwig();
    over(&mut r, CAMERA, 1.0, "");
    stroke(&mut r, (0.4, 0.4), (0.6, 0.5));
    let first = r.pad.active_sheet().clone();
    let late = keep(&r, &first, 'a');
    // It comes while a line is drawn on the next one already, which goes on, and it is no step of its own.
    over(&mut r, CAMERA, 1.0, r#","anew":true"#);
    let second = r.pad.active_sheet().clone();
    assert_ne!(first, second);
    let line = [0.4, 0.45, 0.5, 0.55, 0.6].map(|x| Point2::new(800.0 * x, 360.0));
    r.ev(Phase::Down, line[0]);
    r.ev(Phase::Move, line[1]);
    r.pad.command(late).unwrap();
    for &p in &line[2..] {
        r.ev(Phase::Move, p);
    }
    r.ev(Phase::Up, line[4]);
    assert_eq!(stack(&r), "Top 0, Sketch 1 2, Sketch 2 1*");
    let own = keep(&r, &second, 'b');
    r.pad.command(own).unwrap();
    assert_eq!(behind(&r, &first).2, "Behind/Sketch 1 true,Behind/Sketch 2 true");
    let told = |r: &Rig| r.pad.chrome().sheets.into_iter().filter_map(|s| s.behind).collect::<Vec<_>>();
    let [a, b] = &told(&r)[..] else { panic!("both are told: {:?}", told(&r)) };
    assert!(a.layer != b.layer && !a.hidden && a.locked);
    r.cmd(&format!(r#"{{"do":"set_layer","layer":"{}","hidden":true,"locked":false}}"#, a.layer.0));
    assert_eq!(told(&r).iter().map(|b| (b.hidden, b.locked)).collect::<Vec<_>>(), [(true, false), (false, true)]);
    // Undone: that, the second's picture, its line, and then the second sketch with the first one's picture.
    for _ in 0..3 {
        r.cmd(r#"{"do":"undo"}"#);
    }
    assert_eq!(stack(&r), "Top 0, Sketch 1 2, Sketch 2 0*");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((stack(&r).as_str(), told(&r).len()), ("Top 0*, Sketch 1 1", 0));
}

/// ON11: a sketch is a small project of its own: what is behind it is called as it is, and goes and comes back with it.
#[test]
fn a_background_is_renamed_and_deleted_with_its_sketch() {
    let mut r = ludwig();
    let mut on = vec![];
    for (hash, anew) in [('a', ""), ('b', r#","anew":true"#)] {
        over(&mut r, CAMERA, 1.0, anew);
        stroke(&mut r, (0.4, 0.4), (0.6, 0.5));
        on.push(r.pad.active_sheet().clone());
        let picture = keep(&r, &on[on.len() - 1], hash);
        r.pad.command(picture).unwrap();
    }
    let layers = |r: &Rig| behind(r, &on[0]).2;
    let named =
        |sheet: &SheetId, name: &str| format!(r#"{{"do":"rename_sheet","sheet":"{}","name":"{name}"}}"#, sheet.0);
    r.cmd(&named(&on[0], "Entrance"));
    assert_eq!(layers(&r), "Behind/Entrance true,Behind/Sketch 2 true");
    // Another layer has that name: a number tells them apart, and one press takes both names back.
    r.cmd(r#"{"do":"new_layer","name":"Roof"}"#);
    r.cmd(&named(&on[1], "Roof"));
    assert_eq!(layers(&r), "Behind/Entrance true,Behind/Roof 2 true,-/Roof false");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(layers(&r), "Behind/Entrance true,Behind/Sketch 2 true,-/Roof false");
    r.cmd(&format!(r#"{{"do":"delete_sheet","sheet":"{}"}}"#, on[0].0));
    assert_eq!(layers(&r), "Behind/Sketch 2 true,-/Roof false");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(behind(&r, &on[0]), (1, true, "Behind/Entrance true,Behind/Sketch 2 true,-/Roof false".into()));
}

/// V284: it is the ground of its sketch: over a drawing, or over another sketch, it would hide what is in hand.
#[test]
fn a_background_shows_with_its_sketch_in_hand_alone() {
    let mut r = ludwig();
    stroke(&mut r, (0.4, 0.4), (0.6, 0.5));
    let on = r.pad.active_sheet().clone();
    let picture = keep(&r, &on, 'a');
    let painted = |r: &mut Rig| r.pad.take_scene().orders.iter().map(|(_, all)| all.len()).collect::<Vec<_>>();
    painted(&mut r);
    r.pad.command(picture).unwrap();
    assert_eq!(painted(&mut r), [2], "the picture and the line");
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    assert_eq!((stack(&r).as_str(), painted(&mut r)), ("Top 0*, Sketch 1 2", vec![1]));
    r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, on.0));
    assert_eq!(painted(&mut r), [2]);
}

/// V284: a picture of a screen is no drawing.
#[test]
fn a_shared_screen_kept_without_a_sketch_in_hand_lies_among_the_sketches() {
    let mut r = ludwig();
    let hash = "c".repeat(64);
    r.cmd(&format!(r#"{{"do":"keep","hash":"{hash}","w":8,"h":8,"at":[0,0],"across":80,"name":"Screen 1"}}"#));
    assert_eq!(stack(&r), "Screen 1 1, Top 0*");
    let c = r.pad.chrome();
    assert!(c.sheets[0].kind == SheetKind::Trace && c.sheets[0].behind.is_some());
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(stack(&r), "Top 0*");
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
    assert_eq!(stack(&r), "Top 0*");
}

#[test]
fn what_changes_a_mark_lays_none() {
    let mut r = ludwig();
    for tool in ["select", "eraser", "pan"] {
        r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
        stroke(&mut r, (0.4, 0.4), (0.6, 0.5));
        assert_eq!(stack(&r), "Top 0*", "{tool}");
    }
}

/// How strong a sketch shows and what lies below it are one step together (2.19), and only a sketch has something below it. A new one
/// shows in full, and the drawing below it too (V274).
#[test]
fn a_sketch_and_what_is_below_it_fade_in_one_step() {
    let mut r = ludwig();
    stroke(&mut r, (0.4, 0.4), (0.6, 0.5));
    let shows = |r: &Rig| {
        let chrome = r.pad.chrome();
        let s = chrome.sheets.iter().find(|s| s.id == chrome.sheet).unwrap();
        (s.opacity, s.below)
    };
    let set = |r: &mut Rig, sheet: &str, rest: &str| {
        let cmd = json::from_str(&format!(r#"{{"do":"sheet_state","sheet":"{sheet}",{rest}}}"#)).unwrap();
        r.pad.command(cmd).is_ok()
    };
    let sheet = r.pad.chrome().sheet;
    assert_eq!(shows(&r), (1.0, 1.0));
    assert!(set(&mut r, &sheet, r#""below":0.35"#));
    assert_eq!(shows(&r), (1.0, 0.35));
    assert!(set(&mut r, &sheet, r#""opacity":0.0,"below":0.0"#));
    assert_eq!(shows(&r), (0.0, 0.0));
    assert!(!set(&mut r, &sheet, r#""below":1.5"#));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(shows(&r), (1.0, 0.35), "one step brings both back");
    let read = ludwig_book::model::Book::from_json(&r.pad.book().to_json()).unwrap();
    assert_eq!(read.sheet(r.pad.active_sheet()).unwrap().head.below, 0.35, "it is saved");
    let drawing = live(&r)[0].head.meta.id.clone();
    assert!(!set(&mut r, &drawing, r#""below":0.5"#));
}

/// The light on a sketch comes from where its sun is put: one step brings it back, a copy has it too, and it is saved.
#[test]
fn the_sun_of_a_sketch_is_put_where_one_wants_it() {
    let mut r = ludwig();
    r.cmd(r#"{"do":"pick","tool":"oil"}"#);
    stroke(&mut r, (0.4, 0.4), (0.6, 0.5));
    let id = r.pad.active_sheet().clone();
    let sun = |r: &Rig, id: &SheetId| r.pad.book().sheet(id).unwrap().head.sun;
    assert!(!r.pad.book().to_json().contains(r#""sun""#), "the usual one is not written");
    let put = |r: &mut Rig, sun: &str| {
        let cmd = format!(r#"{{"do":"sheet_state","sheet":"{}","sun":{sun}}}"#, id.0);
        r.pad.command(json::from_str(&cmd).unwrap()).is_ok()
    };
    assert!(put(&mut r, "[-45,30]"));
    assert_eq!(sun(&r, &id), [315.0, 30.0]);
    let read = ludwig_book::model::Book::from_json(&r.pad.book().to_json()).unwrap();
    assert_eq!(read.sheet(&id).unwrap().head.sun, [315.0, 30.0], "it is saved");
    for odd in ["[0,5]", "[0,90]"] {
        assert!(!put(&mut r, odd), "{odd}");
    }
    r.cmd(&format!(r#"{{"do":"copy_sketch","sheet":"{}"}}"#, id.0));
    let copy = r.pad.active_sheet().clone();
    assert!(copy != id && sun(&r, &copy) == [315.0, 30.0]);
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(sun(&r, &id), [135.0, 45.0]);
}

/// Each layer of a sketch has its paint for itself: the eraser rubs all that the hand comes to, but for what is locked, and says so.
#[test]
fn the_eraser_rubs_the_chalk_of_every_layer_that_is_not_locked() {
    let mut r = ludwig();
    r.cmd(r#"{"do":"pick","tool":"chalk"}"#);
    for layer in ["Low", "Kept", "Top"] {
        if r.pad.active_sheet() != &live(&r)[0].id() {
            r.cmd(&format!(r#"{{"do":"new_layer","name":"{layer}"}}"#));
        }
        stroke(&mut r, (0.3, 0.5), (0.7, 0.5));
    }
    let marks = |r: &Rig| -> Vec<(bool, Option<String>)> {
        let sheet = r.pad.book().sheet(r.pad.active_sheet()).unwrap();
        sheet.live().map(|i| (i.rubs, i.on.as_ref().map(|on| on.layer.0.clone()))).collect()
    };
    let was = marks(&r);
    let [(false, low), (false, Some(kept)), (false, Some(top))] = &was[..] else { panic!("{was:?}") };
    assert!(low.as_ref() != Some(kept) && kept != top);
    r.cmd(&format!(r#"{{"do":"set_layer","layer":"{kept}","locked":true}}"#));
    r.cmd(r#"{"do":"pick","tool":"eraser"}"#);
    stroke(&mut r, (0.5, 0.4), (0.5, 0.6));
    let rubs: Vec<_> = marks(&r).into_iter().filter(|m| m.0).map(|m| m.1).collect();
    assert_eq!(rubs, [low.clone(), Some(top.clone())]);
    let said = r.pad.chrome().notice.as_ref().map(|n| n.text.clone()).unwrap_or_default();
    assert!(said.contains("Kept") && said.contains("locked"), "{said}");
    r.cmd(r#"{"do":"undo"}"#);
    assert!(marks(&r).iter().all(|m| !m.0), "one undo takes the rubber back from both");
}

/// 7.8: the picture kept behind a sketch over the model says when a solid changed after it, and a new one is as old as the model again.
#[test]
fn a_picture_behind_says_that_the_model_changed_since() {
    let mut r = framed();
    r.cmd(r#"{"do":"resize","width":800,"height":600}"#);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    let on =
        |r: &Rig| r.pad.chrome().sheets.iter().filter_map(|s| s.behind.as_ref()).map(|b| b.old).collect::<Vec<_>>();
    let def = Definition {
        name: "Frame".into(),
        of: SheetId("frame".into()),
        outline: ItemId("outline".into()),
        holes: vec![],
        how: How::Depth(90.0),
        places: vec![Frame::plan(Default::default())].into(),
        with: vec![],
        finish: Default::default(),
        halves: vec![],
        about: Default::default(),
    };
    commit(&mut r, vec![Edit::AddPart { id: PartId("frame".into()), def }]);
    over(&mut r, CAMERA, 1.0, "");
    let sketch = r.pad.active_sheet().clone();
    r.pad.command(keep(&r, &sketch, 'a')).unwrap();
    assert_eq!(on(&r), [false]);
    r.pad.tick(r.t + 5_000.0);
    let gone = r.pad.call("delete_solid", &json::parse(r#"{"parts":["Frame"]}"#).unwrap(), vec![]).unwrap();
    let (base, id) = (gone.base, gone.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
    assert_eq!(on(&r), [true], "the frame went after it");
    r.pad.command(keep(&r, &sketch, 'b')).unwrap();
    assert_eq!(on(&r), [false]);
}
