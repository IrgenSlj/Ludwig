//! Blocks (R3) by hand and by call: made from what is selected, placed with a snap, carried by the motions, taken apart; and a
//! dimension on what went into a block goes on reading it.

use crate::rig::Rig;
use crate::rig::p;
use ludwig_book::json;
use ludwig_book::model::{Body, Item, ItemId, Sheet, SheetId, View};
use ludwig_book::placed;
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::tool::catalogue::Catalogue;

/// A plan with a door, its leaf and its swing, its hinge at (1000, 0).
fn rig() -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    r.cmd(r#"{"do":"new_figure","name":"Plan"}"#);
    call(&mut r, "line", r#"{"refs":[[1000,0],[1000,900]]}"#).unwrap();
    call(&mut r, "arc", r#"{"start":[1900,0],"center":[1000,0],"end":[1000,900],"ccw":true}"#).unwrap();
    r
}

fn call(rig: &mut Rig, id: &str, data: &str) -> Result<Vec<String>, String> {
    let proposal = rig.pad.call(id, &json::parse(data).unwrap(), vec![]).map_err(|e| e.to_string())?;
    let (base, id, notes) = (proposal.base, proposal.id.clone(), proposal.notes.clone());
    rig.pad.commit_proposal(base, &id).unwrap();
    Ok(notes)
}

fn ids(sheet: &Sheet) -> Vec<String> {
    sheet.live().map(|i| i.meta.id.clone()).collect()
}

fn copies(sheet: &Sheet) -> Vec<(&Item, &View)> {
    let of = |i: &'_ Item| matches!(&i.body, Body::View(v) if v.copy);
    sheet.live().filter(|i| of(i)).map(|i| if let Body::View(v) = &i.body { (i, v) } else { unreachable!() }).collect()
}

fn block(rig: &Rig) -> &Sheet {
    rig.pad.book().sheets.iter().find(|s| placed::is_block(s) && !s.head.meta.deleted).expect("a block")
}

/// Where a copy puts the hinge, the tip of the leaf and the end of the swing.
fn lies(item: &Item) -> [Point2; 3] {
    let onto = placed::onto(item).unwrap();
    [p(0.0, 0.0), p(0.0, 900.0), p(900.0, 0.0)].map(|q| onto.apply(q))
}

fn near(got: [Point2; 3], want: [Point2; 3]) {
    assert!(got.iter().zip(want).all(|(a, b)| a.distance(b) < 1e-6), "{got:?} is not {want:?}");
}

#[test]
fn the_selection_and_the_call_make_one_block_and_leave_a_copy() {
    let (mut hand, mut typed) = (rig(), rig());
    let two = ids(typed.sheet());
    call(&mut typed, "make_block", &format!(r#"{{"items":["{}","{}"],"base":[1000,0]}}"#, two[0], two[1])).unwrap();
    hand.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    hand.cmd(r#"{"do":"pick","tool":"select"}"#);
    hand.drag(p(900.0, 1000.0), p(2000.0, -100.0));
    assert_eq!(hand.pad.chrome().status.selected, 2);
    hand.cmd(r#"{"do":"pick","tool":"make_block"}"#);
    hand.pick(p(1000.0, 0.0));
    for r in [&typed, &hand] {
        assert_eq!(block(r).head.name, "Block 1");
        assert_eq!(ids(block(r)), two, "what was drawn keeps its ids");
        let [(item, view)] = copies(r.sheet())[..] else { panic!("one copy") };
        assert_eq!((r.sheet().live().count(), &view.of), (1, &block(r).id()));
        near(lies(item), [p(1000.0, 0.0), p(1000.0, 900.0), p(1900.0, 0.0)]);
    }
    // It lies apart: neither over the plan, where it would hide it, nor with the plan showing under it.
    let shown = |r: &Rig, on: &SheetId| r.pad.book().shown(on).map(Sheet::id).collect::<Vec<_>>();
    assert_eq!(shown(&hand, &block(&hand).id()), [block(&hand).id()]);
    assert!(!shown(&hand, hand.pad.active_sheet()).contains(&block(&hand).id()));
    // And a book kept so opens on the plan again.
    let mut later = Rig::new(Catalogue::with(&ENTRIES));
    later.pad.command(Command::Load { book: hand.pad.book().to_json() }).unwrap();
    assert_eq!(later.sheet().head.name, "Plan");
    let shape = |r: &Rig| block(r).live().map(|i| i.body.clone()).collect::<Vec<_>>();
    assert_eq!(shape(&hand), shape(&typed));
    hand.cmd(r#"{"do":"undo"}"#);
    assert_eq!(ids(hand.sheet()), two, "one undo gives the lines back");
    assert!(hand.pad.book().sheets.iter().all(|s| !placed::is_block(s) || s.head.meta.deleted));
}

#[test]
fn a_block_is_placed_by_a_snap_and_carried_by_the_motions() {
    let (mut hand, mut typed) = (rig(), rig());
    for r in [&mut hand, &mut typed] {
        let two = ids(r.sheet());
        let args = format!(r#"{{"items":["{}","{}"],"base":[1000,0],"name":"Door 900"}}"#, two[0], two[1]);
        call(r, "make_block", &args).unwrap();
        call(r, "line", r#"{"refs":[[3000,500],[6000,500]]}"#).unwrap();
    }
    let wall = ids(hand.sheet()).pop().unwrap();
    hand.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    hand.cmd(r#"{"do":"pick","tool":"place_block"}"#);
    hand.cmd(r#"{"do":"text","text":"90"}"#);
    hand.pick(p(3000.0, 500.0));
    let end = format!(r#"{{"on":"end","curve":{{"item":"{wall}"}},"t":0}}"#);
    call(&mut typed, "place_block", &format!(r#"{{"block":"door 900","at":{end},"degrees":90}}"#)).unwrap();
    let last = |r: &Rig| copies(r.sheet()).pop().map(|(i, v)| (i.place, v.clone())).unwrap();
    assert_eq!((last(&hand).0, last(&hand).1.scale), (last(&typed).0, last(&typed).1.scale));
    let id = copies(typed.sheet()).pop().unwrap().0.meta.id.clone();
    let lying = |r: &Rig| lies(r.sheet().item(&ItemId(id.clone())).unwrap());
    near(lying(&typed), [p(3000.0, 500.0), p(2100.0, 500.0), p(3000.0, 1400.0)]);
    // Across the upright line at 3000, then twice as large about its hinge, then a step to the right.
    call(&mut typed, "mirror", &format!(r#"{{"items":["{id}"],"base":[3000,0],"target":[3000,1]}}"#)).unwrap();
    near(lying(&typed), [p(3000.0, 500.0), p(3900.0, 500.0), p(3000.0, 1400.0)]);
    call(&mut typed, "scale", &format!(r#"{{"items":["{id}"],"base":[3000,500],"factor":2}}"#)).unwrap();
    call(&mut typed, "move", &format!(r#"{{"items":["{id}"],"base":[0,0],"target":[10,0]}}"#)).unwrap();
    near(lying(&typed), [p(3010.0, 500.0), p(4810.0, 500.0), p(3010.0, 2300.0)]);
    let args = r#"{"block":"Door 900","at":[0,0],"size":0.5,"mirrored":true}"#;
    call(&mut typed, "place_block", args).unwrap();
    near(lies(copies(typed.sheet()).pop().unwrap().0), [p(0.0, 0.0), p(0.0, 450.0), p(-450.0, 0.0)]);
}

#[test]
fn ungroup_on_a_copy_names_the_command_that_takes_it_apart() {
    let mut r = rig();
    let two = ids(r.sheet());
    call(&mut r, "make_block", &format!(r#"{{"items":["{}","{}"],"base":[1000,0]}}"#, two[0], two[1])).unwrap();
    let copy = copies(r.sheet())[0].0.meta.id.clone();
    let why = call(&mut r, "ungroup", &format!(r#"{{"items":["{copy}"]}}"#)).unwrap_err();
    assert!(why.contains("Take apart (TA)"), "{why}");
}

#[test]
fn a_copy_taken_apart_lies_as_it_did_and_follows_no_more() {
    let (mut r, own) = (rig(), rig());
    let two = ids(r.sheet());
    call(&mut r, "make_block", &format!(r#"{{"items":["{}","{}"],"base":[1000,0]}}"#, two[0], two[1])).unwrap();
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    r.cmd(r#"{"do":"pick","tool":"take_apart"}"#);
    r.pick(p(1000.0, 450.0));
    assert!(copies(r.sheet()).is_empty());
    let paths = |r: &Rig| r.sheet().live().map(|i| (crate::rig::path(i).clone(), i.place)).collect::<Vec<_>>();
    assert_eq!(paths(&r), paths(&own));
    // Mirrored and larger it comes apart so too.
    call(&mut r, "place_block", r#"{"block":"Block 1","at":[5000,0],"size":2,"mirrored":true}"#).unwrap();
    let id = copies(r.sheet())[0].0.meta.id.clone();
    call(&mut r, "take_apart", &format!(r#"{{"item":"{id}"}}"#)).unwrap();
    let leaf = r.sheet().live().nth(2).unwrap();
    let swing = r.sheet().live().nth(3).unwrap();
    assert_eq!(crate::rig::path(leaf).spans().last().unwrap().to(), p(5000.0, 1800.0));
    assert_eq!(crate::rig::path(swing).start(), p(3200.0, 0.0));
    assert!(call(&mut r, "take_apart", &format!(r#"{{"item":"{}"}}"#, two[0])).is_err());
}

#[test]
fn a_dimension_on_what_becomes_a_block_reads_on() {
    let mut r = rig();
    let two = ids(r.sheet());
    let end = |t: u8| format!(r#"{{"on":"end","curve":{{"item":"{}"}},"t":{t}}}"#, two[0]);
    call(&mut r, "dimension", &format!(r#"{{"a":{},"b":{},"line":[800,450]}}"#, end(0), end(1))).unwrap();
    let read = |r: &Rig| {
        let of = |i: &Item| if let Body::Dimension(d) = &i.body { Some(d.clone()) } else { None };
        let d = r.sheet().live().find_map(of).expect("a dimension");
        (d.text.clone(), d.unresolved, d.through.is_some())
    };
    assert_eq!(read(&r), ("900".into(), false, false));
    call(&mut r, "make_block", &format!(r#"{{"items":["{}","{}"],"base":[1000,0]}}"#, two[0], two[1])).unwrap();
    assert_eq!(read(&r), ("900".into(), false, true));
    let id = copies(r.sheet())[0].0.meta.id.clone();
    call(&mut r, "scale", &format!(r#"{{"items":["{id}"],"base":[1000,0],"factor":2}}"#)).unwrap();
    assert_eq!(read(&r), ("1800".into(), false, true));
    call(&mut r, "take_apart", &format!(r#"{{"item":"{id}"}}"#)).unwrap();
    assert_eq!(read(&r), ("1800".into(), false, false));
}

#[test]
fn what_a_block_cannot_do_is_said() {
    let mut r = rig();
    let two = ids(r.sheet());
    let made = |name: &str| format!(r#"{{"items":["{}"],"base":[1000,0],"name":"{name}"}}"#, two[0]);
    assert!(call(&mut r, "make_block", &made("Plan")).unwrap_err().contains("no sheet has"));
    assert!(call(&mut r, "place_block", r#"{"block":"Door","at":[0,0]}"#).unwrap_err().contains("no block to place"));
    call(&mut r, "make_block", &made("Door")).unwrap();
    assert!(call(&mut r, "place_block", r#"{"block":"Window","at":[0,0]}"#).unwrap_err().contains("one of Door"));
    // The plan holds the door, so the door cannot hold the plan.
    let door = block(&r).head.meta.id.clone();
    r.cmd(&format!(r#"{{"do":"select","sheet":"{door}"}}"#));
    assert!(call(&mut r, "place_block", r#"{"block":"Plan","at":[0,0]}"#).unwrap_err().contains("in itself"));
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Page"}"#);
    assert!(call(&mut r, "place_block", r#"{"block":"Door","at":[0,0]}"#).unwrap_err().contains("Place view"));
}

/// A solid without its outline is gone, so a block leaves the lines that solids are made of where they are, and says so.
#[test]
fn a_block_takes_no_solid_away() {
    let mut r = rig();
    let free = ids(r.sheet()).join(r#"",""#);
    call(&mut r, "rectangle", r#"{"corners":[[0,3000],[4000,3200]]}"#).unwrap();
    let outline = r.sheet().live().last().unwrap().meta.id.clone();
    call(&mut r, "extrude", &format!(r#"{{"outline":"{outline}","depth":2700}}"#)).unwrap();
    let why = call(&mut r, "make_block", &format!(r#"{{"items":["{outline}"],"base":[0,3000]}}"#)).unwrap_err();
    assert!(why.contains("solids are made of these lines"), "{why}");
    let notes = call(&mut r, "make_block", &format!(r#"{{"items":["{free}","{outline}"],"base":[1000,0]}}"#)).unwrap();
    assert!(notes.iter().any(|n| n == "1 stays on the sheet: solids are made of it"), "{notes:?}");
    assert!(!r.pad.book().parts[0].meta.deleted);
    assert_eq!(block(&r).live().count(), 2);
}
