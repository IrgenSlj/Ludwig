//! The title block by hand (D1b): its words come from the sheet's settings, the chrome shows them there with what
//! another sheet lends, and the strip on the page is not an item to pick, rub out or count.

use crate::rig::Rig;
use ludwig_book::cache::Cache;
use ludwig_book::json;
use ludwig_book::model::Body;
use ludwig_book::title::Title;
use ludwig_book::{Point2, Vec2};
use ludwig_sketchbook::pad::SheetView;
use ludwig_sketchbook::scene::Scene;

fn paper() -> Rig {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"look","sheet":"sheet-1","format":"A4"}"#);
    r
}

fn view(r: &Rig, at: usize) -> SheetView {
    r.pad.chrome().sheets.into_iter().nth(at).unwrap()
}

fn title(json: &str) -> Title {
    json::from_str(json).unwrap()
}

fn notice(r: &Rig) -> Option<String> {
    r.pad.chrome().notice.map(|n| n.text)
}

#[test]
fn the_settings_show_what_was_typed_and_what_is_lent() {
    let mut r = paper();
    assert_eq!(view(&r, 0).title, None);
    r.cmd(r#"{"do":"title","sheet":"sheet-1","title":{"studio":"North","number":"1"}}"#);
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Sheet 2"}"#);
    let second = view(&r, 1).id;
    r.cmd(&format!(r#"{{"do":"title","sheet":"{second}","title":{{"number":"2"}}}}"#));
    let own = title(r#"{"number":"2"}"#);
    assert_eq!(view(&r, 1).title, Some([own, title(r#"{"studio":"North","number":"2"}"#)]));
    let chrome = json::to_string(&r.pad.chrome());
    assert!(chrome.contains(r#""title":[{"number":"2"},{"studio":"North","number":"2"}]"#), "{chrome}");
    r.cmd(&format!(r#"{{"do":"title","sheet":"{second}","title":null}}"#));
    assert_eq!(view(&r, 1).title, None);
    r.cmd(r#"{"do":"undo"}"#);
    assert!(view(&r, 1).title.is_some(), "one undo");
    let trace = r#"{"do":"title","sheet":"gone","title":{}}"#;
    assert!(r.pad.command(json::from_str(trace).unwrap()).is_err());
}

#[test]
fn words_the_lettering_lacks_are_kept_and_told() {
    let mut r = paper();
    r.cmd(r#"{"do":"title","sheet":"sheet-1","title":{"project":"House"}}"#);
    assert_eq!(notice(&r), None);
    r.cmd(r#"{"do":"title","sheet":"sheet-1","title":{"project":"家"}}"#);
    assert!(notice(&r).unwrap().contains("the lettering lacks a character"));
    assert_eq!(view(&r, 0).title.unwrap()[0], title(r#"{"project":"家"}"#));
    // The drawing's name is the sheet's, so a new one is looked at too.
    let mut r = paper();
    r.cmd(r#"{"do":"title","sheet":"sheet-1","title":{}}"#);
    r.cmd(r#"{"do":"rename_sheet","sheet":"sheet-1","name":"家"}"#);
    assert!(notice(&r).unwrap().contains("the lettering lacks a character"));
}

/// A line drawn over the strip can be picked and rubbed out; the strip under it stays.
#[test]
fn the_strip_is_no_item() {
    let mut r = paper();
    r.cmd(r#"{"do":"title","sheet":"sheet-1","title":{"number":"1"}}"#);
    let strip = |r: &Rig| ludwig_book::title::items(r.pad.book(), &r.pad.book().sheets[0]);
    let was = strip(&r);
    let Body::Path(frame) = &was[0].body else { panic!("its frame") };
    let on = |r: &Rig, q: Point2| r.pad.viewport().to_screen(q);
    // The strip's middle to the middle of the screen.
    let off = Point2::new(400.0, 300.0) - on(&r, frame.path.start() + Vec2::new(90.0, 17.0));
    r.cmd(&format!(r#"{{"do":"pan_view","dx":{},"dy":{}}}"#, off.x, off.y));
    let (from, across) = (on(&r, frame.path.start()), on(&r, frame.path.start() + Vec2::new(180.0, 34.0)));
    assert!(from.x > 0.0 && across.x < 800.0 && across.y > 0.0 && from.y < 600.0, "it is on the screen");
    let (left, right) = ((from.x - 5.0, from.y + 5.0), (across.x + 5.0, across.y - 5.0));
    for tool in ["select", "eraser"] {
        r.cmd(r#"{"do":"pick","tool":"pen"}"#);
        r.drag((from.x + 20.0, from.y - 8.0), (across.x - 20.0, across.y + 8.0));
        assert_eq!(r.items(), 1);
        r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
        r.drag(left, right);
        if tool == "select" {
            assert_eq!(r.pad.chrome().status.selected, 1);
            r.cmd(r#"{"do":"delete"}"#);
        }
        assert_eq!(r.items(), 0, "{tool}");
        assert_eq!(strip(&r), was);
    }
}

#[test]
fn the_scene_sends_only_the_words_that_changed() {
    let mut r = paper();
    r.cmd(r#"{"do":"title","sheet":"sheet-1","title":{"number":"1","date":"May"}}"#);
    let (mut scene, mut cache, on) = (Scene::new(), Cache::default(), r.pad.active_sheet().clone());
    scene.sync(r.pad.book(), &on, &mut cache);
    assert!(scene.take().upserts.len() > 12);
    scene.sync(r.pad.book(), &on, &mut cache);
    assert!(scene.take().is_empty());
    r.cmd(r#"{"do":"title","sheet":"sheet-1","title":{"number":"2","date":"May"}}"#);
    scene.sync(r.pad.book(), &on, &mut cache);
    let next = scene.take();
    assert_eq!((next.upserts.len(), next.removes.len()), (1, 0));
    // Taken off, all of it goes.
    r.cmd(r#"{"do":"title","sheet":"sheet-1","title":null}"#);
    scene.sync(r.pad.book(), &on, &mut cache);
    assert!(scene.take().removes.len() > 12);
}
