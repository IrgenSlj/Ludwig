//! The drafting tools plugged into the pad's session, driven by pointer events, against the same items built from a
//! typed batch of references (the experiment for PLANE D5): the hand and a program meet in the same bits.

use crate::rig::{Rig, bits, path, typed};
use ludwig_book::model::ItemId;
use ludwig_book::paint::Geom;
use ludwig_drafting::ENTRIES;
use ludwig_drafting::refs::{self, CurveRef, Ref, TOL};
use ludwig_plane::snap::On;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::tool::GUIDE;
use ludwig_sketchbook::tool::catalogue::Catalogue;

fn rig() -> Rig {
    Rig::new(Catalogue::with(&ENTRIES))
}

#[test]
fn the_tools_keep_the_catalogues_rules() {
    let c = Catalogue::with(&ENTRIES);
    assert_eq!(c.faults(), Vec::<String>::new());
    assert!(std::ptr::eq(c.find("line").unwrap(), &ENTRIES[0]), "line replaces the pad's");
    assert!(std::ptr::eq(c.find("polyline").unwrap(), &ENTRIES[1]));
}

#[test]
fn a_line_by_hand_is_the_typed_batch_to_the_bit() {
    let mut r = rig();
    let mut curves = r.curves();
    let mut typed = typed();
    let points = refs::points(&curves, &typed, TOL).unwrap();
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    for &p in &points {
        r.pick(p);
    }
    r.pick(points[0]);
    let hand = r.drawn();
    assert_eq!(hand.len(), 4, "a path per segment");
    r.pick(points[2]);
    assert_eq!(r.drawn().len(), 4, "a pick on the chain's start ended it");
    // The batch closes on the start of the segment it made first.
    typed.push(Ref::On(On::End { curve: CurveRef { item: ItemId(hand[0].meta.id.clone()), span: 0 }, t: 0.0 }));
    let mut ids = hand.iter().map(|i| ItemId(i.meta.id.clone()));
    let batch = refs::lines(&mut curves, &typed, || ids.next().unwrap(), TOL).unwrap();
    for (item, (id, p)) in hand.iter().zip(&batch) {
        assert_eq!(item.meta.id, id.0);
        assert_eq!(bits(path(item)), bits(p), "{}", id.0);
    }
    assert_eq!(path(&hand[1]).start(), points[1], "the crossing, not the cursor");
}

#[test]
fn a_polyline_by_hand_is_the_typed_batch_to_the_bit() {
    let mut r = rig();
    let points = refs::points(&r.curves(), &typed(), TOL).unwrap();
    r.cmd(r#"{"do":"pick","tool":"polyline"}"#);
    for &p in &points {
        r.pick(p);
    }
    assert!(r.drawn().is_empty(), "nothing kept while the polyline is open");
    r.pick(points[0]);
    let hand = r.drawn();
    let [item] = hand.as_slice() else { panic!("one path, got {}", hand.len()) };
    assert!(path(item).closed(), "a pick on the start closes it");
    let batch = refs::polyline(&r.curves(), &typed(), true, TOL).unwrap();
    assert_eq!(bits(path(item)), bits(&batch));
    assert_eq!(path(item).curves().len(), 4);
}

#[test]
fn a_zero_length_pick_is_not_taken() {
    let mut r = rig();
    let points = refs::points(&r.curves(), &typed(), TOL).unwrap();
    r.cmd(r#"{"do":"pick","tool":"polyline"}"#);
    r.pick(points[0]);
    r.pick(points[0]);
    r.pick(points[1]);
    r.cmd(r#"{"do":"finish"}"#);
    let hand = r.drawn();
    assert_eq!(path(&hand[0]).curves().len(), 1, "the second pick on the start was not taken");
}

#[test]
fn the_draft_marks_the_target() {
    let mut r = rig();
    let points = refs::points(&r.curves(), &typed(), TOL).unwrap();
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    r.take_draft();
    let at = r.pad.viewport().to_screen(points[1]);
    r.ev(Phase::Move, at);
    let draft = r.take_draft().expect("a hover draws a draft");
    assert!(draft.iter().any(|p| p.colour == GUIDE && matches!(p.geom, Geom::Lines { .. })), "{draft:?}");
    r.cmd(r#"{"do":"pick","tool":"polyline"}"#);
    r.pick(points[0]);
    r.pick(points[1]);
    let draft = r.take_draft().expect("a pick draws the chain");
    assert!(draft.iter().any(|p| p.colour != GUIDE), "the chain shows with the pointer on its last point");
}

#[test]
fn a_line_being_drawn_shows_its_made_type_as_it_will_be() {
    let mut r = rig();
    let points = refs::points(&r.curves(), &typed(), TOL).unwrap();
    r.cmd(r#"{"do":"pick","tool":"polyline"}"#);
    r.cmd(r#"{"do":"style","dash":"made 10@40 -3 0 -3"}"#);
    r.pick(points[0]);
    r.pick(points[1]);
    let draft = r.take_draft().expect("a pick draws the chain");
    let strengths: Vec<u32> = draft.iter().filter(|p| p.colour != GUIDE).map(|p| p.colour.0 & 0xff).collect();
    assert!(strengths.contains(&102) && strengths.contains(&255), "faint lines, strong dots: {strengths:?}");
}
