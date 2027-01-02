//! The hatch's outline (H10) and the drawing values' shortcuts from the common design editors (A15): X, D, /, [ ],
//! the digits.

use crate::rig::Rig;
use ludwig_book::model::{Body, Colour, Item, Opacity, Outline, Size};
use ludwig_book::paint::{self, Geom};

const RED: Colour = Colour(0xa8_4a2c);

fn last(r: &Rig) -> Item {
    r.pad.book().sheet(r.pad.active_sheet()).unwrap().live().last().cloned().unwrap()
}

fn lasso(r: &mut Rig) {
    r.down(100.0, 100.0);
    for (x, y) in [(160.0, 100.0), (200.0, 100.0), (200.0, 160.0), (200.0, 200.0), (100.0, 200.0)] {
        r.mv(x, y);
    }
    r.up(100.0, 200.0);
    r.settle();
}

#[test]
fn a_new_hatch_is_outlined_in_its_medium_colour_and_a_stroke_never_is() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"hatch"}"#);
    lasso(&mut r);
    let h = last(&r);
    assert!(matches!(h.body, Body::Hatch(_)));
    assert_eq!(h.outline, Outline::Ink(None));
    let outlined = paint::item(&h, &[]);
    let bare = paint::item(&Item { outline: Outline::None, ..h.clone() }, &[]);
    assert!(outlined.len() > bare.len(), "the outline is drawn after the fill");
    assert!(matches!(outlined.last().unwrap().geom, Geom::Ink(_)));
    r.cmd(r#"{"do":"pick","tool":"pencil"}"#);
    r.drag((300.0, 300.0), (400.0, 320.0));
    assert!(matches!(last(&r).body, Body::Stroke(_)));
    assert_eq!(last(&r).outline, Outline::None, "only a hatch keeps an outline");
}

#[test]
fn the_keys_are_in_the_chrome_and_x_d_and_slash_set_fill_and_stroke() {
    let mut r = Rig::new();
    let keys = r.pad.chrome().keys;
    for (chord, id) in [("x", "swap_colours"), ("shift+d", "default_colours"), ("/", "no_stroke"), ("[", "smaller")] {
        assert!(keys.iter().any(|k| k.chord == chord && k.id == id && k.canvas), "{chord} runs {id}");
    }
    assert_eq!(keys.iter().filter(|k| k.id == "opacity").count(), 10, "one per digit");
    r.cmd(r#"{"do":"pick","tool":"hatch"}"#);
    r.cmd(r##"{"do":"style","colour":"#a84a2c"}"##);
    r.cmd(r#"{"do":"run","id":"swap_colours","key":"x"}"#);
    let pen = r.pad.style().pen;
    assert_eq!((pen.colour, pen.outline), (None, Outline::Ink(Some(RED))), "X trades them");
    r.cmd(r#"{"do":"run","id":"no_stroke"}"#);
    assert_eq!(r.pad.style().pen.outline, Outline::None);
    r.cmd(r#"{"do":"run","id":"swap_colours"}"#);
    assert_eq!(r.pad.style().pen.colour, None, "no stroke, nothing to trade");
    r.cmd(r##"{"do":"style","colour":"#a84a2c","outline":"#2b4c8c"}"##);
    r.cmd(r#"{"do":"run","id":"default_colours"}"#);
    let pen = r.pad.style().pen;
    assert_eq!((pen.colour, pen.outline), (None, Outline::Ink(None)), "D: the medium's own for both");
}

#[test]
fn a_selected_hatch_takes_x_as_one_edit_and_a_selected_stroke_ignores_the_stroke_colour() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"hatch"}"#);
    r.cmd(r##"{"do":"style","colour":"#a84a2c"}"##);
    lasso(&mut r);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.click(150.0, 150.0);
    assert_eq!(r.pad.chrome().status.selected, 1);
    r.cmd(r#"{"do":"run","id":"swap_colours"}"#);
    let h = last(&r);
    assert_eq!((h.colour, h.outline), (None, Outline::Ink(Some(RED))));
    r.cmd(r#"{"do":"undo"}"#);
    let h = last(&r);
    assert_eq!((h.colour, h.outline), (Some(RED), Outline::Ink(None)), "one undo step");

    let mut r = Rig::new();
    r.drag((100.0, 200.0), (300.0, 200.0));
    r.settle();
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.click(150.0, 200.0);
    let before = last(&r).meta.version;
    r.cmd(r##"{"do":"style","outline":"#2b4c8c"}"##);
    assert_eq!(last(&r).meta.version, before, "a stroke has no outline: no edit");
}

#[test]
fn digits_set_the_opacity_and_brackets_step_the_size_the_tool_reads() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"run","id":"opacity","key":"4"}"#);
    assert_eq!(r.pad.style().pen.opacity, Opacity::new(0.4).unwrap());
    r.wait(1000.0); // typed at once it would be 40 percent
    r.cmd(r#"{"do":"run","id":"opacity","key":"0"}"#);
    assert_eq!(r.pad.style().pen.opacity, Opacity::FULL, "0 is full");
    r.cmd(r#"{"do":"run","id":"opacity"}"#);
    assert_eq!(r.pad.style().pen.opacity, Opacity::FULL, "by id alone it changes nothing");
    let size = r.pad.style().pen.size;
    r.cmd(r#"{"do":"run","id":"larger"}"#);
    assert_eq!(r.pad.style().pen.size, size.step(true));
    r.cmd(r#"{"do":"run","id":"smaller"}"#);
    r.cmd(r#"{"do":"run","id":"smaller"}"#);
    assert_eq!(r.pad.style().pen.size, size.step(false));
    let top = Size::LADDER[Size::LADDER.len() - 1];
    assert_eq!(top.step(true), top, "the end stop stays");
}

#[test]
fn a_hatch_takes_no_colour_and_what_lies_in_it_is_picked() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"hatch"}"#);
    r.cmd(r##"{"do":"style","colour":"#a84a2c","outline":"none"}"##);
    lasso(&mut r);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.click(150.0, 150.0);
    r.cmd(r#"{"do":"style","colour":"none"}"#);
    let h = last(&r);
    assert_eq!(h.outline, Outline::Alone(Some(RED)), "the colour of the fill goes to the line");
    assert!(paint::item(&h, &[]).iter().all(|p| matches!(p.geom, Geom::Ink(_))));
    assert_eq!(r.pad.style().pen.outline, Outline::None, "the pen is not what is selected");
    r.cmd(r#"{"do":"style","outline":"none"}"#);
    assert_eq!(last(&r), h, "it is its outline alone");
    r.click(400.0, 400.0);
    r.click(150.0, 150.0);
    assert_eq!(r.pad.chrome().status.selected, 0, "nothing lies there");
    r.click(150.0, 100.0);
    assert_eq!(r.pad.chrome().status.selected, 1, "its line does");
    r.cmd(r#"{"do":"style","colour":"medium"}"#);
    let h = last(&r);
    assert_eq!((h.colour, h.outline), (None, Outline::Ink(Some(RED))), "a colour fills it again");
}
