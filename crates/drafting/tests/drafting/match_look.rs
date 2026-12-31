//! Match in three places (V188): the key that stands alone sets what is drawn from then on, the layer too; the key under a tool's
//! values sets those; the key in a colour's window sets that colour. Each sets what it says and nothing else.

use crate::rig::Rig;
use crate::rig::framed::commit;
use crate::rig::p;
use ludwig_book::edit::Edit;
use ludwig_book::json;
use ludwig_book::layer::{LayerId, Own};
use ludwig_book::model::{Item, ItemId};
use ludwig_book::pen::{Colour, Dash, Outline, Pen, Size};
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::tool::catalogue::Catalogue;

/// Two lines on two layers; the upper one, on Walls, is dashed and red of its own. New lines go on Chairs.
fn rig() -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    r.cmd(r#"{"do":"new_figure","name":"Plan"}"#);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    for (y, layer) in [(1000, "Walls"), (0, "Chairs")] {
        call(&mut r, "line", &format!(r#"{{"refs":[[0,{y}],[3000,{y}]]}}"#));
        let id = last(&r).meta.id.clone();
        call(&mut r, "layer", &format!(r#"{{"layer":"{layer}","kind":"furniture","items":["{id}"]}}"#));
    }
    let of = r.sheet().live().next().unwrap();
    let (id, layer) = (ItemId(of.meta.id.clone()), of.on.as_ref().unwrap().layer.clone());
    let pen = Pen { colour: Some(Colour(0xc1_3c_3b)), dash: Dash::Dashed, size: Size::new(0.9).unwrap(), ..of.pen() };
    let own = Own { weight: true, dash: true, colour: true };
    let sheet = r.sheet().id();
    commit(
        &mut r,
        vec![
            Edit::Lay { sheet: sheet.clone(), id: id.clone(), layer: Some(layer), own },
            Edit::Restyle { sheet, id, pen },
        ],
    );
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    r
}

fn call(r: &mut Rig, id: &str, data: &str) {
    let made = r.pad.call(id, &json::parse(data).unwrap(), vec![]).unwrap();
    let (base, id) = (made.base, made.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
}

fn last(r: &Rig) -> &Item {
    r.sheet().live().last().unwrap()
}

fn wall(r: &Rig) -> Pen {
    r.pad.book().pen(r.sheet().live().next().unwrap())
}

fn layer(i: &Item) -> Option<LayerId> {
    i.on.as_ref().map(|on| on.layer.clone())
}

fn line(r: &mut Rig) {
    r.cmd(r#"{"do":"run","id":"line"}"#);
    r.pick(p(500.0, 300.0));
    r.pick(p(1500.0, 300.0));
    r.cmd(r#"{"do":"finish"}"#);
}

fn values(p: Pen) -> (Size, Dash, Option<Colour>) {
    (p.size, p.dash, p.colour)
}

#[test]
fn the_key_that_stands_alone_sets_what_is_drawn_next_and_its_layer() {
    let mut r = rig();
    r.cmd(r#"{"do":"run","id":"match"}"#);
    r.pick(p(1500.0, 1000.0));
    assert_eq!(r.sheet().live().count(), 2);
    line(&mut r);
    let (new, first) = (last(&r), r.sheet().live().next().unwrap());
    assert_eq!(layer(new), layer(first));
    assert_eq!(values(r.pad.book().pen(new)), values(wall(&r)));
    // It gives the look to others as before.
    r.cmd(r#"{"do":"run","id":"match"}"#);
    r.pick(p(2500.0, 1000.0));
    r.pick(p(2500.0, 0.0));
    let second = r.sheet().live().nth(1).unwrap();
    assert_eq!(layer(second), layer(r.sheet().live().next().unwrap()));
    assert_eq!(values(r.pad.book().pen(second)), values(wall(&r)));
}

#[test]
fn the_key_under_a_tools_values_sets_those_and_the_line_in_progress_goes_on() {
    let mut r = rig();
    r.cmd(r#"{"do":"run","id":"line"}"#);
    r.pick(p(500.0, 300.0));
    let was = r.pad.chrome().layers.unwrap().picked;
    r.cmd(r#"{"do":"like","on":true,"of":"tool"}"#);
    assert!(r.pad.chrome().talk.wants.contains("copy from"), "{}", r.pad.chrome().talk.wants);
    r.pick(p(1500.0, 600.0));
    assert!(r.pad.chrome().likes.is_some(), "nothing lies there, so it goes on waiting");
    r.pick(p(1500.0, 1000.0));
    assert!(r.pad.chrome().likes.is_none());
    assert_eq!(values(r.pad.style().pen), values(wall(&r)));
    assert_eq!(r.pad.chrome().layers.unwrap().picked, was, "the layer stays");
    r.pick(p(1500.0, 300.0));
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!(r.sheet().live().count(), 3, "one line of two points");
    assert_eq!(values(r.pad.book().pen(last(&r))), values(wall(&r)));
}

#[test]
fn the_key_in_a_colours_window_sets_that_colour_alone() {
    let mut r = rig();
    r.cmd(r#"{"do":"run","id":"line"}"#);
    let was = r.pad.style().pen;
    r.cmd(r#"{"do":"like","on":true,"of":"colour"}"#);
    r.pick(p(1500.0, 1000.0));
    assert_eq!(r.pad.style().pen, Pen { colour: wall(&r).colour, ..was });
    r.cmd(r#"{"do":"run","id":"hatch"}"#);
    let was = r.pad.style().pen;
    r.cmd(r#"{"do":"like","on":true,"of":"outline"}"#);
    r.pick(p(1500.0, 1000.0));
    assert_eq!(r.pad.style().pen, Pen { outline: Outline::Ink(wall(&r).colour), ..was });
}

#[test]
fn escape_lets_it_go_and_what_is_selected_takes_the_look() {
    let mut r = rig();
    r.cmd(r#"{"do":"run","id":"line"}"#);
    r.cmd(r#"{"do":"like","on":true,"of":"tool"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!((r.pad.chrome().likes, r.pad.chrome().tool), (None, "line"), "the tool stays in hand");
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.pick(p(1500.0, 0.0));
    let pen = r.pad.style().pen;
    r.cmd(r#"{"do":"like","on":true,"of":"tool"}"#);
    assert!(r.pad.chrome().status.likens);
    r.pick(p(1500.0, 1000.0));
    assert_eq!(values(r.pad.book().pen(r.sheet().live().nth(1).unwrap())), values(wall(&r)));
    assert_eq!(r.pad.style().pen, pen, "and the pen stays");
}

/// A value set in the middle of a line was the next line's.
#[test]
fn a_line_has_the_look_that_is_set_when_it_is_laid() {
    let mut r = rig();
    r.cmd(r#"{"do":"run","id":"polyline"}"#);
    r.pick(p(500.0, 300.0));
    r.pick(p(1500.0, 300.0));
    r.cmd(r##"{"do":"style","dash":"dashed","colour":"#112233"}"##);
    r.pick(p(1500.0, 600.0));
    r.cmd(r#"{"do":"finish"}"#);
    let pen = r.pad.book().pen(last(&r));
    assert_eq!((pen.dash, pen.colour), (Dash::Dashed, Some(Colour(0x11_22_33))));
}
