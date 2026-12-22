//! Layers in the tools (R2b): what is copied, cut or offset stays on its layer, and what a layer hides is not picked.

use crate::rig::{Rig, path};
use ludwig_book::edit::{self, Edit, History, Stamp};
use ludwig_book::json;
use ludwig_book::layer::{LayerDef, LayerId, Own};
use ludwig_book::model::{Item, ItemId};
use ludwig_book::pen::{Colour, Dash, Outline, Pen};
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::pad::{Command, LayersView, Pad};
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

fn layers(r: &Rig) -> LayersView {
    r.pad.chrome().layers.expect("Ludwig has layers")
}

/// A rig with a red dashed layer of 0.5 mm made by the list's own commands, and picked.
fn listed() -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    r.cmd(r#"{"do":"new_layer","name":" Walls "}"#);
    let id = layers(&r).picked.unwrap();
    r.cmd(&format!(r##"{{"do":"set_layer","layer":"{id}","weight":50,"dash":"dashed","colour":"#c02020"}}"##));
    r
}

fn set(r: &mut Rig, fields: &str) {
    let id = layers(r).list[0].id.clone();
    r.cmd(&format!(r#"{{"do":"set_layer","layer":"{id}",{fields}}}"#));
}

fn draw(r: &mut Rig, y: f64) -> Item {
    let was = r.drawn().len();
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    let (a, b) = (r.at(-180.0, y), r.at(80.0, y));
    r.pick(a);
    r.pick(b);
    // The next segment, then the tool.
    r.cmd(r#"{"do":"cancel"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    let drawn = r.drawn();
    assert_eq!(drawn.len(), was + 1);
    drawn.last().unwrap().clone()
}

fn own(item: &Item) -> Own {
    item.on.as_ref().expect("on a layer").own
}

#[test]
fn what_is_drawn_goes_on_the_picked_layer_in_the_look_the_pen_shows() {
    let mut r = listed();
    assert_eq!(layers(&r).list[0].def.name, "Walls");
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    // A line has no outline to show.
    let shown = Pen { outline: Outline::None, ..r.pad.style().pen };
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!((shown.dash, shown.colour), (Dash::Dashed, Some(RED)));
    let line = draw(&mut r, 100.0);
    assert_eq!((own(&line), r.pad.book().pen(&line)), (Own::default(), shown));
    // Another medium draws the same weight, so it still follows the layer.
    r.cmd(r#"{"do":"style","medium":"marker"}"#);
    assert_eq!(own(&draw(&mut r, -40.0)), Own::default());
    // A colour set by hand is the pen's own until it is the layer's again.
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    r.cmd(r##"{"do":"style","colour":"#2020c0"}"##);
    r.cmd(r#"{"do":"cancel"}"#);
    assert!(layers(&r).own.colour);
    assert_eq!(own(&draw(&mut r, -70.0)), Own { colour: true, ..Own::default() });
    r.cmd(r##"{"do":"style","colour":"#c02020"}"##);
    assert_eq!(own(&draw(&mut r, -100.0)), Own::default());
    r.cmd(r#"{"do":"pick_layer"}"#);
    let plain = draw(&mut r, -130.0);
    assert_eq!((plain.on, plain.dash), (None, Dash::Solid), "with no layer the pen is as it was before");
}

#[test]
fn the_pen_in_hand_follows_a_change_to_its_layer_and_its_undo() {
    let mut r = listed();
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    let before = r.pad.style().pen;
    set(&mut r, r##""weight":100,"colour":"#2020c0""##);
    let after = r.pad.style().pen;
    assert!(after.size > before.size && after.colour == Some(Colour(0x20_20c0)));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(r.pad.style().pen, before);
}

#[test]
fn a_tool_takes_the_layer_kept_for_what_it_makes_and_letters_keep_their_size() {
    let mut r = listed();
    r.cmd(r#"{"do":"pick","tool":"dimension"}"#);
    let plain = r.pad.style().pen.size;
    assert_eq!(plain, Pen::default().size, "a wall's weight is no letter's height");
    r.cmd(r#"{"do":"new_layer","name":"Sizes"}"#);
    let sizes = layers(&r).list[1].id.clone();
    r.cmd(&format!(r#"{{"do":"set_layer","layer":"{sizes}","kind":"dimension"}}"#));
    let walls = layers(&r).list[0].id.clone();
    r.cmd(&format!(r#"{{"do":"pick_layer","layer":"{walls}"}}"#));
    assert_eq!(draw(&mut r, 100.0).on.unwrap().layer.0, walls);
    call(&mut r.pad, "dimension", r#"{"a":[0,0],"b":[30,0],"line":[0,20],"text":"30"}"#);
    assert_eq!(r.drawn().last().unwrap().on.as_ref().unwrap().layer.0, sizes);
}

#[test]
fn nothing_is_drawn_on_a_layer_that_is_hidden_or_locked() {
    let mut r = listed();
    for (field, said) in [("hidden", "Walls is hidden"), ("locked", "Walls is locked")] {
        r.cmd(r#"{"do":"pick","tool":"line"}"#);
        set(&mut r, &format!(r#""{field}":true"#));
        let (a, b) = (r.at(-180.0, 100.0), r.at(80.0, 100.0));
        r.pick(a);
        r.pick(b);
        assert_eq!((r.drawn().len(), r.pad.chrome().notice.unwrap().text.as_str()), (0, said));
        r.cmd(r#"{"do":"cancel"}"#);
        set(&mut r, &format!(r#""{field}":false"#));
    }
}

#[test]
fn picking_a_layer_lays_what_is_selected_on_it_as_one_step() {
    let mut r = listed();
    let id = layers(&r).picked.unwrap();
    r.cmd(r#"{"do":"pick_layer"}"#);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    let wall = r.at(-150.0, 0.0);
    r.pick(wall);
    assert_eq!(r.pad.chrome().status.selected, 1);
    let on = |r: &Rig| r.sheet().item(&ItemId("wall".into())).unwrap().on.clone();
    r.cmd(&format!(r#"{{"do":"pick_layer","layer":"{id}"}}"#));
    assert_eq!(on(&r).map(|on| (on.layer.0, on.own)), Some((id, Own::default())));
    assert!(layers(&r).list[0].holds);
    set(&mut r, r#""hidden":true"#);
    r.cmd(r#"{"do":"delete"}"#);
    assert!(on(&r).is_some() && r.sheet().live().any(|i| i.meta.id == "wall"), "what is hidden is not selected");
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(on(&r), None);
}

#[test]
fn the_pad_has_no_layers_and_the_picked_one_comes_back_with_the_settings() {
    let mut r = listed();
    let prefs = json::to_string(&r.pad.chrome().prefs);
    let picked = layers(&r).picked;
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    assert!(r.pad.chrome().layers.is_none());
    r.cmd(r#"{"do":"pick","tool":"free"}"#);
    let (a, b) = (r.at(-180.0, 120.0), r.at(80.0, 130.0));
    r.drag(a, b);
    assert_eq!(r.drawn()[0].on, None);
    let mut again = Rig::new(Catalogue::with(&ENTRIES));
    again.pad.command(Command::Load { book: r.pad.book().to_json() }).unwrap();
    again.cmd(&format!(r#"{{"do":"prefs","prefs":{prefs}}}"#));
    assert_eq!(layers(&again).picked, picked);
}

#[test]
fn a_layer_is_named_once_and_a_wrong_change_is_refused() {
    let mut r = listed();
    let refused = |r: &mut Rig, cmd: &str| r.pad.command(json::from_str(cmd).unwrap()).unwrap_err().to_string();
    assert_eq!(refused(&mut r, r#"{"do":"new_layer","name":"walls"}"#), "another layer has that name");
    assert!(refused(&mut r, r#"{"do":"new_layer","name":" "}"#).contains("needs a name"));
    assert_eq!(refused(&mut r, r#"{"do":"pick_layer","layer":"none"}"#), "no layer `none`");
    let id = layers(&r).list[0].id.clone();
    assert!(refused(&mut r, &format!(r#"{{"do":"set_layer","layer":"{id}","weight":500}}"#)).contains("2.11"));
    set(&mut r, r#""kind":"wall""#);
    set(&mut r, r#""kind":"none","colour":"medium""#);
    let def = layers(&r).list[0].def.clone();
    assert_eq!((def.kind, def.colour), (None, None));
    r.cmd(&format!(r#"{{"do":"delete_layer","layer":"{id}"}}"#));
    assert!(layers(&r).list.is_empty() && layers(&r).picked.is_none());
}
