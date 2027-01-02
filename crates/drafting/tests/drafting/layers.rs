//! Layers in the tools (R2b): what is copied, cut or offset stays on its layer, what a layer hides is not picked, and a
//! call makes layers and draws on the one it names.

use crate::rig::framed::{commit, framed, sid};
use crate::rig::{Rig, path};
use ludwig_book::edit::{self, Edit, History, Stamp};
use ludwig_book::json;
use ludwig_book::layer::{Kind, LayerDef, LayerId, Own};
use ludwig_book::model::{Body, Item, ItemId, View};
use ludwig_book::pen::{Colour, Dash, Outline, Pen};
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::pad::{Command, LayersView, Pad, Request};
use ludwig_sketchbook::tool::catalogue::Catalogue;

const RED: Colour = Colour(0xc0_2020);

fn walls() -> LayerDef {
    let (name, colour) = ("Walls".into(), Some(RED));
    LayerDef { weight: 50, dash: Dash::Dashed, colour, ..LayerDef::new(name) }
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
    let here = r.sheet().id();
    change(&mut r, vec![Edit::HideLayers { sheet: here, without: vec![id()] }]);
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

/// What a program asks of `row`, on the layer it names, as the person who approves it reads it; then committed.
fn ask(r: &mut Rig, row: &str, args: &str, layer: Option<&str>) -> Result<String, String> {
    let sheet = r.pad.active_sheet().0.clone();
    let args = json::from_str(args).unwrap();
    let request = Request { id: row.into(), args, checks: vec![], layer: layer.map(str::to_owned) };
    let p = r.pad.propose(request).map_err(|e| e.to_string())?;
    let (said, base, id) = (p.summary(row, &sheet), p.base, p.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
    Ok(said)
}

/// A row that only touches layers.
fn layer(r: &mut Rig, args: &str) -> Result<String, String> {
    ask(r, "layer", args, None)
}

fn def(r: &Rig, name: &str) -> LayerDef {
    r.pad.book().layer_named(name, None).unwrap().def.clone()
}

#[test]
fn a_call_makes_a_layer_and_changes_what_it_is_given_of_it() {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    let said = layer(&mut r, r#"{"layer":" Doors ","kind":"door","weight":35}"#).unwrap();
    assert_eq!(said, "layer on sheet-1: makes the layer Doors; Doors: door, 0.35 mm, solid; no checks.");
    let doors = LayerDef { kind: Some(Kind::Door), weight: 35, ..LayerDef::new("Doors".into()) };
    assert_eq!(def(&r, "Doors"), doors);
    // The rest stays, and a name is one whatever its case.
    let said = layer(&mut r, r##"{"layer":"doors","dash":"dashed","colour":"#c02020","locked":true}"##).unwrap();
    assert!(said.contains("changes the layer Doors; Doors: door, 0.35 mm, dashed, #c02020, locked;"), "{said}");
    let red = LayerDef { dash: Dash::Dashed, colour: Some(RED), locked: true, ..doors.clone() };
    assert_eq!(def(&r, "Doors"), red);
    layer(&mut r, r#"{"layer":"Doors","name":"Openings","kind":"none","colour":"medium"}"#).unwrap();
    assert_eq!(def(&r, "Openings"), LayerDef { name: "Openings".into(), kind: None, colour: None, ..red });

    layer(&mut r, r#"{"layer":"Walls"}"#).unwrap();
    let refused = |r: &mut Rig, args: &str, why: &str| {
        let revision = r.pad.revision();
        let said = layer(r, args).unwrap_err();
        assert!(said.contains(why), "{args}: {said}");
        assert_eq!(r.pad.revision(), revision);
    };
    refused(&mut r, r#"{"layer":"Walls","name":"openings"}"#, "another layer has that name");
    refused(&mut r, r#"{"layer":"Walls"}"#, "the call makes nothing");
    refused(&mut r, r#"{"layer":"Walls","weight":900}"#, "line weight");
    refused(&mut r, r#"{"layer":"Axes","remove":true}"#, "no layer is called Axes");
    refused(&mut r, r#"{"weight":50}"#, "`layer`: its name");
    refused(&mut r, r#"{"layer":"Walls","remove":true,"weight":50}"#, "given alone");
}

#[test]
fn a_call_draws_on_the_layer_it_names_in_its_look() {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    let line = r#"{"refs":[[0,-100],[50,-100]]}"#;
    let on = |r: &Rig| r.drawn().last().unwrap().on.clone();
    assert!(!ask(&mut r, "line", line, None).unwrap().contains("layer"));
    assert_eq!(on(&r), None);
    layer(&mut r, r##"{"layer":"Walls","weight":50,"dash":"dashed","colour":"#c02020"}"##).unwrap();
    let said = ask(&mut r, "line", line, Some("walls")).unwrap();
    assert_eq!(said, "line on sheet-1: makes 1 item (length 50) on the layer Walls; no checks.");
    assert_eq!(on(&r).unwrap().own, Own::default());
    let pen = r.pad.book().pen(r.drawn().last().unwrap());
    assert_eq!((pen.dash, pen.colour), (Dash::Dashed, Some(RED)));

    // Not on one that is not there, not where nobody sees it, and not by a row that makes no mark.
    assert_eq!(ask(&mut r, "line", line, Some("Doors")).unwrap_err(), "no layer `Doors`");
    let copy = ask(&mut r, "move", r#"{"items":["wall"],"base":[0,0],"target":[5,0]}"#, Some("Walls")).unwrap_err();
    assert!(copy.contains("puts no new mark on a layer"), "{copy}");
    let said = layer(&mut r, r#"{"layer":"Walls","hidden":true}"#).unwrap();
    assert!(said.contains("this drawing keeps what it shows"), "a drawing of one's own: {said}");
    ask(&mut r, "line", line, Some("Walls")).unwrap();
    let here = format!(r#"{{"layer":"Walls","view":"{}","hidden":true}}"#, r.sheet().id().0);
    layer(&mut r, &here).unwrap();
    let unseen = ask(&mut r, "line", line, Some("Walls")).unwrap_err();
    assert!(unseen.contains("Walls is hidden"), "{unseen}");
}

#[test]
fn a_call_lays_items_on_a_layer_and_takes_them_off() {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    let item = |r: &Rig, id: &str| r.sheet().item(&ItemId(id.into())).unwrap().clone();
    let pen = |r: &Rig, id: &str| r.pad.book().pen(&item(r, id));
    let plain = pen(&r, "beam");
    let said = layer(&mut r, r#"{"layer":"Walls","dash":"dashed","items":["wall","beam"]}"#).unwrap();
    assert!(said.contains("makes the layer Walls, puts 2 items on another layer;"), "{said}");
    assert_eq!((pen(&r, "wall").dash, pen(&r, "beam").dash), (Dash::Dashed, Dash::Dashed));
    let said = layer(&mut r, r#"{"layer":"Walls","items":["wall","arc"]}"#).unwrap();
    assert!(said.contains("puts 1 item on another layer"), "one lies there already: {said}");

    let look = pen(&r, "wall");
    layer(&mut r, r#"{"layer":null,"items":["wall"]}"#).unwrap();
    assert_eq!((item(&r, "wall").on, pen(&r, "wall")), (None, look), "off it, it stays as it looked");
    let said = layer(&mut r, r#"{"layer":"Walls","remove":true}"#).unwrap();
    assert!(said.contains("removes a layer") && said.contains("Walls goes"), "{said}");
    assert_eq!(pen(&r, "beam"), look);
    for _ in 0..4 {
        r.cmd(r#"{"do":"undo"}"#);
    }
    assert_eq!((pen(&r, "beam"), r.pad.book().live_layers().count()), (plain, 0), "each call is one undo");
}

#[test]
fn a_call_leaves_a_layer_out_of_one_view() {
    let mut r = framed();
    let pen = r.pad.style().pen;
    let body = Body::View(View::whole(sid("frame"), 50.0));
    let sheet = r.pad.active_sheet().clone();
    commit(&mut r, vec![Edit::Add { sheet, id: ItemId("view".into()), pen, layer: None, body }]);
    layer(&mut r, r#"{"layer":"Walls"}"#).unwrap();
    // A look changed on the figure is seen on the page that shows it, and the person is told.
    let walls = r.pad.book().layer_named("Walls", None).unwrap().id();
    let (sheet, id) = (sid("frame"), ItemId("outline".into()));
    commit(&mut r, vec![Edit::Lay { sheet, id, layer: Some(walls), own: Own::default() }]);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    let said = layer(&mut r, r#"{"layer":"Walls","weight":70}"#).unwrap();
    assert!(said.contains("changes the layer Walls, shows on 1 other sheet;"), "{said}");
    r.cmd(r#"{"do":"select","sheet":"sheet-1"}"#);
    let without = |r: &Rig| {
        let Body::View(v) = &r.sheet().item(&ItemId("view".into())).unwrap().body else { panic!("a view") };
        v.without.clone()
    };
    let said = layer(&mut r, r#"{"layer":"Walls","view":"view","hidden":true}"#).unwrap();
    assert_eq!(said, "layer on sheet-1: changes what a view leaves out; the view leaves out Walls; no checks.");
    assert_eq!(without(&r), [r.pad.book().layer_named("Walls", None).unwrap().id()]);
    assert!(!def(&r, "Walls").hidden, "it shows everywhere else");
    let refused = |r: &mut Rig, args: &str| layer(r, args).unwrap_err();
    assert!(refused(&mut r, r#"{"layer":"Walls","view":"view","hidden":true}"#).contains("makes nothing"));
    assert!(refused(&mut r, r#"{"layer":"Walls","view":"view"}"#).contains("`hidden`"));
    assert!(refused(&mut r, r#"{"layer":"Walls","view":"nothing","hidden":true}"#).contains("no view on this sheet"));
    assert!(refused(&mut r, r#"{"layer":"Walls","view":"view","hidden":true,"weight":50}"#).contains("only whether"));
    let said = layer(&mut r, r#"{"layer":"Walls","view":"view","hidden":false}"#).unwrap();
    assert!(said.contains("the view shows Walls"), "{said}");
    assert_eq!(without(&r), []);
}

#[test]
fn with_a_view_selected_the_list_shows_and_hides_layers_in_that_view_alone() {
    let mut r = framed();
    let pen = r.pad.style().pen;
    let body = Body::View(View::whole(sid("frame"), 50.0));
    let sheet = r.pad.active_sheet().clone();
    commit(&mut r, vec![Edit::Add { sheet, id: ItemId("view".into()), pen, layer: None, body }]);
    r.cmd(r#"{"do":"new_layer","name":"Walls"}"#);
    let id = layers(&r).picked.unwrap();
    let eye = |out: bool| format!(r#"{{"do":"leave_out","layer":"{id}","out":{out}}}"#);
    let command = |r: &mut Rig, text: &str| r.pad.command(json::from_str(text).unwrap()).map(drop);
    assert_eq!(layers(&r).view, None);
    assert!(command(&mut r, &eye(true).replace(&id, "none")).is_err());

    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    let edge = r.at(12.0, 0.0);
    r.pick(edge);
    assert_eq!(layers(&r).view.as_deref(), Some("frame"));
    assert_eq!(layers(&r).titled, Some((ItemId("view".into()), false)), "its title is switched in the list");
    r.cmd(&eye(true));
    let l = layers(&r);
    assert!(l.list[0].out && !l.list[0].def.hidden, "left out of the view, shown in the model");
    assert_eq!(l.view.as_deref(), Some("frame"), "it stays selected");
    // A view lies on no layer: picking one leaves it as it is.
    let revision = r.pad.revision();
    r.cmd(&format!(r#"{{"do":"pick_layer","layer":"{id}"}}"#));
    assert_eq!(r.pad.revision(), revision);
    assert!(layer(&mut r, r#"{"layer":"Walls","items":["view"]}"#).unwrap_err().contains("lies on none"));
    r.cmd(&eye(false));
    assert!(!layers(&r).list[0].out);
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"undo"}"#);
    let Body::View(v) = &r.sheet().item(&ItemId("view".into())).unwrap().body else { panic!("a view") };
    assert_eq!(v.without, [], "each is one step");
}

#[test]
fn the_eye_of_a_layer_hides_it_in_the_drawing_in_hand_alone() {
    let mut r = listed();
    let id = layers(&r).picked.unwrap();
    let eye = |out: bool| format!(r#"{{"do":"leave_out","layer":"{id}","out":{out}}}"#);
    draw(&mut r, 100.0);
    let drawing = r.sheet().head.name.clone();
    assert_eq!((layers(&r).here, layers(&r).list[0].out), (Some(drawing), false));

    set(&mut r, r#""faded":true"#);
    r.cmd(&eye(true));
    let l = layers(&r);
    let first = &l.list[0];
    assert!(first.out && !first.def.hidden && !first.def.faded, "hidden here, and as ever in the others");
    assert_eq!(r.sheet().head.without, [LayerId(id.clone())]);
    let (a, b) = (r.at(-180.0, 50.0), r.at(80.0, 50.0));
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    r.pick(a);
    r.pick(b);
    assert_eq!((r.drawn().len(), &*r.pad.chrome().notice.unwrap().text), (1, "Walls is hidden in this drawing"));
    r.cmd(r#"{"do":"cancel"}"#);

    // What is drawn on is seen: taking it in hand shows it here.
    r.cmd(&format!(r#"{{"do":"pick_layer","layer":"{id}"}}"#));
    assert!(!layers(&r).list[0].out);
    r.cmd(&eye(true));
    r.cmd(r#"{"do":"run","id":"show_layers"}"#);
    assert!(!layers(&r).list[0].out, "every layer is shown, here too");
    set(&mut r, r#""hidden":true"#);
    assert!(
        layers(&r).list[0].def.hidden && !layers(&r).list[0].out,
        "hidden in the model, and the drawing keeps what it shows"
    );
    r.cmd(&eye(true));
    r.cmd(&eye(false));
    assert!(
        !layers(&r).list[0].out && layers(&r).list[0].def.hidden,
        "an eye that opens here leaves the model as it is"
    );
    r.cmd(r#"{"do":"undo"}"#);
    assert!(layers(&r).list[0].out, "each is one step");
}

#[test]
fn a_call_hides_a_layer_in_one_drawing_by_its_id() {
    let mut r = listed();
    let on = r.sheet().id().0;
    let here = |hidden: bool| format!(r#"{{"layer":"Walls","view":"{on}","hidden":{hidden}}}"#);
    let said = layer(&mut r, &here(true)).unwrap();
    assert!(said.contains("changes what the drawing hides; this drawing hides Walls"), "{said}");
    assert!(r.sheet().head.without.len() == 1 && !def(&r, "Walls").hidden);
    let told = ludwig_book::inspect::sheets(r.pad.book(), 0);
    assert!(json::to_string(&told).contains(r#""hides":["Walls"]"#));
    assert!(layer(&mut r, &here(true)).unwrap_err().contains("makes nothing"));
    assert!(
        ask(&mut r, "line", r#"{"refs":[[0,-100],[50,-100]]}"#, Some("Walls")).unwrap_err().contains("in this drawing")
    );
    layer(&mut r, r#"{"layer":"Walls","hidden":false}"#).unwrap();
    assert!(r.sheet().head.without.is_empty(), "one that is shown is there to see");
    layer(&mut r, &here(true)).unwrap();
    layer(&mut r, r#"{"layer":"Other","others":"show"}"#).unwrap();
    assert!(r.sheet().head.without.is_empty());
}

#[test]
fn a_system_is_hidden_and_shown_as_one_and_the_rest_stays() {
    let mut r = listed();
    for (name, system) in [("Walls", "Structure"), ("Panes", "facade"), ("Frames", "facade")] {
        layer(&mut r, &format!(r#"{{"layer":"{name}","system":"{system}"}}"#)).unwrap();
    }
    assert_eq!(r.pad.book().systems(), ["Structure", "facade", "Interior", "Services"], "as the project writes them");
    let was = r.pad.book().clone();
    let seen = |r: &Rig| ["Walls", "Panes", "Frames"].map(|name| !def(r, name).hidden);
    let said = layer(&mut r, r#"{"system":"Facade","hidden":true}"#).unwrap();
    assert!(said.contains("all of Facade: Panes, Frames"), "{said}");
    assert_eq!(seen(&r), [true, false, false]);
    layer(&mut r, r#"{"system":"Facade","hidden":false}"#).unwrap();
    assert!(r.pad.book().layers.iter().map(|l| &l.def).eq(was.layers.iter().map(|l| &l.def)));

    let on = r.sheet().id().0;
    layer(&mut r, &format!(r#"{{"system":"Facade","view":"{on}","hidden":true}}"#)).unwrap();
    assert_eq!((seen(&r), r.sheet().head.without.len()), ([true; 3], 2), "in this drawing alone");
    layer(&mut r, r#"{"system":"Facade","hidden":false}"#).unwrap();
    assert!(r.sheet().head.without.is_empty());

    assert!(layer(&mut r, r#"{"system":"Roof","hidden":true}"#).unwrap_err().contains("no layer is in Roof"));
    assert!(layer(&mut r, r#"{"system":"Facade","weight":50}"#).unwrap_err().contains("without `layer` takes"));
}

#[test]
fn a_layer_made_for_a_part_goes_in_the_system_of_what_it_is() {
    let mut r = listed();
    r.cmd(r#"{"do":"new_figure","name":"Room"}"#);
    ask(&mut r, "rectangle", r#"{"corners":[[0,0],[2000,300]]}"#, None).unwrap();
    let outline = r.sheet().live().last().unwrap().meta.id.clone();
    ask(&mut r, "extrude", &format!(r#"{{"outline":"{outline}","depth":2700,"holes":[]}}"#), None).unwrap();
    let part = r.pad.book().parts[0].id().0;
    let mut lies = |said: &str, on: &str| {
        ask(&mut r, "describe", &format!(r#"{{"part":"{part}",{said}"layer":"{on}"}}"#), None).unwrap();
        def(&r, on).system.clone()
    };
    assert_eq!(lies("", "Loose"), None, "nobody said what it is");
    assert_eq!(lies(r#""role":"window","#, "Glass").as_deref(), Some("Facade"));
    assert_eq!(lies("", "More glass").as_deref(), Some("Facade"), "it is a window still");
    assert_eq!(lies(r#""role":"furniture","#, "Loose"), None, "a layer that is there stays where a person has it");
    assert_eq!(lies(r#""role":"opening","#, "Holes"), None);
}
