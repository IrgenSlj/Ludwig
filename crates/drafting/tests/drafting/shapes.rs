//! Combine, and the offset of a region with islands (F2): closed paths made one, cut or shared, and what was measured on them.

use crate::pieces::{call, dimension, paths, rig};
use crate::rig::Rig;
use crate::rig::p;
use ludwig_math::sorted::sort_by;
use ludwig_plane::curve::Curve;
use ludwig_plane::path::Path;

/// Rooms by their corners; their ids.
fn rooms(corners: &[[f64; 4]]) -> (Rig, Vec<String>) {
    let mut r = rig();
    for [x0, y0, x1, y1] in corners {
        call(&mut r, "rectangle", &format!(r#"{{"corners":[[{x0},{y0}],[{x1},{y1}]]}}"#)).unwrap();
    }
    let ids = paths(&r).into_iter().map(|(id, _)| id).collect();
    (r, ids)
}

fn combine(r: &mut Rig, ids: &[String], how: &str) -> Result<(), String> {
    let named = ids.iter().map(|i| format!("\"{i}\"")).collect::<Vec<_>>().join(",");
    call(r, "combine", &format!(r#"{{"items":[{named}],"how":"{how}"}}"#))
}

fn round(path: &Path) -> f64 {
    path.curves().iter().map(Curve::length).sum()
}

/// A dimension from an end of one edge to an end of another.
fn measure(r: &mut Rig, a: (&str, usize, u8), b: (&str, usize, u8)) {
    let end = |(id, span, t)| format!(r#"{{"on":"end","curve":{{"item":"{id}","span":{span}}},"t":{t}}}"#);
    call(r, "dimension", &format!(r#"{{"a":{},"b":{},"line":[50,-20]}}"#, end(a), end(b))).unwrap();
}

#[test]
fn a_bay_joined_to_a_room_is_one_outline_and_the_overall_dimension_holds() {
    let (mut r, ids) = rooms(&[[0.0, 0.0, 100.0, 60.0], [80.0, 20.0, 140.0, 40.0]]);
    // From the room's left lower corner to the bay's right lower one.
    measure(&mut r, (&ids[0], 0, 0), (&ids[1], 0, 1));
    let was = dimension(&r);
    combine(&mut r, &ids, "union").unwrap();
    let all = paths(&r);
    assert!(all.len() == 1 && all[0].0 == ids[0], "{all:?}");
    assert_eq!((all[0].1.curves().len(), round(&all[0].1)), (8, 400.0));
    let d = dimension(&r);
    assert!((d.a, d.b, d.unresolved) == (was.a, was.b, false), "{d:?}");
    call(&mut r, "move", &format!(r#"{{"items":["{}"],"base":[0,0],"target":[0,30]}}"#, ids[0])).unwrap();
    let d = dimension(&r);
    assert_eq!((d.a, d.b, d.unresolved), (p(0.0, 30.0), p(140.0, 50.0), false), "it follows the one outline");
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(paths(&r).len(), 2, "one step");
}

#[test]
fn a_shape_is_cut_by_others_and_what_two_share_is_kept() {
    let (mut r, ids) = rooms(&[[0.0, 0.0, 100.0, 60.0], [40.0, -10.0, 50.0, 70.0], [80.0, 20.0, 90.0, 30.0]]);
    combine(&mut r, &ids, "cut").unwrap();
    let all = paths(&r);
    let mut long: Vec<f64> = all.iter().map(|(_, path)| round(path)).collect();
    sort_by(&mut long, f64::total_cmp);
    assert_eq!(long, [40.0, 200.0, 220.0], "two pieces and the hole in one of them");
    let (mut r, ids) = rooms(&[[0.0, 0.0, 100.0, 60.0], [80.0, 20.0, 140.0, 40.0]]);
    combine(&mut r, &ids, "common").unwrap();
    assert_eq!(round(&paths(&r)[0].1), 80.0);
}

#[test]
fn what_cannot_be_combined_is_refused_in_words() {
    let (mut r, ids) = rooms(&[[0.0, 0.0, 10.0, 10.0], [50.0, 0.0, 60.0, 10.0], [-5.0, -5.0, 20.0, 20.0]]);
    call(&mut r, "line", r#"{"refs":[[0,100],[100,100]]}"#).unwrap();
    let line = paths(&r)[3].0.clone();
    for (ids, how, said) in [
        (vec![&ids[0], &ids[1]], "common", "share nothing"),
        (vec![&ids[0], &ids[2]], "cut", "nothing would be left"),
        (vec![&ids[0], &line], "union", "closed path"),
        (vec![&ids[0], &ids[0]], "union", "same path"),
        (vec![&ids[0]], "union", "two closed paths"),
        (vec![&ids[0], &ids[1]], "both", "union, cut or common"),
    ] {
        let why = combine(&mut r, &ids.into_iter().cloned().collect::<Vec<_>>(), how).unwrap_err();
        assert!(why.contains(said), "{why}");
    }
}

#[test]
fn by_hand_the_first_shape_takes_each_other_one() {
    let (mut r, ids) = rooms(&[[0.0, 0.0, 100.0, 60.0], [80.0, 20.0, 140.0, 40.0], [-20.0, 10.0, 10.0, 30.0]]);
    r.cmd(r#"{"do":"pick","tool":"combine"}"#);
    for at in [p(50.0, 60.0), p(140.0, 30.0), p(-20.0, 20.0)] {
        r.pick(at);
    }
    let all = paths(&r);
    assert!(all.len() == 1 && all[0].0 == ids[0], "{all:?}");
    assert_eq!(all[0].1.curves().len(), 12);
}

#[test]
fn a_region_with_an_island_is_offset_as_one() {
    let (mut r, _) = rooms(&[[0.0, 0.0, 100.0, 60.0], [40.0, 20.0, 60.0, 40.0]]);
    let long = |r: &Rig| paths(r)[2..].iter().map(|(_, path)| round(path)).collect::<Vec<_>>();
    call(&mut r, "offset", r#"{"at":[10,10],"side":"inside","distance":5}"#).unwrap();
    assert_eq!(long(&r), [280.0, 120.0], "the walls come in, the island grows");
    r.cmd(r#"{"do":"undo"}"#);
    call(&mut r, "offset", r#"{"at":[10,10],"side":"outside","distance":5}"#).unwrap();
    assert_eq!(long(&r), [360.0, 40.0]);
    r.cmd(r#"{"do":"undo"}"#);
    let why = call(&mut r, "offset", r#"{"at":[10,10],"side":"left","distance":5}"#).unwrap_err();
    assert!(why.contains("inside or outside"), "{why}");
    // By hand: a pick in the region, away from any line, then one on the side to go to.
    r.cmd(r#"{"do":"pick","tool":"offset"}"#);
    r.cmd(r#"{"do":"text","text":"10"}"#);
    r.pick(p(20.0, 30.0));
    r.pick(p(20.0, 31.0));
    assert_eq!(long(&r), [120.0, 120.0], "at ten walls and island meet, and two pieces are left");
}
