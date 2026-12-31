//! Groups (R4) by hand and by call: items of several layers picked and moved as one, until the group is dissolved.

use crate::rig::Rig;
use crate::rig::p;
use ludwig_book::json;
use ludwig_book::model::{Body, GroupId, Item, ItemId};
use ludwig_book::placed;
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Mods;
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::tool::catalogue::Catalogue;

fn call(rig: &mut Rig, id: &str, data: &str) -> Result<(String, Vec<String>), String> {
    let proposal = rig.pad.call(id, &json::parse(data).unwrap(), vec![]).map_err(|e| e.to_string())?;
    let (base, id, notes) = (proposal.base, proposal.id.clone(), proposal.notes.clone());
    let said = proposal.summary("row", "sheet");
    rig.pad.commit_proposal(base, &id).unwrap();
    Ok((said, notes))
}

fn ids(r: &Rig) -> Vec<String> {
    r.sheet().live().map(|i| i.meta.id.clone()).collect()
}

/// The numbers of the items as they lie on the sheet, those of one group together, for each group in turn.
fn groups(r: &Rig) -> Vec<Vec<usize>> {
    let mut out: Vec<(&GroupId, Vec<usize>)> = Vec::new();
    for (n, item) in r.sheet().live().enumerate() {
        let Some(group) = &item.tied else { continue };
        match out.iter_mut().find(|(g, _)| *g == group) {
            Some((_, all)) => all.push(n),
            None => out.push((group, vec![n])),
        }
    }
    out.into_iter().map(|(_, all)| all).collect()
}

/// The start of each line on the sheet.
fn starts(r: &Rig) -> Vec<Point2> {
    let start = |i: &Item| i.place.apply(crate::rig::path(i).start());
    r.sheet().live().map(start).collect()
}

/// A table on one layer, a chair on another, and a wall on none: three lines one above the other.
fn rig() -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    r.cmd(r#"{"do":"new_figure","name":"Plan"}"#);
    for y in [0, 500, 1000] {
        call(&mut r, "line", &format!(r#"{{"refs":[[0,{y}],[2000,{y}]]}}"#)).unwrap();
    }
    let all = ids(&r);
    for (n, layer) in ["Tables", "Chairs"].iter().enumerate() {
        call(&mut r, "layer", &format!(r#"{{"layer":"{layer}","kind":"furniture","items":["{}"]}}"#, all[n])).unwrap();
    }
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r
}

fn named(r: &Rig, of: &[usize]) -> String {
    let all = ids(r);
    let of: Vec<String> = of.iter().map(|&n| format!("\"{}\"", all[n])).collect();
    format!("[{}]", of.join(","))
}

fn tie(r: &mut Rig, of: &[usize]) -> Result<(String, Vec<String>), String> {
    let args = format!(r#"{{"items":{}}}"#, named(r, of));
    call(r, "group", &args)
}

#[test]
fn the_selection_and_the_call_make_one_group_across_layers() {
    let (mut hand, mut typed) = (rig(), rig());
    let (said, _) = tie(&mut typed, &[0, 1]).unwrap();
    assert!(said.contains("ties 2 items in a group"), "{said}");
    hand.drag(p(-100.0, -100.0), p(2100.0, 600.0));
    assert_eq!(hand.pad.chrome().status.selected, 2);
    hand.cmd(r#"{"do":"run","id":"group"}"#);
    for r in [&hand, &typed] {
        assert_eq!(groups(r), [[0, 1]]);
        let layers: Vec<_> = r.sheet().live().map(|i| i.on.as_ref().map(|on| on.layer.clone())).collect();
        assert!(layers[0].is_some() && layers[1].is_some() && layers[0] != layers[1], "each stays on its layer");
    }
    let mut later = Rig::new(Catalogue::with(&ENTRIES));
    later.pad.command(Command::Load { book: hand.pad.book().to_json() }).unwrap();
    assert_eq!(groups(&later), [[0, 1]], "a kept book has it");
    hand.cmd(r#"{"do":"undo"}"#);
    assert!(groups(&hand).is_empty(), "one undo takes it off");
}

#[test]
fn a_press_on_one_item_moves_the_group_and_a_second_tap_picks_that_item_alone() {
    let mut r = rig();
    tie(&mut r, &[0, 1]).unwrap();
    r.drag(p(300.0, 0.0), p(400.0, 100.0));
    let near = |r: &Rig, want: [Point2; 3]| {
        let is = starts(r);
        assert!(is.iter().zip(want).all(|(a, b)| a.distance(b) < 1e-6), "{is:?}");
    };
    near(&r, [p(100.0, 100.0), p(100.0, 600.0), p(0.0, 1000.0)]);
    assert_eq!(r.pad.chrome().status.selected, 2);
    r.pick(p(1500.0, 1000.0));
    r.pick(p(1500.0, 100.0));
    assert_eq!((r.pad.chrome().status.selected, r.pad.chrome().status.choice), (2, Some([0, 2])));
    r.pick(p(1500.0, 100.0));
    assert_eq!((r.pad.chrome().status.selected, r.pad.chrome().status.choice), (1, Some([1, 2])));
    // What is selected is dragged, here the one item.
    r.drag(p(300.0, 100.0), p(300.0, 0.0));
    near(&r, [p(100.0, 0.0), p(100.0, 600.0), p(0.0, 1000.0)]);
    // A window that takes one takes both, and so does a loop.
    r.drag(p(-300.0, 500.0), p(2300.0, 700.0));
    assert_eq!(r.pad.chrome().status.selected, 2);
}

#[test]
fn shift_adds_and_takes_a_whole_group() {
    let mut r = rig();
    tie(&mut r, &[0, 1]).unwrap();
    r.pick(p(1500.0, 1000.0));
    r.mods = Mods { shift: true, ..Mods::default() };
    for (at, n) in [(p(1500.0, 0.0), 3), (p(500.0, 500.0), 1)] {
        r.pick(at);
        assert_eq!(r.pad.chrome().status.selected, n);
    }
}

#[test]
fn an_alt_drag_and_an_array_make_groups_of_their_own() {
    let mut r = rig();
    tie(&mut r, &[0, 1]).unwrap();
    r.mods = Mods { alt: true, ..Mods::default() };
    r.drag(p(300.0, 0.0), p(300.0, 2000.0));
    r.mods = Mods::default();
    assert_eq!(groups(&r), [[0, 1], [3, 4]]);
    let args = format!(r#"{{"items":{},"columns":2,"rows":2,"spacing":[5000,5000]}}"#, named(&r, &[0, 1, 2]));
    call(&mut r, "array", &args).unwrap();
    assert_eq!(groups(&r), [[0, 1], [3, 4], [5, 6], [8, 9], [11, 12]], "the third line is in none");
    // One item of a group copied alone is in no group.
    let args = format!(r#"{{"items":{},"base":[0,0],"target":[0,9000]}}"#, named(&r, &[0]));
    let (_, notes) = call(&mut r, "copy", &args).unwrap();
    assert_eq!((groups(&r).len(), notes), (5, vec![]), "and nothing is left behind by it");
}

#[test]
fn a_call_carries_what_it_names_and_says_what_it_leaves() {
    let mut r = rig();
    tie(&mut r, &[0, 1]).unwrap();
    let motion = |r: &Rig, of: &[usize]| format!(r#"{{"items":{},"base":[0,0],"target":[0,-50]}}"#, named(r, of));
    let one = motion(&r, &[0, 2]);
    let (_, notes) = call(&mut r, "move", &one).unwrap();
    assert!(notes.iter().any(|n| n.contains("1 more in the same group")), "{notes:?}");
    let all = motion(&r, &[0, 1]);
    assert_eq!(call(&mut r, "move", &all).unwrap().1, Vec::<String>::new());
    assert_eq!(starts(&r), [p(0.0, -100.0), p(0.0, 450.0), p(0.0, 950.0)]);
}

#[test]
fn an_item_is_in_one_group_and_what_it_leaves_does_not_follow_it() {
    let mut r = rig();
    tie(&mut r, &[0, 1]).unwrap();
    let was = r.sheet().live().nth(1).unwrap().tied.clone();
    tie(&mut r, &[0, 2]).unwrap();
    assert_eq!(groups(&r), [vec![0, 2], vec![1]]);
    assert_eq!(r.sheet().live().nth(1).unwrap().tied, was);
    tie(&mut r, &[0, 1, 2]).unwrap();
    assert_eq!(groups(&r), [[0, 1, 2]]);
    assert!(tie(&mut r, &[0, 1, 2]).unwrap_err().contains("not all of one group already"));
    tie(&mut r, &[0, 1]).unwrap();
    assert_eq!(groups(&r), [vec![0, 1], vec![2]], "two of three are a group of their own");
    assert!(tie(&mut r, &[0, 0]).unwrap_err().contains("two items or more"), "one item named twice");
    assert!(
        call(&mut r, "group", r#"{"items":["nowhere","no"]}"#).unwrap_err().contains("nowhere is not on this sheet")
    );
}

#[test]
fn ungroup_dissolves_the_whole_group_by_hand_and_by_call() {
    for hand in [true, false] {
        let mut r = rig();
        tie(&mut r, &[0, 1]).unwrap();
        if hand {
            r.pick(p(1500.0, 0.0));
            r.cmd(r#"{"do":"pick","tool":"ungroup"}"#);
            assert_eq!(r.pad.chrome().status.selected, 2, "they stay selected");
        } else {
            let one = format!(r#"{{"items":{}}}"#, named(&r, &[1]));
            let (said, _) = call(&mut r, "ungroup", &one).unwrap();
            assert!(said.contains("takes 2 items out of a group"), "{said}");
            assert!(call(&mut r, "ungroup", &one).unwrap_err().contains("none of these is in a group"));
        }
        assert!(groups(&r).is_empty());
        r.pick(p(1500.0, 1000.0));
        r.pick(p(1500.0, 500.0));
        assert_eq!(r.pad.chrome().status.selected, 1);
    }
    let mut r = rig();
    r.cmd(r#"{"do":"run","id":"group"}"#);
    assert!(r.pad.chrome().notice.is_some_and(|n| n.text.contains("nothing is selected")));
}

#[test]
fn what_a_cut_and_a_corner_make_is_in_the_group() {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    r.cmd(r#"{"do":"new_figure","name":"Plan"}"#);
    for line in ["[0,0],[2000,0]", "[0,0],[0,2000]", "[500,-500],[500,500]", "[900,-500],[900,500]"] {
        call(&mut r, "line", &format!(r#"{{"refs":[{line}]}}"#)).unwrap();
    }
    tie(&mut r, &[0, 1]).unwrap();
    let all = ids(&r);
    let of = |n: usize, span: usize, near: &str| {
        format!(r#"{{"curve":{{"item":"{}","span":{span}}},"near":{near}}}"#, all[n])
    };
    let pick = |n: usize, near: &str| of(n, 0, near);
    call(&mut r, "trim", &format!(r#"{{"pick":{}}}"#, pick(0, "[700,0]"))).unwrap();
    assert_eq!(groups(&r), [[0, 1, 4]], "the far piece");
    let picks = format!(r#"{{"picks":[{},{}],"radius":100}}"#, of(0, 1, "[300,0]"), pick(1, "[0,300]"));
    call(&mut r, "fillet", &picks).unwrap();
    assert_eq!(groups(&r), [[0, 1, 4, 5]], "and the arc");
    // Of two items of which one is in no group, the arc is in none.
    let picks = format!(r#"{{"picks":[{},{}],"radius":50}}"#, of(0, 1, "[300,0]"), pick(2, "[500,300]"));
    call(&mut r, "fillet", &picks).unwrap();
    assert_eq!(groups(&r), [[0, 1, 4, 5]]);
}

#[test]
fn a_block_keeps_the_groups_in_it_and_each_copy_taken_apart_has_its_own() {
    let mut r = rig();
    tie(&mut r, &[0, 1]).unwrap();
    let args = format!(r#"{{"items":{},"base":[0,0],"name":"Set"}}"#, named(&r, &[0, 1, 2]));
    call(&mut r, "make_block", &args).unwrap();
    call(&mut r, "place_block", r#"{"block":"Set","at":[5000,0]}"#).unwrap();
    for _ in 0..2 {
        let copy = r.sheet().live().find(|i| placed::onto(i).is_some()).unwrap().meta.id.clone();
        call(&mut r, "take_apart", &format!(r#"{{"item":"{copy}"}}"#)).unwrap();
    }
    assert_eq!(groups(&r), [[0, 1], [3, 4]]);
    // A copy in a group leaves its lines in that group.
    call(&mut r, "place_block", r#"{"block":"Set","at":[9000,0]}"#).unwrap();
    tie(&mut r, &[2, 6]).unwrap();
    let copy = ids(&r)[6].clone();
    assert!(placed::onto(r.sheet().item(&ItemId(copy.clone())).unwrap()).is_some());
    call(&mut r, "take_apart", &format!(r#"{{"item":"{copy}"}}"#)).unwrap();
    assert_eq!(groups(&r), [vec![0, 1], vec![2, 6, 7, 8], vec![3, 4]]);
    // And lines of a group made a block leave the copy in it.
    let args = format!(r#"{{"items":{},"base":[9000,0],"name":"Two"}}"#, named(&r, &[6, 7]));
    call(&mut r, "make_block", &args).unwrap();
    assert_eq!(groups(&r), [vec![0, 1], vec![2, 6, 7], vec![3, 4]]);
}

#[test]
fn a_group_with_an_item_on_a_locked_layer_does_not_move_in_part() {
    let mut r = rig();
    tie(&mut r, &[0, 1]).unwrap();
    call(&mut r, "layer", r#"{"layer":"Chairs","locked":true}"#).unwrap();
    let was = starts(&r);
    r.drag(p(300.0, 0.0), p(400.0, 100.0));
    assert_eq!(starts(&r), was);
    assert!(r.pad.chrome().notice.is_some_and(|n| n.text.contains("Chairs is locked")));
}

#[test]
fn a_dimension_in_a_group_stays_in_it_when_what_it_reads_becomes_a_block() {
    let mut r = rig();
    let end = |t: u8| format!(r#"{{"on":"end","curve":{{"item":"{}"}},"t":{t}}}"#, ids(&r)[0]);
    let args = format!(r#"{{"a":{},"b":{},"line":[1000,-300]}}"#, end(0), end(1));
    call(&mut r, "dimension", &args).unwrap();
    tie(&mut r, &[2, 3]).unwrap();
    let was = r.sheet().live().nth(2).unwrap().tied.clone();
    let args = format!(r#"{{"items":{},"base":[0,0]}}"#, named(&r, &[0]));
    call(&mut r, "make_block", &args).unwrap();
    let dimension = r.sheet().live().find(|i| matches!(i.body, Body::Dimension(_))).unwrap();
    assert!(was.is_some() && dimension.tied == was);
}

/// V189: a key that would do nothing is not in the list of the rail.
#[test]
fn the_rail_lists_group_and_the_order_only_where_they_do_something() {
    let listed = |r: &Rig| -> Vec<&'static str> {
        let groups = r.pad.chrome().groups;
        let select = groups.iter().find(|g| g.id == "select").unwrap();
        let four = ["group", "ungroup", "to_front", "to_back"];
        select.entries.iter().map(|e| e.id).filter(|id| four.contains(id)).collect()
    };
    let mut r = rig();
    assert!(listed(&r).is_empty(), "nothing is selected");
    let select = |r: &mut Rig, of: &[u32]| {
        for (n, line) in of.iter().enumerate() {
            r.mods = Mods { shift: n > 0, ..Mods::default() };
            r.pick(p(1500.0, f64::from(*line) * 500.0));
        }
        r.mods = Mods::default();
        assert_eq!(r.pad.chrome().status.selected, of.len());
    };
    select(&mut r, &[0]);
    assert_eq!(listed(&r), ["to_front"], "the lowest one goes up");
    select(&mut r, &[1]);
    assert_eq!(listed(&r), ["to_front", "to_back"]);
    select(&mut r, &[2]);
    assert_eq!(listed(&r), ["to_back"]);
    select(&mut r, &[0, 1]);
    assert_eq!(listed(&r), ["group", "to_front"]);
    select(&mut r, &[0, 1, 2]);
    assert_eq!(listed(&r), ["group"], "all of them lie where they lie");
    r.cmd(r#"{"do":"run","id":"group"}"#);
    assert_eq!(listed(&r), ["ungroup"]);
}
