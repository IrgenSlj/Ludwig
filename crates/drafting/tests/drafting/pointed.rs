//! Leader and Level mark (F4) by hand and by call: the same item to the bit, read through a view in the figure's own
//! millimetres, kept on the curve that was picked.

use crate::rig::framed::{commit, sid};
use crate::rig::{Rig, on};
use crate::through::{call, dimensions, far, iid, notice, rig};
use ludwig_book::edit::Edit;
use ludwig_book::model::{Dimension, DimensionKind, Number};
use ludwig_plane::snap::On;
use ludwig_sketchbook::Vec2;

fn only(r: &Rig) -> Dimension {
    let mut all = dimensions(r);
    assert_eq!(all.len(), 1, "{}", notice(r));
    all.pop().unwrap()
}

fn at(d: &Dimension) -> String {
    let at = if d.kind == DimensionKind::Leader { d.b } else { d.at.unwrap() };
    format!("[{},{}]", at.x, at.y)
}

const HEAD: &str = r#"{"on":"end","curve":{"item":"opening","span":2},"t":1}"#;

#[test]
fn a_height_picked_in_a_view_is_the_call_to_the_bit_and_follows_the_figure() {
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"level_mark"}"#);
    r.pick(far(110.0, 1380.0));
    r.pick(far(-300.0, 1300.0));
    let d = only(&r);
    assert_eq!((d.text.as_str(), d.number, d.through.clone()), ("+1.380", Number::Plain, Some(iid("far"))));
    let DimensionKind::Level(up) = d.kind else { panic!("{:?}", d.kind) };
    assert!((up - Vec2::new(0.0, 1.0)).length() < 1e-9);
    assert_eq!(d.on[0], Some(On::End { curve: on("opening", 2), t: 1.0 }));

    let mut typed = rig();
    call(&mut typed, "level_mark", &format!(r#"{{"view":"far","a":{HEAD},"at":{}}}"#, at(&d))).unwrap();
    assert_eq!(only(&typed), d);

    // The figure moves up by 20: one step, and the mark says so.
    let place = ludwig_book::model::Place::translate(Vec2::new(0.0, 20.0));
    commit(&mut r, vec![Edit::Place { sheet: sid("frame"), id: iid("opening"), place }]);
    assert_eq!(only(&r).text, "+1.400");
}

#[test]
fn after_tab_a_height_counts_from_the_point_picked_first() {
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"level_mark"}"#);
    r.pick(far(110.0, 200.0));
    r.cmd(r#"{"do":"cycle"}"#);
    // Off every line it would not stay where it is.
    r.pick(far(-900.0, -900.0));
    assert!(notice(&r).contains("a point of a line"), "{}", notice(&r));
    r.pick(far(110.0, 200.0));
    r.pick(far(110.0, 1380.0));
    r.pick(far(-300.0, 1300.0));
    let d = only(&r);
    assert_eq!((d.text.as_str(), d.on[1].is_some()), ("+1.180", true));
    let mut typed = rig();
    let zero = r#"{"on":"end","curve":{"item":"opening"},"t":0}"#;
    call(&mut typed, "level_mark", &format!(r#"{{"view":"far","a":{HEAD},"zero":{zero},"at":{}}}"#, at(&d))).unwrap();
    assert_eq!(only(&typed), d);
    // Moved by itself, it still counts from that line.
    let id = r.sheet().live().last().unwrap().meta.id.clone();
    let page = r.pad.active_sheet().clone();
    let place = ludwig_book::model::Place::translate(Vec2::new(0.0, 2.0));
    commit(&mut r, vec![Edit::Place { sheet: page, id: iid(&id), place }]);
    assert_eq!((only(&r).text.as_str(), only(&r).on[1].is_some()), ("+1.280", true));
}

#[test]
fn a_page_has_no_zero_of_its_own() {
    let mut r = rig();
    let why = call(&mut r, "level_mark", r#"{"a":[10,10],"at":[0,10]}"#).unwrap_err();
    assert!(why.contains("no zero"), "{why}");
    call(&mut r, "level_mark", r#"{"a":[10,10],"at":[0,10],"text":"+3.00"}"#).unwrap();
    assert_eq!((only(&r).text.as_str(), only(&r).number), ("+3.00", Number::Typed));
    let why = call(&mut r, "level_mark", r#"{"view":"far","a":[0,0],"zero":[0,10],"at":[0,10]}"#).unwrap_err();
    assert!(why.contains("a point of a line"), "{why}");
}

#[test]
fn a_leader_takes_its_words_where_it_stands() {
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"leader"}"#);
    r.pick(far(110.0, 1380.0));
    r.pick(far(-300.0, 1700.0));
    r.cmd(r#"{"do":"text","text":"Oak, oiled"}"#);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    let d = only(&r);
    assert_eq!((d.text.as_str(), d.kind, d.through.clone()), ("Oak, oiled", DimensionKind::Leader, Some(iid("far"))));
    assert_eq!((d.a, d.on[0].is_some()), (far(110.0, 1380.0), true));

    let mut typed = rig();
    let args = format!(r#"{{"view":"far","a":{HEAD},"at":{},"text":"Oak, oiled"}}"#, at(&d));
    call(&mut typed, "leader", &args).unwrap();
    assert_eq!(only(&typed), d);
    for (args, says) in [
        (r#"{"a":[0,0],"at":[5,5]}"#, "needs its words"),
        (r#"{"a":[0,0],"at":[0,0],"text":"Oak"}"#, "stand off"),
        (r#"{"a":[0,0],"at":[5,5],"text":"Oak\noiled"}"#, "one line"),
        (r#"{"a":[0,0],"at":[5,5],"zero":[0,0],"text":"Oak"}"#, "for a level mark"),
    ] {
        let why = call(&mut typed, "leader", args).unwrap_err();
        assert!(why.contains(says), "{why}");
    }
}

/// It asked for a number, and one undo left the arrow without its words (V440).
#[test]
fn a_leader_asks_for_words_and_one_undo_takes_all_of_it() {
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"leader"}"#);
    r.pick(far(110.0, 1380.0));
    r.pick(far(-300.0, 1700.0));
    assert_eq!(r.pad.chrome().talk.wants, "Type the words · Enter keeps them");
    r.cmd(r#"{"do":"text","text":"Oak, oiled"}"#);
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!(only(&r).text, "Oak, oiled");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(dimensions(&r).len(), 0, "all of it goes");
    r.cmd(r#"{"do":"redo"}"#);
    assert_eq!(only(&r).text, "Oak, oiled");
}
