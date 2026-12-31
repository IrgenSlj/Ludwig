//! Lines at heights of their own over one plan (2.43, V443, V444): a command that makes a line of a line works on them as they are seen from
//! above, and what it makes lies as high as what it is made of.

use crate::rig::{Rig, p, path};
use ludwig_book::edit::{Edit, History, Stamp, commit};
use ludwig_book::json;
use ludwig_book::model::{Body, Item, ItemId};
use ludwig_drafting::ENTRIES;
use ludwig_math::sorted::sort_by;
use ludwig_sketchbook::gesture::Mods;
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::tool::catalogue::Catalogue;

/// A plan with these lines, each from one place to another and so high, called l0, l1 and so on.
fn plan(lines: &[([f64; 4], f64)]) -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    r.cmd(r#"{"do":"new_figure","name":"Plan"}"#);
    for ([x, y, to_x, to_y], _) in lines {
        call(&mut r, "line", &format!(r#"{{"refs":[[{x},{y}],[{to_x},{to_y}]]}}"#));
    }
    lifted(&mut r, &lines.iter().map(|(_, high)| *high).collect::<Vec<_>>());
    r
}

/// Lays what is on the plan so high, one after another.
fn lifted(r: &mut Rig, highs: &[f64]) {
    let (sheet, all) = (r.sheet().id(), ids(r));
    let lift =
        |(id, high): (&String, &f64)| Edit::Lift { sheet: sheet.clone(), id: ItemId(id.clone()), high: Some(*high) };
    let mut book = r.pad.book().clone();
    let stamp = Stamp { nonce: 9, at_ms: 9 };
    commit(&mut book, &mut History::default(), all.iter().zip(highs).map(lift).collect(), stamp).unwrap();
    r.pad.command(Command::Load { book: book.to_json() }).unwrap();
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
}

fn call(r: &mut Rig, id: &str, args: &str) {
    let all = ids(r);
    // `l0` in the arguments is the first line of the plan.
    let args = all
        .iter()
        .enumerate()
        .fold(args.to_owned(), |args, (n, id)| args.replace(&format!("l{n}\""), &format!("{id}\"")));
    let proposal = r.pad.call(id, &json::parse(&args).unwrap(), vec![]).map_err(|e| e.to_string()).unwrap();
    let (base, id) = (proposal.base, proposal.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
}

fn ids(r: &Rig) -> Vec<String> {
    r.sheet().live().map(|i| i.meta.id.clone()).collect()
}

/// Where each line of the plan starts and ends, whole mm, and how high it lies.
fn lie(r: &Rig) -> Vec<([i64; 4], i64)> {
    let ends = |i: &Item| {
        let [a, b] = [path(i).start(), path(i).end()].map(|p| i.place.apply(p));
        ([a.x, a.y, b.x, b.y].map(|n| n.round() as i64), i.high.unwrap_or(0.0) as i64)
    };
    r.sheet().live().filter(|i| matches!(i.body, Body::Path(_))).map(ends).collect()
}

/// One at 0 along x and one at 3000 across it.
fn cross() -> Rig {
    plan(&[([0.0, 0.0, 2000.0, 0.0], 0.0), ([500.0, -1000.0, 500.0, 1000.0], 3000.0)])
}

#[test]
fn two_lines_that_cross_as_they_are_seen_are_trimmed_each_at_its_height() {
    let mut r = cross();
    // The middle of the upper one goes: what is left is two lines, both up there.
    call(&mut r, "line", r#"{"refs":[[0,500],[2000,500]]}"#);
    call(&mut r, "trim", r#"{"pick":{"curve":{"item":"l1"},"near":[500,250]}}"#);
    let mut all = lie(&r);
    sort_by(&mut all, |a, b| a.cmp(b));
    let upper = [([500, -1000, 500, 0], 3000), ([500, 500, 500, 1000], 3000)];
    assert_eq!(all, [([0, 0, 2000, 0], 0), ([0, 500, 2000, 500], 0), upper[0], upper[1]]);
}

#[test]
fn a_corner_of_two_heights_is_rounded_and_the_arc_lies_with_the_first() {
    for (heights, arc) in [([3000.0, 0.0], 3000), ([0.0, 3000.0], 0)] {
        let mut r = plan(&[([0.0, 0.0, 2000.0, 0.0], heights[0]), ([0.0, 0.0, 0.0, 2000.0], heights[1])]);
        let picks = r#"{"curve":{"item":"l0"},"near":[1000,0]},{"curve":{"item":"l1"},"near":[0,1000]}"#;
        call(&mut r, "fillet", &format!(r#"{{"picks":[{picks}],"radius":300}}"#));
        let highs: Vec<i64> = lie(&r).iter().map(|(_, high)| *high).collect();
        assert_eq!(highs, [heights[0] as i64, heights[1] as i64, arc]);
    }
}

#[test]
fn lines_of_two_heights_that_meet_as_they_are_seen_are_joined_at_the_first_one_s() {
    let mut r = plan(&[([0.0, 0.0, 1000.0, 0.0], 3000.0), ([1000.0, 0.0, 1000.0, 1000.0], 0.0)]);
    call(&mut r, "join", r#"{"items":["l0","l1"]}"#);
    assert_eq!(lie(&r), [([0, 0, 1000, 1000], 3000)]);
}

#[test]
fn what_is_made_of_a_line_lies_as_high() {
    let up = |r: &Rig, n: usize| {
        let all = lie(r);
        assert_eq!((all.len(), all.iter().all(|(_, high)| *high == 3000)), (n, true), "{all:?}");
    };
    let one = || plan(&[([0.0, 0.0, 2000.0, 0.0], 3000.0)]);
    let mut r = one();
    call(&mut r, "offset", r#"{"item":"l0","side":"left","distance":100}"#);
    up(&r, 2);
    let mut r = one();
    call(&mut r, "copy", r#"{"items":["l0"],"base":[0,0],"target":[0,1000],"copies":3}"#);
    up(&r, 4);
    let mut r = one();
    call(&mut r, "mirror", r#"{"items":["l0"],"base":[0,500],"target":[1000,500],"copy":true}"#);
    up(&r, 2);
    let mut r = one();
    call(&mut r, "array", r#"{"items":["l0"],"columns":1,"rows":3,"spacing":[1200,900]}"#);
    up(&r, 3);
    let mut r = one();
    call(&mut r, "break", r#"{"item":"l0","at":[500,0]}"#);
    up(&r, 2);
}

#[test]
fn a_shape_cut_in_two_by_one_below_it_stays_at_its_height() {
    let mut r = plan(&[]);
    call(&mut r, "rectangle", r#"{"corners":[[0,0],[1000,1000]]}"#);
    call(&mut r, "rectangle", r#"{"corners":[[400,-100],[600,1100]]}"#);
    lifted(&mut r, &[3000.0, 0.0]);
    call(&mut r, "combine", r#"{"items":["l0","l1"],"how":"cut"}"#);
    let highs: Vec<Option<f64>> = r.sheet().live().map(|i| i.high).collect();
    assert_eq!(highs, [Some(3000.0); 2]);
}

#[test]
fn a_copy_dragged_by_hand_lies_as_high() {
    let mut r = plan(&[([0.0, 0.0, 2000.0, 0.0], 3000.0)]);
    r.pick(p(700.0, 0.0));
    r.mods = Mods { alt: true, ..Mods::default() };
    r.drag(p(700.0, 0.0), p(700.0, 600.0));
    let all = lie(&r);
    assert_eq!((all.len(), all.iter().all(|(_, high)| *high == 3000)), (2, true), "{all:?}");
}

#[test]
fn what_the_eraser_leaves_of_a_line_lies_as_high() {
    let mut r = plan(&[([0.0, 0.0, 2000.0, 0.0], 0.0)]);
    r.cmd(r#"{"do":"pick","tool":"pencil"}"#);
    r.drag(p(0.0, 500.0), p(2000.0, 500.0));
    let lines = r.sheet().live().count();
    lifted(&mut r, &[0.0, 3000.0]);
    r.cmd(r#"{"do":"pick","tool":"circle_eraser"}"#);
    r.drag(p(1000.0, 300.0), p(1000.0, 700.0));
    let all: Vec<Option<f64>> = r.sheet().live().map(|i| i.high).collect();
    assert_eq!((lines, all), (2, vec![None, Some(3000.0), Some(3000.0)]));
}

/// A block is flat: what is in it lies as high as its copy, and as high as that once it is taken apart.
#[test]
fn a_block_lies_as_high_as_what_it_was_made_of() {
    let mut r = plan(&[([0.0, 0.0, 1000.0, 0.0], 3000.0), ([0.0, 0.0, 0.0, 1000.0], 3000.0)]);
    let highs = |r: &Rig| r.sheet().live().map(|i| i.high).collect::<Vec<_>>();
    call(&mut r, "make_block", r#"{"items":["l0","l1"],"base":[0,0],"name":"Post"}"#);
    assert_eq!(highs(&r), [Some(3000.0)]);
    call(&mut r, "take_apart", r#"{"item":"l0"}"#);
    assert_eq!(highs(&r), [Some(3000.0); 2]);
}

/// How high the first place of each solid stands, whole mm.
fn stand(r: &Rig) -> Vec<i64> {
    let foot =
        |p: &ludwig_book::model::Part| p.def.places.iter().next().unwrap().pose.axes().unwrap().0.z.round() as i64;
    r.pad.book().parts.iter().filter(|p| !p.meta.deleted).map(foot).collect()
}

#[test]
fn a_solid_starts_from_the_height_of_its_outline() {
    let mut r = plan(&[]);
    call(&mut r, "rectangle", r#"{"corners":[[0,0],[1000,1000]]}"#);
    lifted(&mut r, &[3000.0]);
    call(&mut r, "extrude", r#"{"outline":"l0","depth":500}"#);
    assert_eq!(stand(&r), [3000]);
    // By hand as by call: the outline that is picked says from where.
    let mut r = plan(&[]);
    call(&mut r, "rectangle", r#"{"corners":[[0,0],[1000,1000]]}"#);
    lifted(&mut r, &[3000.0]);
    r.cmd(r#"{"do":"pick","tool":"extrude"}"#);
    r.pick(p(500.0, 0.0));
    crate::rig::line::typed(&mut r, "500");
    assert_eq!(stand(&r), [3000]);
}

#[test]
fn a_swept_solid_stands_on_its_path() {
    let mut r = plan(&[]);
    call(&mut r, "rectangle", r#"{"corners":[[0,0],[100,100]]}"#);
    call(&mut r, "line", r#"{"refs":[[500,0],[2500,0]]}"#);
    lifted(&mut r, &[0.0, 3000.0]);
    call(&mut r, "sweep", r#"{"outline":"l0","item":"l1"}"#);
    assert_eq!(stand(&r), [3000]);
}

/// A closed line in the outline is a hole when it lies on the same plane: one below or above it is another thing.
#[test]
fn a_shape_at_another_height_is_no_hole() {
    for (high, holes) in [(3000.0, 1), (0.0, 0)] {
        let mut r = plan(&[]);
        call(&mut r, "rectangle", r#"{"corners":[[0,0],[1000,1000]]}"#);
        call(&mut r, "rectangle", r#"{"corners":[[200,200],[400,400]]}"#);
        lifted(&mut r, &[3000.0, high]);
        call(&mut r, "extrude", r#"{"outline":"l0","depth":500}"#);
        assert_eq!(r.pad.book().parts[0].def.holes.len(), holes, "{high}");
    }
}
