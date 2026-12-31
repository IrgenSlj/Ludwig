//! A line held to an instrument's edge goes on round its corner (2.4, V280).
//!
//! The rig's canvas is 800×600 px with the sheet origin at its centre; one mm is 3.78 px. The set square's right angle
//! lies at (−70, −70), its legs along x and y.

use crate::rig::Rig;
use ludwig_book::cache::Derived;
use ludwig_book::edit::{Edit, History, Stamp, commit};
use ludwig_book::model::{Body, EdgeAlignment, Guide, Item, ItemId, Stroke};
use ludwig_book::outline::{Node, trace};
use ludwig_book::paint::{Geom, Part};
use ludwig_book::pen::Pen;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::taps::Pointer;

const PX: f64 = 96.0 / 25.4;
const LEG: f64 = 141.421_356_237_309_5;
const CORNERS: [Point2; 3] =
    [Point2::new(-70.0, -70.0), Point2::new(LEG - 70.0, -70.0), Point2::new(-70.0, LEG - 70.0)];

fn squared() -> Rig {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"prefs","prefs":{"desk":[{"kind":"square45","at":[-70,-70],"dir":[1,0],"out":false,"size":1}]}}"#);
    r.cmd(r#"{"do":"pick","tool":"square45"}"#);
    r
}

fn items(r: &Rig) -> Vec<Item> {
    r.pad.book().sheet(r.pad.active_sheet()).unwrap().live().cloned().collect()
}

fn stroke(item: &Item) -> &Stroke {
    let Body::Stroke(s) = &item.body else { panic!("a stroke") };
    s
}

/// Draws through these places of the sheet, in steps of 8 px.
fn draw(r: &mut Rig, through: &[Point2]) {
    let px = |p: Point2| (400.0 + p.x * PX, 300.0 - p.y * PX);
    let (x, y) = px(through[0]);
    r.down(x, y);
    for w in through.windows(2) {
        let n = (w[0].distance(w[1]) * PX / 8.0).ceil();
        for i in 1..=n as usize {
            let (x, y) = px(w[0].lerp(w[1], i as f64 / n));
            r.mv(x, y);
        }
    }
    let (x, y) = px(through[through.len() - 1]);
    r.up(x, y);
    r.settle();
}

/// Round the square, 1.5 mm off it, from the middle of its foot and back there.
fn round() -> Vec<Point2> {
    let p = Point2::new;
    vec![p(0.0, -71.5), p(74.5, -71.5), p(74.5, -69.5), p(-68.0, 75.0), p(-71.5, 75.0), p(-71.5, -71.5), p(-1.0, -71.5)]
}

/// How far a point lies outside the square; below zero inside.
fn outside(p: Point2) -> f64 {
    let d = p - CORNERS[0];
    (-d.x).max(-d.y).max((d.x + d.y - LEG) * std::f64::consts::FRAC_1_SQRT_2)
}

#[test]
fn a_line_goes_round_a_set_square_with_three_sharp_corners_and_is_one_undo() {
    for pointer in [Pointer::Mouse, Pointer::Pen, Pointer::Touch] {
        let mut r = squared();
        r.pointer = pointer;
        draw(&mut r, &round());
        let all = items(&r);
        assert_eq!(all.len(), 1, "{pointer:?}: one line");
        let s = stroke(&all[0]);
        assert_eq!(s.turns.len(), 3, "{pointer:?}: three corners");
        for (turn, corner) in s.turns.iter().zip([CORNERS[1], CORNERS[2], CORNERS[0]]) {
            assert!(s.samples[turn.from as usize].at.distance(corner) < 1e-9, "{pointer:?}: a sample on the corner");
            assert!(matches!(turn.guide, Guide::Ruler { .. }));
        }
        assert!(s.samples.iter().all(|p| outside(p.at).abs() < 1e-9), "{pointer:?}: every sample is on the outline");
        assert!(s.samples.windows(2).all(|w| w[0].t_ms <= w[1].t_ms), "in the order of time");
        assert!(s.samples.last().unwrap().at.distance(Point2::new(-1.0, -70.0)) < 1e-9, "as far as the pen went");
        r.cmd(r#"{"do":"undo"}"#);
        assert!(items(&r).is_empty(), "{pointer:?}: one undo");
    }
}

/// The ink lies against each edge as it does along one, and the two sides meet in a point: nothing of it crosses to the
/// other side of an edge, however wide the pen.
#[test]
fn the_ink_lies_on_its_side_of_every_edge_round_the_corners() {
    for (alignment, side) in [("outer", 1.0), ("centerline", 0.0), ("inner", -1.0)] {
        let mut r = squared();
        r.pointer = Pointer::Pen;
        r.cmd(&format!(r#"{{"do":"instrument_edge","alignment":"{alignment}"}}"#));
        r.cmd(r#"{"do":"style","medium":"marker","size":"bold"}"#);
        draw(&mut r, &round());
        let all = items(&r);
        let s = stroke(&all[0]);
        let ink = s.edge_ink.unwrap();
        assert_eq!(ink.alignment == EdgeAlignment::Outer, side > 0.0);
        let nodes: Vec<Node> = trace(all[0].medium, all[0].size, s);
        assert_eq!(nodes.len(), s.samples.len());
        for (i, n) in nodes.iter().enumerate() {
            let off = outside(n.at) - side * n.r;
            let turn = s.turns.iter().find(|t| t.from as usize == i);
            // Outside a corner the node stands at the mitre, as far from both edges.
            assert!(off.abs() < 1e-9, "{alignment} {i} {turn:?}: {off}");
        }
        // So does what is painted, at the sharp tips too: one ring for the ink of each edge.
        let derived = Derived::of(r.pad.book(), &all[0]);
        let [Part { geom: Geom::Stretches { rings, .. }, .. }] = &derived.parts[..] else { panic!("one ink") };
        assert_eq!(rings.len(), 4);
        for &p in rings.iter().flatten() {
            assert!(side * outside(p) > -0.05, "{alignment}: {p:?} is {} over the edge", outside(p));
        }
    }
}

#[test]
fn a_tremor_at_a_sharp_tip_does_not_jump_across_and_a_pen_that_runs_on_stays() {
    let mut r = squared();
    r.pointer = Pointer::Pen;
    let p = Point2::new;
    // Along the foot towards the tip and back, into the body, nearer to the long side.
    draw(&mut r, &[p(20.0, -71.0), p(62.0, -71.0), p(64.0, -66.5), p(62.0, -71.0), p(30.0, -71.0)]);
    // Past the tip, straight on.
    draw(&mut r, &[p(20.0, -71.0), p(90.0, -71.0)]);
    for item in &items(&r) {
        assert!(stroke(item).turns.is_empty(), "held to the foot alone");
        assert!(stroke(item).samples.iter().all(|s| (s.at.y + 70.0).abs() < 1e-9));
    }
    // A corner is gone round after 10 px, not before.
    draw(&mut r, &[p(-40.0, -71.0), p(-71.0, -71.0), p(-71.0, -70.0 + 9.0 / PX)]);
    draw(&mut r, &[p(-40.0, -71.0), p(-71.0, -71.0), p(-71.0, -70.0 + 11.0 / PX)]);
    let turns: Vec<usize> = items(&r).iter().map(|i| stroke(i).turns.len()).collect();
    assert_eq!(turns, [0, 0, 0, 1]);
}

/// A line that comes back to its start round the corners closes a region, as any other line does.
#[test]
fn a_line_all_the_way_round_can_be_hatched() {
    let mut r = squared();
    r.pointer = Pointer::Pen;
    let mut way = round();
    *way.last_mut().unwrap() = way[0];
    draw(&mut r, &way);
    r.cmd(r#"{"do":"pick","tool":"square45"}"#);
    r.cmd(r#"{"do":"pick","tool":"circle_hatch"}"#);
    draw(&mut r, &[Point2::new(-20.0, -20.0), Point2::new(-10.0, -20.0)]);
    let hatched = items(&r).iter().filter(|i| matches!(i.body, Body::Hatch(_))).count();
    assert_eq!(hatched, 1);
}

/// What the eraser leaves keeps its corners and its ink.
#[test]
fn erased_across_it_keeps_its_corners() {
    let mut r = squared();
    r.pointer = Pointer::Pen;
    draw(&mut r, &round());
    let whole = stroke(&items(&r)[0]).clone();
    r.cmd(r#"{"do":"pick","tool":"square45"}"#);
    r.cmd(r#"{"do":"pick","tool":"circle_eraser"}"#);
    draw(&mut r, &[Point2::new(40.0, -78.0), Point2::new(40.0, -60.0)]);
    let all = items(&r);
    assert_eq!(all.len(), 1);
    let left = stroke(&all[0]);
    assert_eq!((left.kept.len(), &left.turns, &left.samples), (2, &whole.turns, &whole.samples));
}

/// The saved file has each corner by the sample that stands on it, and reads them again; out of order they are refused.
#[test]
fn corners_are_saved_and_those_out_of_order_refused() {
    let mut r = squared();
    r.pointer = Pointer::Pen;
    draw(&mut r, &round());
    let whole = stroke(&items(&r)[0]).clone();
    let text = r.pad.book().to_json();
    assert_eq!(&ludwig_book::model::Book::from_json(&text).unwrap(), r.pad.book());
    let first = whole.turns[0].from;
    assert!(text.contains(&format!(r#""turns":[{{"from":{first},"guide":{{"by":"ruler","a":["#)), "in plain words");
    let add = |change: &dyn Fn(&mut Stroke)| {
        let mut s = whole.clone();
        change(&mut s);
        let sheet = r.pad.active_sheet().clone();
        let edit = Edit::Add { sheet, id: ItemId("x".into()), pen: Pen::default(), layer: None, body: Body::Stroke(s) };
        let mut book = r.pad.book().clone();
        commit(&mut book, &mut History::default(), vec![edit], Stamp { at_ms: 1, nonce: 1 }).is_ok()
    };
    assert!(add(&|_| ()));
    assert!(!add(&|s| s.turns.reverse()));
    assert!(!add(&|s| s.samples.truncate(first as usize)));
}
