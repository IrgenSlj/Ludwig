//! One end of solids pulled in the 3D view (1.3a): Stretch, a solid, a place near the end that goes, and where to.

use super::scale::sizes;
use super::*;

/// A row of two blocks of 1000 by 200 by 300, the second 3000 further on.
fn blocks() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    call(&mut r, "box", r#"{"corners":[[0,0],[1000,200]],"height":300,"name":"Block"}"#);
    let block = part(&r, "Block").id().0;
    call(&mut r, "array", &format!(r#"{{"part":"{block}","columns":2,"rows":1,"spacing":[3000,0]}}"#));
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"3d"}"#);
    r
}

const ONE: [i64; 3] = [500, 100, 0];
const TWO: [i64; 3] = [3500, 100, 0];

fn block(size: [i64; 3], places: &[[i64; 3]]) -> (String, [i64; 3], Vec<[i64; 3]>) {
    ("Block".into(), size, places.to_vec())
}

/// Stretch with the block at this place in hand.
fn stretch(place: u32) -> Rig {
    let mut r = blocks();
    run(&mut r, "stretch");
    let id = part(&r, "Block").id().0;
    r.cmd(&format!(r#"{{"do":"part","part":"{id}","place":{place}}}"#));
    r
}

#[test]
fn a_block_gets_longer_where_its_end_is_pulled_to_and_is_shown_on_the_way() {
    let mut r = blocks();
    run(&mut r, "stretch");
    assert!(!r.pad.chrome().aims, "what to stretch is picked first");
    let mut r = stretch(1);
    assert!(r.pad.chrome().aims);
    assert!(wants(&r).contains("near the end that goes"), "{}", wants(&r));
    corner(&mut r, [4000.0, 0.0, 0.0]);
    sight(&mut r, [4500.0, 0.0, 0.0], true, false);
    let view = r.pad.space().unwrap();
    let far = view.edges.iter().flatten().map(|p| p.x).fold(0.0, f64::max);
    assert_eq!((far.round(), view.was.is_empty()), (4500.0, false));
    corner(&mut r, [4500.0, 0.0, 0.0]);
    // Both blocks are one, so both get longer at that end.
    assert_eq!(sizes(&r), [block([1500, 200, 300], &[[750, 100, 0], [3750, 100, 0]])], "{}", notice(&mut r));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(sizes(&r), [block([1000, 200, 300], &[ONE, TWO])]);
}

#[test]
fn a_length_is_typed_the_way_the_pointer_is() {
    for (from, over, then) in [
        ([4000.0, 0.0, 0.0], [4010.0, 0.0, 0.0], block([1400, 200, 300], &[[700, 100, 0], [3700, 100, 0]])),
        ([3000.0, 0.0, 0.0], [2900.0, 0.0, 0.0], block([1400, 200, 300], &[[300, 100, 0], [3300, 100, 0]])),
        ([4000.0, 0.0, 300.0], [4000.0, 0.0, 330.0], block([1000, 200, 700], &[ONE, TWO])),
        ([4000.0, 0.0, 0.0], [4000.0, 0.0, -30.0], block([1000, 200, 700], &[[500, 100, -400], [3500, 100, -400]])),
    ] {
        let mut r = stretch(1);
        corner(&mut r, from);
        sight(&mut r, over, true, false);
        typed(&mut r, "400");
        assert_eq!(sizes(&r), [then], "{from:?}: {}", notice(&mut r));
    }
}

#[test]
fn only_the_one_that_was_picked_gets_longer_when_c_says_so() {
    let mut r = stretch(1);
    assert!(wants(&r).contains("C changes only this one"), "{}", wants(&r));
    r.cmd(r#"{"do":"run","id":"close","key":"c"}"#);
    assert!(wants(&r).contains("C changes all of them"), "{}", wants(&r));
    corner(&mut r, [4000.0, 0.0, 0.0]);
    corner(&mut r, [4500.0, 0.0, 0.0]);
    let mut all = sizes(&r);
    ludwig_math::sorted::sort_by(&mut all, |a, b| a.1.cmp(&b.1));
    assert_eq!(all, [block([1000, 200, 300], &[ONE]), ("Block copy".into(), [1500, 200, 300], vec![[3750, 100, 0]])]);
}

#[test]
fn what_can_not_get_longer_so_is_refused_and_the_first_place_stays_in_hand() {
    let mut r = stretch(1);
    corner(&mut r, [4000.0, 0.0, 0.0]);
    corner(&mut r, [2000.0, 0.0, 0.0]);
    assert!(notice(&mut r).contains("fold over"), "{}", notice(&mut r));
    assert_eq!(sizes(&r), [block([1000, 200, 300], &[ONE, TWO])]);
    corner(&mut r, [3600.0, 0.0, 0.0]);
    assert_eq!(sizes(&r)[0].1, [600, 200, 300]);
}

#[test]
fn an_end_is_held_to_an_axis_once_it_is_picked() {
    let mut r = stretch(1);
    run(&mut r, "lock_axis");
    typed(&mut r, "400");
    assert_eq!(sizes(&r)[0].1, [1000, 200, 300], "which end goes is not said yet");
    let mut r = stretch(1);
    corner(&mut r, [4000.0, 0.0, 300.0]);
    run(&mut r, "lock_axis");
    typed(&mut r, "400");
    assert_eq!(sizes(&r), [block([1000, 200, 700], &[ONE, TWO])], "{}", notice(&mut r));
}

#[test]
fn all_that_is_picked_before_it_gets_longer_together() {
    let mut r = blocks();
    call(&mut r, "box", r#"{"corners":[[3000,1000],[4000,1200]],"height":300,"name":"Other"}"#);
    let [block_id, other] = ["Block", "Other"].map(|name| part(&r, name).id().0);
    run(&mut r, "stretch");
    assert_eq!(wants(&r), "Pick the solid to stretch", "in 3D no window is drawn");
    run(&mut r, "select");
    r.cmd(&format!(
        r#"{{"do":"parts","parts":[{{"part":"{block_id}","place":1}},{{"part":"{other}","place":0}}],"more":false}}"#
    ));
    run(&mut r, "stretch");
    assert!(r.pad.chrome().aims, "{}", wants(&r));
    corner(&mut r, [4000.0, 0.0, 0.0]);
    corner(&mut r, [4500.0, 0.0, 0.0]);
    let long: Vec<_> = sizes(&r).into_iter().map(|(name, size, _)| (name, size[0])).collect();
    assert_eq!(long, [("Block".into(), 1500), ("Other".into(), 1500)], "{}", notice(&mut r));
}
