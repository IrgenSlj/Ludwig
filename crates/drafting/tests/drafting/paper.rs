//! Collage by hand and by call (A2): paper out of the drawer, cut or torn, and scissors through what lies there.

use crate::pieces::{call, paths, rig};
use crate::rig::Rig;
use crate::rig::p;
use ludwig_book::collage::{Craft, Cutout, Texture};
use ludwig_book::hatch::{area, contains};
use ludwig_book::model::{Body, Fill, Hatch, Item};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;

fn papers(r: &Rig) -> Vec<Item> {
    let sheet = r.pad.book().sheet(r.pad.active_sheet()).unwrap();
    sheet.live().filter(|i| matches!(&i.body, Body::Hatch(h) if matches!(h.fill, Fill::Paper(_)))).cloned().collect()
}

fn hatch(i: &Item) -> &Hatch {
    let Body::Hatch(h) = &i.body else { panic!() };
    h
}

fn cut(i: &Item) -> &Cutout {
    let Fill::Paper(cut) = &hatch(i).fill else { panic!() };
    cut
}

pub fn drag(r: &mut Rig, line: &[Point2]) {
    let at: Vec<Point2> = line.iter().map(|&q| r.pad.viewport().to_screen(q)).collect();
    r.ev(Phase::Move, at[0]);
    r.ev(Phase::Down, at[0]);
    for w in at.windows(2) {
        for k in 1..=8 {
            r.ev(Phase::Move, w[0].lerp(w[1], f64::from(k) / 8.0));
        }
    }
    r.ev(Phase::Up, at[at.len() - 1]);
    r.t += 700.0;
    r.pad.tick(r.t);
}

fn refused(r: &Rig) -> bool {
    r.pad.chrome().notice.is_some()
}

const SHEET: &str = r#"{"refs":[[0,0],[100,0],[100,60],[0,60]],"paper":"kraft"}"#;

#[test]
fn a_call_cuts_a_paper_and_the_scissors_part_it() {
    let mut r = rig();
    call(&mut r, "cut_paper", SHEET).unwrap();
    let all = papers(&r);
    assert_eq!((all.len(), area(hatch(&all[0])), cut(&all[0]).texture), (1, 6_000.0, Texture::Kraft));
    assert_eq!(all[0].colour, Craft::Kraft.pen().colour);
    call(&mut r, "scissors", r#"{"refs":[[30,-5],[30,65]],"torn":true}"#).unwrap();
    let all = papers(&r);
    assert_eq!(all.iter().map(|i| area(hatch(i))).collect::<Vec<_>>(), [4_200.0, 1_800.0], "the larger is the first");
    assert!(all.iter().all(|i| cut(i).torn.len() == 1 && cut(i).texture == Texture::Kraft));
    assert_eq!(all[0].colour, all[1].colour);
    // One undo makes them one again.
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(papers(&r).len(), 1);
}

#[test]
fn a_moved_piece_is_cut_where_it_lies_and_stays_in_the_stack() {
    let mut r = rig();
    call(&mut r, "cut_paper", SHEET).unwrap();
    let first = papers(&r)[0].meta.id.clone();
    call(&mut r, "rotate", &format!(r#"{{"items":["{first}"],"base":[0,0],"degrees":90}}"#)).unwrap();
    call(&mut r, "cut_paper", r#"{"refs":[[-10,200],[0,200],[0,210]],"paper":"red"}"#).unwrap();
    let top = papers(&r)[1].meta.id.clone();
    // It lies from (-60, 0) to (0, 100) now.
    call(&mut r, "scissors", r#"{"refs":[[-70,25],[5,25]]}"#).unwrap();
    let all = papers(&r);
    assert_eq!([&all[0].meta.id, &all[2].meta.id], [&first, &top], "the pieces lie where the paper lay");
    for (i, q) in [(0, p(-30.0, 80.0)), (1, p(-30.0, 10.0))] {
        assert!(contains(hatch(&all[i]), all[i].place.unapply(q).unwrap()), "{i}");
        assert_eq!(all[i].place, all[0].place);
    }
    // Both papers under one line: only the one on top, unless the call names the other.
    call(&mut r, "cut_paper", r#"{"refs":[[-60,60],[0,60],[0,90],[-60,90]],"paper":"blue"}"#).unwrap();
    call(&mut r, "scissors", r#"{"refs":[[-20,-5],[-20,105]]}"#).unwrap();
    assert_eq!(papers(&r).len(), 5);
    call(&mut r, "scissors", &format!(r#"{{"refs":[[-20,-5],[-20,105]],"item":"{first}"}}"#)).unwrap();
    assert_eq!(papers(&r).len(), 6);
}

#[test]
fn a_call_cuts_a_window_and_a_shape_that_is_there() {
    let mut r = rig();
    call(&mut r, "circle", r#"{"center":[0,0],"radius":20}"#).unwrap();
    call(&mut r, "cut_paper", r#"{"at":[1,1],"paper":"sky_tissue","torn":true}"#).unwrap();
    let all = papers(&r);
    assert!((area(hatch(&all[0])) - 400.0 * std::f64::consts::PI).abs() < 5.0);
    assert_eq!(cut(&all[0]).torn.len(), 1, "torn all round");
    assert_eq!(all[0].opacity.fraction(), 0.55);
    call(&mut r, "scissors", r#"{"refs":[[-5,-5],[5,-5],[5,5],[-5,5]],"closed":true}"#).unwrap();
    let all = papers(&r);
    assert_eq!((all.len(), hatch(&all[0]).holes.len(), area(hatch(&all[1]))), (2, 1, 100.0));
    assert_eq!(paths(&r).len(), 1, "the circle stays");
}

#[test]
fn calls_that_cut_nothing_say_why() {
    let mut r = rig();
    call(&mut r, "cut_paper", SHEET).unwrap();
    for (row, args, why) in [
        ("scissors", r#"{"refs":[[30,-5],[30,40]]}"#, "right across"),
        ("scissors", r#"{"refs":[[30,-5],[30,65]],"item":"none"}"#, "no paper"),
        ("cut_paper", r#"{"refs":[[0,0],[9,0]]}"#, "nothing"),
        ("cut_paper", r#"{"at":[500,500]}"#, "closed"),
        ("cut_paper", r#"{"refs":[[0,0],[9,0],[9,9]],"paper":"gold"}"#, "gold"),
        ("cut_paper", r#"{}"#, "refs"),
    ] {
        let said = call(&mut r, row, args).unwrap_err();
        assert!(said.contains(why), "{row} {args}: {said}");
    }
}

#[test]
fn a_hand_cuts_paper_and_tears_it() {
    let mut r = rig();
    r.cmd(r#"{"do":"style","craft":"yellow"}"#);
    r.cmd(r#"{"do":"pick","tool":"cut_paper"}"#);
    let q = |x: f64, y: f64| r.pad.viewport().to_sheet(Point2::new(400.0 + x, 300.0 - y));
    let round = [q(-100.0, -80.0), q(100.0, -80.0), q(100.0, 80.0), q(-100.0, 80.0), q(-100.0, -70.0)];
    let across = [q(-30.0, -120.0), q(-20.0, 0.0), q(-30.0, 120.0)];
    let half = [q(50.0, -120.0), q(50.0, 0.0)];
    let inside = [q(20.0, -30.0), q(70.0, -30.0), q(70.0, 30.0), q(20.0, 30.0), q(20.0, -26.0)];
    drag(&mut r, &round);
    let all = papers(&r);
    assert_eq!((all.len(), all[0].colour), (1, Craft::Yellow.pen().colour));
    assert!(cut(&all[0]).torn.is_empty());
    r.cmd(r#"{"do":"pick","tool":"scissors"}"#);
    drag(&mut r, &half);
    assert!(refused(&r) && papers(&r).len() == 1);
    // Tab tears it by hand.
    r.cmd(r#"{"do":"cycle"}"#);
    drag(&mut r, &across);
    let all = papers(&r);
    assert_eq!(all.len(), 2);
    assert!(all.iter().all(|i| cut(i).torn.len() == 1));
    r.cmd(r#"{"do":"cycle"}"#);
    drag(&mut r, &inside);
    let all = papers(&r);
    assert_eq!(all.len(), 3, "ends that nearly meet cut a window out");
    assert_eq!(hatch(&all[0]).holes.len(), 1);
}

#[test]
fn a_tap_in_a_closed_shape_cuts_paper_to_it() {
    let mut r = rig();
    let q = |x: f64, y: f64| r.pad.viewport().to_sheet(Point2::new(400.0 + x, 300.0 - y));
    let (c, w) = (q(0.0, 0.0), q(60.0, 0.0));
    let args = format!(r#"{{"center":[{},{}],"radius":{}}}"#, c.x, c.y, c.distance(w));
    call(&mut r, "circle", &args).unwrap();
    r.cmd(r#"{"do":"pick","tool":"cut_paper"}"#);
    r.ev(Phase::Move, r.pad.viewport().to_screen(c));
    let shown = r.pad.take_scene();
    drop(shown);
    r.pick(c);
    let all = papers(&r);
    assert_eq!(all.len(), 1);
    let want = std::f64::consts::PI * c.distance(w).powi(2);
    assert!((area(hatch(&all[0])) / want - 1.0).abs() < 0.01);
}
