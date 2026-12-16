//! Match properties (H6): a tap takes an item's style, taps on others give it, one edit each.

mod rig;

use ludwig_sketchbook::hatch::Pattern;
use ludwig_sketchbook::model::{Body, Colour, Fill, Item, Outline};
use rig::Rig;

const RED: Colour = Colour(0xa8_4a2c);

fn items(r: &Rig) -> Vec<Item> {
    r.pad.book().sheet(r.pad.active_sheet()).unwrap().live().cloned().collect()
}

fn tap(r: &mut Rig, x: f64, y: f64) {
    r.click(x, y);
    r.settle();
}

fn square(r: &mut Rig, x: f64, y: f64) {
    r.down(x, y);
    for (dx, dy) in [(60.0, 0.0), (100.0, 0.0), (100.0, 60.0), (100.0, 100.0), (0.0, 100.0)] {
        r.mv(x + dx, y + dy);
    }
    r.up(x, y + 100.0);
    r.settle();
}

#[test]
fn a_tap_takes_a_style_and_each_tap_gives_it_as_one_undo_step() {
    let mut r = Rig::new();
    r.cmd(r##"{"do":"style","colour":"#a84a2c","dash":"dashed"}"##);
    r.drag((100.0, 100.0), (300.0, 100.0));
    r.cmd(r#"{"do":"style","colour":"medium","dash":"solid"}"#);
    r.drag((100.0, 200.0), (300.0, 200.0));
    r.drag((100.0, 300.0), (300.0, 300.0));
    r.settle();
    r.cmd(r#"{"do":"pick","tool":"match"}"#);
    tap(&mut r, 200.0, 100.0);
    tap(&mut r, 200.0, 200.0);
    tap(&mut r, 200.0, 300.0);
    let [a, b, c] = <[Item; 3]>::try_from(items(&r)).unwrap();
    assert_eq!((b.colour, b.dash), (a.colour, a.dash), "given");
    assert_eq!((c.colour, c.dash), (Some(RED), a.dash), "and given again");
    r.cmd(r#"{"do":"undo"}"#);
    let after = items(&r);
    assert_eq!(after[1].colour, Some(RED), "one undo takes back one tap");
    assert_eq!(after[2].colour, None);
}

#[test]
fn a_tap_on_empty_paper_or_on_the_source_lets_the_style_go() {
    let mut r = Rig::new();
    r.cmd(r##"{"do":"style","colour":"#a84a2c"}"##);
    r.drag((100.0, 100.0), (300.0, 100.0));
    r.cmd(r#"{"do":"style","colour":"medium"}"#);
    r.drag((100.0, 200.0), (300.0, 200.0));
    r.settle();
    r.cmd(r#"{"do":"pick","tool":"match"}"#);
    tap(&mut r, 200.0, 100.0);
    tap(&mut r, 600.0, 500.0); // let go
    tap(&mut r, 200.0, 200.0); // takes the plain one
    tap(&mut r, 200.0, 100.0); // gives it to the red one
    assert!(items(&r).iter().all(|i| i.colour.is_none()));
    tap(&mut r, 200.0, 200.0); // the source again: let go
    r.cmd(r##"{"do":"style","colour":"#a84a2c"}"##); // no selection: only the pad's style
    tap(&mut r, 200.0, 100.0); // takes
    tap(&mut r, 200.0, 200.0); // gives: same style, no edit
    assert!(items(&r).iter().all(|i| i.colour.is_none()));
}

#[test]
fn a_hatch_gives_its_pattern_to_a_hatch_and_never_its_outline_to_a_stroke() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"hatch"}"#);
    r.cmd(r#"{"do":"style","pattern":"cross"}"#);
    square(&mut r, 100.0, 100.0);
    r.cmd(r#"{"do":"style","pattern":"dots","outline":"none"}"#);
    square(&mut r, 400.0, 100.0);
    r.cmd(r#"{"do":"pick","tool":"pencil"}"#);
    r.drag((100.0, 400.0), (300.0, 400.0));
    r.settle();
    r.cmd(r#"{"do":"pick","tool":"match"}"#);
    tap(&mut r, 150.0, 150.0);
    tap(&mut r, 450.0, 150.0);
    tap(&mut r, 200.0, 400.0);
    let all = items(&r);
    let Body::Hatch(h) = &all[1].body else { panic!("a hatch") };
    assert_eq!((&h.fill, all[1].outline), (&Fill::Pattern(Pattern::Cross), Outline::Ink(None)), "pattern and outline");
    assert!(matches!(all[2].body, Body::Stroke(_)));
    assert_eq!(all[2].outline, Outline::None);
    assert_eq!(all[2].size, all[0].size, "a hatch's line size goes to a stroke");
}
