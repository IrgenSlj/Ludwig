//! The spray can on the pad (7.2): a hand that rests goes on spraying, each press is a mark of its own, and the page gets the book's numbers.

use crate::rig::Rig;
use crate::sticks::{dry, kept, sent};
use ludwig_book::model::Body;
use ludwig_paint::ask::Runs;
use ludwig_paint::grain::Grain;
use ludwig_paint::run::Run;
use ludwig_paint::stick::Kind;
use ludwig_sketchbook::taps::Pointer;

fn can() -> Rig {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"spray"}"#);
    r
}

#[test]
fn a_hand_that_rests_goes_on_spraying() {
    for pointer in [Pointer::Mouse, Pointer::Pen, Pointer::Touch] {
        let mut r = can();
        r.pointer = pointer;
        r.down(200.0, 300.0);
        r.wait(50.0);
        let mut so_far = Vec::new();
        for _ in 0..20 {
            assert!(r.wait(50.0).tick, "{pointer:?}: it asks for the next one");
            let way = dry(&r.pad.take_scene().draft.expect("the cloud grows").parts).0.ways.remove(0);
            assert!(way.len() > so_far.len() && way.starts_with(&so_far), "{pointer:?}: what lies there stays");
            so_far = way;
        }
        r.up(200.0, 300.0);
        let [(cloud, _)] = &kept(&r)[..] else { panic!("{pointer:?}: one cloud, and at once") };
        let way = &cloud.ways[0];
        assert!(way.starts_with(&so_far) && way.last().unwrap().t >= 950.0, "{pointer:?}: {way:?}");
        assert!(way.windows(2).all(|n| n[0].t <= n[1].t));
    }
}

#[test]
fn two_quick_presses_are_two_clouds_and_the_can_is_let_go() {
    let mut r = can();
    r.click(200.0, 300.0);
    r.click(200.0, 300.0);
    r.settle();
    assert_eq!(kept(&r).len(), 2);
    r.pad.take_scene();
    r.mv(300.0, 300.0);
    assert!(r.pad.take_scene().draft.is_none_or(|d| d.parts.is_empty()), "no cloud follows a hand that does not press");
}

/// What leans down the screen leans down the sheet, whose y goes up. A pencil's tilt is kept as before, without its way.
#[test]
fn a_can_held_askew_leans_on_the_sheet_as_on_the_screen() {
    let mut r = can();
    (r.pointer, r.askew) = (Pointer::Pen, [60.0, 90.0]);
    r.drag((200.0, 300.0), (400.0, 300.0));
    let (cloud, _) = kept(&r).remove(0);
    let lean = cloud.ways[0].last().unwrap().lean;
    assert!((lean.y + 0.7).abs() < 0.01 && lean.x.abs() < 1e-6, "{lean:?}");
    let ways = |r: &Rig| {
        let strokes = r.pad.book().sheets.iter().flat_map(|s| &s.items).filter_map(|i| match &i.body {
            Body::Stroke(s) => Some(&s.samples),
            _ => None,
        });
        strokes.flatten().filter(|s| s.toward_deg == 270.0).count()
    };
    assert_eq!(ways(&r), 12, "each point: the press, ten moves and the end");
    r.cmd(r#"{"do":"pick","tool":"chalk"}"#);
    r.drag((200.0, 400.0), (400.0, 400.0));
    r.settle();
    assert!(kept(&r)[1].0.ways[0].iter().all(|n| n.lean.x == 0.0 && n.lean.y == 0.0));
    assert_eq!(ways(&r), 12, "chalk keeps none");
}

#[test]
fn a_cloud_is_the_same_in_the_page_to_the_bit() {
    let mut r = can();
    r.pointer = Pointer::Pen;
    r.drag((200.0, 300.0), (500.0, 320.0));
    r.cmd(r##"{"do":"style","colour":"#3266c4"}"##);
    r.drag((300.0, 200.0), (350.0, 450.0));
    r.settle();
    let all = kept(&r);
    let paper = Grain::ALL.iter().position(|g| *g == Grain::FINE).unwrap() as u32;
    let mut question: Vec<u8> = [1, paper, 0, 2].into_iter().flat_map(u32::to_le_bytes).collect();
    all.iter().for_each(|(d, colour)| question.extend(sent(d, *colour)));
    let mut page = Runs::default();
    page.show(&question).expect("the module reads what the painter hands on");
    let mut own = Run::new(Grain::FINE);
    own.show(0, &all.iter().map(|(d, colour)| d.mark(Kind::Spray, *colour)).collect::<Vec<_>>());
    assert!(own.surface().places().count() > 10);
    for at in own.surface().places() {
        assert!(page.tile(1, at).unwrap() == own.surface().picture(at), "{at:?}");
    }
}
