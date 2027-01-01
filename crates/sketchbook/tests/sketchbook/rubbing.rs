//! The eraser on chalk (7.1): it rubs as on paper, so the strokes stay and a rubber's stroke lies over them.

use crate::rig::Rig;
use ludwig_book::cache::Derived;
use ludwig_book::dry::Dry;
use ludwig_book::model::{Body, Item};
use ludwig_book::paint::{Geom, Part};

/// Two strokes of chalk and one of a pen, one below the other.
fn drawn() -> Rig {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"chalk"}"#);
    r.drag((200.0, 200.0), (500.0, 200.0));
    r.drag((200.0, 300.0), (500.0, 300.0));
    r.cmd(r#"{"do":"pick","tool":"pen"}"#);
    r.drag((200.0, 400.0), (500.0, 400.0));
    r.settle();
    r
}

fn live(r: &Rig) -> Vec<Item> {
    r.pad.book().sheet(r.pad.active_sheet()).unwrap().live().cloned().collect()
}

fn rubbers(parts: &[Part]) -> Vec<Dry> {
    parts.iter().filter_map(|p| if let Geom::Dry(d) = &p.geom { Some(d.clone()) } else { None }).collect()
}

#[test]
fn it_rubs_chalk_and_deletes_ink_as_one_step() {
    for (tool, left, wide) in [("eraser", 2, 12.0), ("circle_eraser", 4, 24.0)] {
        let mut r = drawn();
        let was = live(&r);
        r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
        r.pad.take_scene();
        r.down(350.0, 150.0);
        r.mv(350.0, 160.0);
        assert!(rubbers(&r.pad.take_scene().draft.unwrap().parts).is_empty(), "nothing to rub yet");
        for y in [180.0, 230.0, 280.0, 330.0, 380.0, 430.0] {
            r.mv(350.0, y);
        }
        let draft = r.pad.take_scene().draft.unwrap();
        let [shown] = &rubbers(&draft.parts)[..] else { panic!("{tool}: one rubber shows at once") };
        assert!(shown.rubs() && draft.hidden.len() == 1, "{tool}: and the ink is hidden");
        r.up(350.0, 430.0);
        r.settle();
        let now = live(&r);
        assert_eq!(now[..2], was[..2], "{tool}: the chalk is as it was");
        let rubs: Vec<_> = now.iter().filter(|i| i.rubs).collect();
        assert_eq!((now.len(), rubs.len()), (left + 1, 1), "{tool}");
        let laid = rubbers(&Derived::of(r.pad.book(), rubs[0]).parts);
        let px = laid[0].width * 96.0 / 25.4;
        assert!((px - wide).abs() < 1e-6, "{tool}: as wide as its block: {px}");
        r.cmd(r#"{"do":"undo"}"#);
        let all = |items: &[Item]| items.iter().map(|i| (i.meta.id.clone(), i.body.clone())).collect::<Vec<_>>();
        assert_eq!(all(&live(&r)), all(&was), "{tool}: one undo brings all back");
    }
}

#[test]
fn it_leaves_nothing_where_no_chalk_is_and_a_click_goes_through_it() {
    let mut r = drawn();
    r.cmd(r#"{"do":"pick","tool":"eraser"}"#);
    r.drag((600.0, 100.0), (600.0, 500.0));
    r.settle();
    assert_eq!(live(&r).len(), 3);
    r.drag((350.0, 150.0), (350.0, 250.0));
    r.settle();
    assert_eq!(live(&r).len(), 4);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.click(350.0, 230.0);
    r.settle();
    assert_eq!(r.pad.chrome().status.selected, 0, "nobody sees a rubber's stroke, so nobody picks it");
    r.click(350.0, 200.0);
    r.settle();
    r.cmd(r#"{"do":"delete"}"#);
    let now = live(&r);
    assert!(now.len() == 3 && now.iter().any(|i| i.rubs), "the chalk under it is picked");
}

/// What a window leaves of chalk keeps its place, or it would lie over what rubbed it.
#[test]
fn a_window_cuts_chalk_and_the_rubbed_place_stays_rubbed() {
    let mut r = drawn();
    r.cmd(r#"{"do":"pick","tool":"eraser"}"#);
    r.drag((300.0, 150.0), (300.0, 250.0));
    r.cmd(r#"{"do":"pick","tool":"window_eraser"}"#);
    r.drag((450.0, 320.0), (400.0, 180.0));
    r.settle();
    let now = live(&r);
    let kept = |i: &Item| if let Body::Stroke(s) = &i.body { s.kept.len() } else { 0 };
    let all: Vec<_> = now.iter().map(|i| (i.rubs, kept(i))).collect();
    assert_eq!(all, [(false, 2), (false, 2), (false, 0), (true, 0)], "two cut, each where it lay");
}
