//! Paper tape by hand (7.1): a drag lays it, a tap takes it off, and the marks between stay off what lay under it.

use crate::rig::Rig;
use ludwig_book::model::{Body, Fill, Hatch, Item};
use ludwig_book::paint::{Geom, Part};
use ludwig_book::tape::Tape;

fn live(r: &Rig) -> Vec<Item> {
    r.pad.book().sheet(r.pad.active_sheet()).unwrap().live().cloned().collect()
}

/// Of each item from the bottom up: a strip that lies there, one taken off, or a mark.
fn kinds(r: &Rig) -> String {
    let one = |i: &Item| match &i.body {
        Body::Hatch(Hatch { fill: Fill::Tape(Tape::Lies), .. }) => 't',
        Body::Hatch(Hatch { fill: Fill::Tape(Tape::Off), .. }) => 'o',
        _ => 'm',
    };
    live(r).iter().map(one).collect()
}

fn pick(r: &mut Rig, tool: &str) {
    r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
}

/// An upright tape and a stroke of `tool` across it.
fn taped(tool: &str) -> Rig {
    let mut r = Rig::new();
    pick(&mut r, "tape");
    r.drag((350.0, 100.0), (350.0, 400.0));
    pick(&mut r, tool);
    r.drag((200.0, 250.0), (500.0, 250.0));
    r.settle();
    r
}

fn clipped(parts: &[Part]) -> bool {
    parts.iter().any(|p| match &p.geom {
        Geom::Clip(_) => true,
        Geom::Dry(d) => !d.spares.is_empty(),
        _ => false,
    })
}

#[test]
fn a_tap_takes_it_off_and_what_came_over_it_stays_off_the_place() {
    for tool in ["pen", "chalk"] {
        let mut r = Rig::new();
        pick(&mut r, "tape");
        r.drag((350.0, 100.0), (350.0, 400.0));
        let Body::Hatch(h) = &live(&r)[0].body else { panic!("a strip") };
        let wide = h.boundary[0].distance(h.boundary[3]) * 96.0 / 25.4;
        assert!((wide - 45.0).abs() < 1e-6, "{wide} px");

        // The stroke on its way stays off already.
        pick(&mut r, tool);
        r.down(200.0, 250.0);
        r.mv(400.0, 250.0);
        r.pad.take_scene();
        r.mv(500.0, 250.0);
        assert!(clipped(&r.pad.take_scene().draft.unwrap().parts), "{tool}");
        r.up(500.0, 250.0);
        r.settle();
        assert!(r.pad.take_scene().upserts.iter().any(|u| clipped(&u.parts)), "{tool}");

        pick(&mut r, "tape");
        r.click(350.0, 150.0);
        r.settle();
        assert_eq!(kinds(&r), "tmo", "{tool}");
        let sent = r.pad.take_scene().upserts;
        assert!(sent.iter().any(|u| u.parts.is_empty()), "{tool}: the strip shows no more");
        assert!(!sent.iter().any(|u| clipped(&u.parts)), "{tool}: the stroke is as it was, so it is not sent again");

        pick(&mut r, tool);
        r.drag((200.0, 300.0), (500.0, 300.0));
        r.settle();
        assert!(!r.pad.take_scene().upserts.iter().any(|u| clipped(&u.parts)), "{tool}: what comes later is whole");
        r.cmd(r#"{"do":"undo"}"#);
        r.cmd(r#"{"do":"undo"}"#);
        assert_eq!(kinds(&r), "tm", "{tool}: one undo, and it lies there again");
    }
}

#[test]
fn nothing_over_it_and_it_is_deleted_and_bare_paper_is_no_tape() {
    let mut r = Rig::new();
    pick(&mut r, "tape");
    r.drag((350.0, 100.0), (350.0, 400.0));
    r.click(600.0, 150.0);
    r.settle();
    assert_eq!(kinds(&r), "t");
    r.click(350.0, 150.0);
    r.settle();
    assert_eq!(kinds(&r), "");
}

#[test]
fn the_eraser_and_delete_take_it_off_and_one_that_is_off_is_not_picked() {
    let mut r = taped("pen");
    pick(&mut r, "eraser");
    r.drag((350.0, 120.0), (350.0, 140.0));
    r.settle();
    assert_eq!(kinds(&r), "tmo");

    let mut r = taped("pen");
    pick(&mut r, "select");
    r.click(350.0, 150.0);
    r.settle();
    r.cmd(r#"{"do":"delete"}"#);
    assert_eq!(kinds(&r), "tmo");
    r.click(350.0, 150.0);
    r.settle();
    assert_eq!(r.pad.chrome().status.selected, 0, "there is nothing to pick");

    // A window takes all of it, and leaves nothing behind.
    r.drag((150.0, 50.0), (600.0, 450.0));
    r.settle();
    r.cmd(r#"{"do":"delete"}"#);
    assert_eq!(kinds(&r), "");
}

/// A stencil: a tap in a closed shape lays a card with that shape cut out of it, and a second tap takes the card off.
#[test]
fn a_tap_in_a_shape_lays_a_stencil_and_a_tap_on_it_takes_it_off() {
    for drawn in [true, false] {
        let mut r = Rig::new();
        if drawn {
            pick(&mut r, "stencil");
            r.down(300.0, 200.0);
            for (x, y) in [(400.0, 200.0), (400.0, 300.0), (300.0, 300.0), (300.0, 205.0)] {
                r.mv(x, y);
            }
            r.up(300.0, 202.0);
        } else {
            pick(&mut r, "line");
            for (x, y) in [(300.0, 200.0), (400.0, 200.0), (400.0, 300.0), (300.0, 300.0), (300.0, 200.0)] {
                r.click(x, y);
                r.settle();
            }
            pick(&mut r, "stencil");
            r.click(350.0, 250.0);
        }
        r.settle();
        let before = if drawn { "" } else { "m" };
        assert_eq!(kinds(&r), format!("{before}t"), "drawn round: {drawn}");
        let Body::Hatch(h) = &live(&r).last().unwrap().body.clone() else { panic!("a card") };
        assert!(h.holes.len() == 1 && h.holes[0].len() >= 4, "{h:?}");

        pick(&mut r, "spray");
        r.drag((200.0, 250.0), (500.0, 250.0));
        pick(&mut r, "stencil");
        r.click(350.0, 250.0);
        r.settle();
        assert_eq!(kinds(&r), format!("{before}tmo"));
        // What lies under a tape cannot be hatched as if the tape were a shape.
        r.click(600.0, 500.0);
        r.settle();
        assert_eq!(kinds(&r), format!("{before}tmo"));
    }
}
