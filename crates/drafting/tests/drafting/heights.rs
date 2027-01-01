//! Lines at heights of their own over one plan (2.43, V443, V444): a command that makes a line of a line works on them as they are seen from
//! above, and what it makes lies as high as what it is made of.

use crate::rig::{Rig, p, path};
use ludwig_book::edit::{Edit, History, Stamp, commit};
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_book::model::{Anchor, Body, Item, ItemId, SheetId, SheetKind};
use ludwig_book::section::{self, Side};
use ludwig_book::{Point3, Vec3};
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
    write(r, all.iter().zip(highs).map(lift).collect());
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
}

/// Writes edits that no command makes by itself.
fn write(r: &mut Rig, edits: Vec<Edit>) {
    let mut book = r.pad.book().clone();
    commit(&mut book, &mut History::default(), edits, Stamp { nonce: 9, at_ms: 9 }).unwrap();
    r.pad.command(Command::Load { book: book.to_json() }).unwrap();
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

/// By a call the way up stands beside the points, or alone: the line goes through its plane no further than those say.
#[test]
fn a_line_is_moved_up_by_call_and_nothing_else_of_it_changes() {
    let mut r = cross();
    call(&mut r, "move", r#"{"items":["l0"],"rise":500}"#);
    assert_eq!(lie(&r), [([0, 0, 2000, 0], 500), ([500, -1000, 500, 1000], 3000)]);
    call(&mut r, "move", r#"{"items":["l0","l1"],"base":[0,0],"target":[0,100],"rise":-500}"#);
    assert_eq!(lie(&r), [([0, 100, 2000, 100], 0), ([500, -900, 500, 1100], 2500)]);
    assert_eq!(r.sheet().live().next().unwrap().high, None, "back on its drawing it says no height, as before");
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(lie(&r), [([0, 0, 2000, 0], 0), ([500, -1000, 500, 1000], 3000)]);
}

#[test]
fn each_copy_of_a_row_goes_up_as_far_again() {
    let mut r = plan(&[([0.0, 0.0, 2000.0, 0.0], 100.0)]);
    call(&mut r, "copy", r#"{"items":["l0"],"base":[0,0],"target":[0,50],"rise":500,"copies":3}"#);
    let at = |n: i64| ([0, 50 * n, 2000, 50 * n], 100 + 500 * n);
    assert_eq!(lie(&r), [at(0), at(1), at(2), at(3)]);
}

/// A stair's nosings: each line of the row lies one step on and one step up.
#[test]
fn an_array_of_lines_climbs_as_one_of_solids_does() {
    let mut r = plan(&[([0.0, 0.0, 1000.0, 0.0], 100.0)]);
    call(&mut r, "array", r#"{"items":["l0"],"columns":1,"rows":4,"spacing":[0,280],"rise":170}"#);
    let at = |n: i64| ([0, 280 * n, 1000, 280 * n], 100 + 170 * n);
    assert_eq!(lie(&r), [at(0), at(1), at(2), at(3)]);
    // By hand the same, with the rise as its third number.
    let mut r = plan(&[([0.0, 0.0, 1000.0, 0.0], 100.0)]);
    r.pick(p(500.0, 0.0));
    r.cmd(r#"{"do":"run","id":"array"}"#);
    r.cmd(r#"{"do":"text","text":"[1,4,170]"}"#);
    for place in ["0,0", "0,280"] {
        crate::rig::line::typed(&mut r, place);
    }
    assert_eq!(lie(&r), [at(0), at(1), at(2), at(3)]);
}

/// What is made of a line goes where the line goes: through the plane, and up.
#[test]
fn a_solid_goes_up_with_its_outline_and_a_copy_of_both_stands_higher() {
    let mut r = plan(&[]);
    call(&mut r, "rectangle", r#"{"corners":[[0,0],[1000,1000]]}"#);
    call(&mut r, "extrude", r#"{"outline":"l0","depth":500}"#);
    call(&mut r, "move", r#"{"items":["l0"],"rise":200}"#);
    assert_eq!(stand(&r), [200]);
    call(&mut r, "copy", r#"{"items":["l0"],"rise":700}"#);
    assert_eq!(stand(&r), [200, 900]);
    // A solid that is named goes up by the same field, and takes its outline along.
    let part = r.pad.book().parts[1].meta.id.clone();
    call(&mut r, "move", &format!(r#"{{"parts":["{part}"],"rise":-900}}"#));
    assert_eq!(stand(&r), [200, 0]);
}

/// The line that a solid is made from goes up with it, so that the drawing and 3D show one thing (2.50): moved by hand or by call, turned on the
/// way, or stood on a level. While one of its places stands where it is drawn, the line stays there.
#[test]
fn a_solid_that_goes_up_takes_its_outline() {
    let mut r = plan(&[]);
    call(&mut r, "rectangle", r#"{"corners":[[0,0],[1000,1000]]}"#);
    call(&mut r, "extrude", r#"{"outline":"l0","depth":500,"name":"Slab"}"#);
    let high = |r: &Rig| r.sheet().live().next().unwrap().high;
    call(&mut r, "move", r#"{"parts":["Slab"],"rise":700}"#);
    assert_eq!((stand(&r), high(&r)), (vec![700], Some(700.0)));
    // Along and up in one step.
    call(&mut r, "move", r#"{"parts":["Slab"],"base":[0,0],"target":[300,0],"rise":-200}"#);
    assert_eq!((stand(&r), high(&r)), (vec![500], Some(500.0)));
    let line = r.sheet().live().next().unwrap();
    assert_eq!(line.place.apply(path(line).start()), p(300.0, 0.0));
    // The line takes the solid along as before, and back on the ground it says no height.
    call(&mut r, "move", r#"{"items":["l0"],"rise":-500}"#);
    assert_eq!((stand(&r), high(&r)), (vec![0], None));
    // Two places: the line goes with neither while one stands on it.
    let slab = r.pad.book().parts[0].meta.id.clone();
    call(&mut r, "array", &format!(r#"{{"part":"{slab}","columns":2,"rows":1,"spacing":[2000,0]}}"#));
    call(&mut r, "move", r#"{"parts":["Slab"],"place":1,"rise":900}"#);
    assert_eq!(high(&r), None);
}

/// The steps of a stair lie as high as they stand, and the line of its opening on the floor it is cut in.
#[test]
fn the_outlines_of_a_stair_lie_where_its_solids_stand() {
    let mut r = plan(&[]);
    call(&mut r, "box", r#"{"corners":[[-1000,-2000],[5000,2000]],"height":200,"name":"Floor"}"#);
    call(&mut r, "move", r#"{"parts":["Floor"],"rise":2800}"#);
    let floor = r.pad.book().parts.last().unwrap().meta.id.clone();
    call(&mut r, "describe", &format!(r#"{{"part":"{floor}","role":"slab"}}"#));
    call(&mut r, "stair", r#"{"from":[0,0],"to":[3000,0],"wide":1000,"storey":3000}"#);
    let (book, on) = (r.pad.book(), r.sheet());
    let of = |name: &str| {
        let part = book.parts.iter().find(|p| p.def.name == name).unwrap();
        let foot = part.def.places.iter().next().unwrap().pose.axes().unwrap().0.z;
        (section::height(on, on.item(&part.def.outline).unwrap()).unwrap(), foot)
    };
    let (line, foot) = of("Stair");
    assert!(line > 0.0 && line == foot, "{line} {foot}");
    assert_eq!(of("Floor"), (2800.0, 2800.0));
    let (line, foot) = of("Stair opening");
    assert!(line == 3000.0 && foot < 2800.0, "{line} {foot}");
}

/// The profile of a bar lies where the bar begins; one that was drawn before stays where it is.
#[test]
fn the_profile_of_a_bar_lies_where_it_begins() {
    let mut r = plan(&[]);
    call(&mut r, "bar", r#"{"radius":40,"wall":5,"lines":[[[0,0,900],[0,0,2000]],[[0,0,900],[3000,0,900]]]}"#);
    let high = |r: &Rig| r.sheet().live().map(|item| section::height(r.sheet(), item).unwrap()).collect::<Vec<_>>();
    assert_eq!(high(&r), [900.0, 900.0]);
    let mut r = plan(&[]);
    call(&mut r, "circle", r#"{"center":[0,0],"radius":40}"#);
    call(&mut r, "bar", r#"{"outline":"l0","lines":[[[0,0,900],[0,0,2000]]]}"#);
    assert_eq!(high(&r), [0.0]);
}

/// The front that every project has, so far along Y, with nothing on it.
fn front(y: f64) -> Rig {
    let mut r = upright(y);
    write(&mut r, vec![Edit::StandView { sheet: SheetId("front".into()), side: Side::Front }]);
    r.cmd(r#"{"do":"select","sheet":"front"}"#);
    r
}

/// A drawing of one's own that is seen as the front is, so far along Y, with nothing on it.
fn upright(y: f64) -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    let id = SheetId("front".into());
    let origin = Point3::new(0.0, y, 0.0);
    let frame = Frame::Plane { origin, u: Vec3::new(1.0, 0.0, 0.0), v: Vec3::new(0.0, 0.0, 1.0) };
    let anchor = Anchor::View { view: "front".into(), frame };
    write(&mut r, vec![Edit::AddSheet { id, name: "Front".into(), kind: SheetKind::Paper, anchor }]);
    r.cmd(r#"{"do":"select","sheet":"front"}"#);
    r
}

/// Where along Y the plane of its first line is.
fn along_y(r: &Rig) -> f64 {
    let line = r.sheet().live().next().unwrap();
    let Some(Frame::Plane { origin, .. }) = section::plane_of(r.sheet(), line) else { panic!("a plane") };
    assert_eq!([origin.x, origin.z], [0.0, 0.0]);
    origin.y
}

/// A drawing of one's own that is put on another plane takes its lines along, each as far from it as before.
#[test]
fn what_is_drawn_goes_along_with_its_drawing() {
    let mut r = upright(-1500.0);
    call(&mut r, "line", r#"{"refs":[[0,0],[2000,0]]}"#);
    call(&mut r, "move", r#"{"items":["l0"],"rise":500}"#);
    assert_eq!(along_y(&r), -2000.0);
    call(&mut r, "move_drawing", r#"{"normal":"y","positions":[[0,-1300,0]]}"#);
    assert_eq!(along_y(&r), -1800.0);
}

/// On a view that every project has the height runs towards who looks at it.
#[test]
fn from_the_front_a_line_comes_nearer() {
    let mut r = front(0.0);
    call(&mut r, "line", r#"{"refs":[[0,0],[2000,0]]}"#);
    assert_eq!(r.sheet().live().map(|i| i.high).collect::<Vec<_>>(), [Some(0.0)]);
    call(&mut r, "move", r#"{"items":["l0"],"rise":500}"#);
    assert_eq!(r.sheet().live().next().unwrap().high, Some(500.0));
    assert_eq!(along_y(&r), -500.0);
}

/// Neither a way through the plane nor one up is no move, and half of a way says what it lacks.
#[test]
fn a_move_that_goes_nowhere_is_refused() {
    let mut r = cross();
    let id = ids(&r)[0].clone();
    for (more, why) in [
        (r#""base":[0,0],"target":[0,0]"#, "coincide"),
        (r#""rise":0"#, "base"),
        (r#""base":[0,0],"rise":500"#, "target"),
        (r#""rise":1e12"#, "leaves model space"),
    ] {
        let args = json::parse(&format!(r#"{{"items":["{id}"],{more}}}"#)).unwrap();
        let said = r.pad.call("move", &args, vec![]).unwrap_err().to_string();
        assert!(said.contains(why), "{more}: {said}");
    }
}
