//! While a command waits for a place, two quick clicks close together are two places, on a drawing as in 3D: the second one was
//! taken for a double click and lost, and a bar could not be stood up by two clicks at one place (V440).

use crate::rig::Rig;
use crate::rig::line::{ludwig, start, talk, tools, ways};
use ludwig_book::model::How;
use ludwig_ops::modes::Mode;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::{Point2, Vec2};

/// They draw or sweep as the hand goes and wait for no place: a click is a dot, and what is drawn fast is thinner.
const FREE: [&str; 19] = [
    "free",
    "pencil",
    "pen",
    "ink",
    "brush",
    "marker",
    "chalk",
    "pastel",
    "charcoal",
    "ink_wash",
    "coffee",
    "watercolour",
    "spray",
    "oil",
    "acrylic",
    "knife",
    "hair",
    "bristle",
    "circle_hatch",
];
/// A double click on one place ends what these draw; the second click 12 px aside is a point of it.
const ENDS: [&str; 3] = ["line", "polyline", "smooth_curve"];

/// Clicks at each place in turn, `gap` ms from one release to the next press, and then lets time pass.
fn clicks(r: &mut Rig, places: &[Point2], gap: f64) {
    for at in places {
        r.ev(Phase::Move, *at);
        r.ev(Phase::Down, *at);
        r.ev(Phase::Up, *at);
        r.t += gap;
        r.pad.tick(r.t);
    }
    r.t += 1000.0;
    r.pad.tick(r.t);
}

/// What there is after it: the marks, the solids, and what the command wants next.
fn left(r: &Rig) -> String {
    let marks: Vec<_> = r
        .pad
        .book()
        .sheets
        .iter()
        .flat_map(|s| s.items.iter().map(|i| format!("{} {:?} {:?} {:?}", s.id().0, i.meta.deleted, i.body, i.place)))
        .collect();
    let solids: Vec<_> = r.pad.book().parts.iter().map(|p| format!("{} {:?}", p.meta.deleted, p.def)).collect();
    format!("{} {:?}\n{}\n{}", r.pad.chrome().current, talk(r), marks.join("\n"), solids.join("\n"))
}

#[test]
fn quick_clicks_do_what_slow_ones_do_with_each_command() {
    let mut lost = Vec::new();
    let mut tried = 0;
    for (mode, e) in tools().into_iter().filter(|(_, e)| !FREE.contains(&e.id)) {
        let mut first = ludwig(mode);
        start(&mut first, e.id);
        for turn in 0..ways(&talk(&first)) {
            for aside in [0.0, 12.0] {
                if aside == 0.0 && ENDS.contains(&e.id) {
                    continue;
                }
                let from = Point2::new(430.0, 260.0);
                let places = [from, from + Vec2::new(aside, 0.0), Point2::new(560.0, 150.0)];
                let [slow, quick] = [900.0, 100.0].map(|gap| {
                    let mut r = ludwig(mode);
                    r.in_2d();
                    r.cmd(&format!(r#"{{"do":"mode","mode":"{}"}}"#, mode.id()));
                    start(&mut r, e.id);
                    (0..turn).for_each(|_| r.cmd(r#"{"do":"cycle"}"#));
                    r.t += 1000.0;
                    r.pad.tick(r.t);
                    clicks(&mut r, &places, gap);
                    left(&r)
                });
                tried += 1;
                if slow != quick {
                    lost.push(format!("{} way {turn}, {aside} px aside", e.id));
                }
            }
        }
    }
    assert!(tried > 150, "{tried}");
    assert!(lost.is_empty(), "{} of {tried}\n{}", lost.len(), lost.join("\n"));
}

#[test]
fn a_double_click_stands_a_bar_up_and_still_ends_a_line() {
    let mut r = ludwig(Mode::Solid);
    r.in_2d();
    r.cmd(r#"{"do":"mode","mode":"3d"}"#);
    start(&mut r, "bar");
    let had = r.pad.book().parts.len();
    let at = Point2::new(430.0, 260.0);
    clicks(&mut r, &[at, at], 100.0);
    let made = &r.pad.book().parts[had..];
    assert_eq!(made.len(), 1, "{:?}", talk(&r));
    assert!(matches!(made[0].def.how, How::Depth(d) if d == 3000.0), "{:?}", made[0].def.how);

    let mut r = ludwig(Mode::Design);
    let had = r.drawn().len();
    start(&mut r, "line");
    clicks(&mut r, &[at, Point2::new(530.0, 260.0), Point2::new(530.0, 260.0)], 100.0);
    assert_eq!((r.drawn().len(), talk(&r).settings.len()), (had + 1, 0), "one line, and none in progress");
}
