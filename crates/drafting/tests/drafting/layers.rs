//! Layers in the tools (R2b): what is copied, cut or offset stays on its layer, and what a layer hides is not picked.

use crate::rig::{Rig, path};
use ludwig_book::edit::{self, Edit, History, Stamp};
use ludwig_book::json;
use ludwig_book::layer::{LayerDef, LayerId, Own};
use ludwig_book::model::{Item, ItemId};
use ludwig_book::pen::{Colour, Dash};
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::pad::{Command, Pad};
use ludwig_sketchbook::tool::catalogue::Catalogue;

const RED: Colour = Colour(0xc0_2020);

fn walls() -> LayerDef {
    let (name, colour) = ("Walls".into(), Some(RED));
    LayerDef { name, kind: None, weight: 50, dash: Dash::Dashed, colour, hidden: false, locked: false }
}

fn id() -> LayerId {
    LayerId("walls".into())
}

/// The rig with its wall and its arc on Walls, the wall in a solid line of its own.
fn rig() -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    let sheet = r.sheet().id();
    let own = Own { dash: true, ..Own::default() };
    let lay = |item: &str, own| Edit::Lay { sheet: sheet.clone(), id: ItemId(item.into()), layer: Some(id()), own };
    change(
        &mut r,
        vec![Edit::AddLayer { id: id(), def: walls() }, lay("wall", own), lay("beam", own), lay("arc", own)],
    );
    change(&mut r, vec![Edit::Lay { sheet, id: ItemId("beam".into()), layer: None, own: Own::default() }]);
    r
}

fn change(r: &mut Rig, edits: Vec<Edit>) {
    let mut book = r.pad.book().clone();
    edit::commit(&mut book, &mut History::default(), edits, Stamp { nonce: 5, at_ms: 5 }).unwrap();
    r.pad.command(Command::Load { book: book.to_json() }).unwrap();
}

fn call(pad: &mut Pad, row: &str, args: &str) {
    let made = pad.call(row, &json::from_str(args).unwrap(), vec![]).unwrap();
    let (base, id) = (made.base, made.id.clone());
    pad.commit_proposal(base, &id).unwrap();
}

/// Every new item lies on Walls, drawn as the wall is, and there are `n` of them.
fn all_on_walls(r: &Rig, n: usize, what: &str) {
    let book = r.pad.book();
    let wall = book.pen(r.sheet().item(&ItemId("wall".into())).unwrap());
    let drawn: Vec<Item> = r.drawn();
    assert_eq!(drawn.len(), n, "{what}");
    for item in &drawn {
        let on = item.on.as_ref().unwrap_or_else(|| panic!("{what} left its layer"));
        assert_eq!((&on.layer, on.own, book.pen(item)), (&id(), Own { dash: true, ..Own::default() }, wall), "{what}");
    }
}

#[test]
fn what_is_copied_cut_or_offset_stays_on_its_layer_with_what_is_its_own() {
    let cases = [
        ("copy", r#"{"items":["wall"],"base":[0,0],"target":[0,40]}"#),
        ("mirror", r#"{"items":["wall"],"base":[0,30],"target":[10,30],"copy":true}"#),
        ("offset", r#"{"item":"wall","side":"left","distance":10}"#),
    ];
    for (row, args) in cases {
        let mut r = rig();
        call(&mut r.pad, row, args);
        all_on_walls(&r, 1, row);
    }
    // The beam cuts the wall in two: the piece past it is a new item.
    let mut r = rig();
    let wall = path(r.sheet().item(&ItemId("wall".into())).unwrap()).clone();
    let end = wall.spans().next().unwrap().to();
    let near = |t: f64| wall.start().lerp(end, t);
    let (b, c) = (near(0.45), near(0.65));
    let (up, down) = (ludwig_sketchbook::Vec2::new(0.0, 5.0), ludwig_sketchbook::Vec2::new(0.0, -5.0));
    let line = |x: ludwig_sketchbook::Point2| {
        let (p, q) = (x + up, x + down);
        format!(r#"{{"refs":[[{},{}],[{},{}]]}}"#, p.x, p.y, q.x, q.y)
    };
    call(&mut r.pad, "line", &line(b));
    call(&mut r.pad, "line", &line(c));
    let cutters: Vec<String> = r.drawn().iter().map(|i| i.meta.id.clone()).collect();
    let at = near(0.55);
    let args = format!(r#"{{"pick":{{"curve":{{"item":"wall"}},"near":[{},{}]}}}}"#, at.x, at.y);
    call(&mut r.pad, "trim", &args);
    let kept: Vec<Item> = r.drawn().into_iter().filter(|i| !cutters.contains(&i.meta.id)).collect();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].on, r.sheet().item(&ItemId("wall".into())).unwrap().on);
}

/// Match the beam to the wall, by hand.
fn matched(r: &mut Rig) {
    r.cmd(r#"{"do":"pick","tool":"match"}"#);
    let (wall, beam) = (r.at(-150.0, 0.0), r.at(-50.0, 100.0));
    r.pick(wall);
    r.pick(beam);
}

#[test]
fn match_gives_the_layer_with_the_look() {
    let mut r = rig();
    matched(&mut r);
    let (book, sheet) = (r.pad.book(), r.sheet());
    let item = |id: &str| sheet.item(&ItemId(id.into())).unwrap();
    assert_eq!(item("beam").on, item("wall").on);
    assert_eq!(book.pen(item("beam")), book.pen(item("wall")));
}

#[test]
fn in_the_pad_match_gives_the_look_alone() {
    let mut r = rig();
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    matched(&mut r);
    let (book, sheet) = (r.pad.book(), r.sheet());
    let item = |id: &str| sheet.item(&ItemId(id.into())).unwrap();
    assert_eq!(item("beam").on, None);
    assert_eq!(book.pen(item("beam")), book.pen(item("wall")));
}

#[test]
fn a_hidden_layer_gives_no_curve_to_pick() {
    let mut r = rig();
    let p = r.at(-50.0, 60.0);
    let args = format!(
        r#"{{"pick":{{"curve":{{"item":"beam"}},"near":[{},{}]}},"boundaries":[{{"item":"wall"}}]}}"#,
        p.x, p.y
    );
    r.pad.call("trim", &json::from_str(&args).unwrap(), vec![]).unwrap();
    change(&mut r, vec![Edit::SetLayer { id: id(), def: LayerDef { hidden: true, ..walls() } }]);
    let refused = r.pad.call("trim", &json::from_str(&args).unwrap(), vec![]);
    assert!(refused.unwrap_err().to_string().contains("boundary does not resolve"));
}
