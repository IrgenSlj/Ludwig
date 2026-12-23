use crate::rig::{Rig, bits, path};
use ludwig_book::json;
use ludwig_drafting::ENTRIES;
use ludwig_plane::path::Path;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::tool::catalogue::Catalogue;

const AT: [(f64, f64); 4] = [(150.0, 0.0), (170.0, 20.0), (190.0, -5.0), (165.0, -25.0)];

fn rig() -> Rig {
    Rig::new(Catalogue::with(&ENTRIES))
}

fn points() -> [Point2; 4] {
    AT.map(|(x, y)| Point2::new(x, y))
}

fn typed(points: &[Point2], closed: bool) -> Path {
    let mut r = rig();
    let args = format!(r#"{{"refs":{},"closed":{closed}}}"#, json::to_string(points));
    let p = r.pad.call("smooth_curve", &json::parse(&args).unwrap(), vec![]).unwrap();
    let (base, id) = (p.base, p.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
    let saved = r.pad.book().to_json();
    r.pad.command(Command::Load { book: saved }).unwrap();
    path(&r.drawn()[0]).clone()
}

#[test]
fn picks_and_a_call_make_the_same_curve() {
    for closed in [false, true] {
        let mut hand = rig();
        hand.cmd(r#"{"do":"pick","tool":"smooth_curve"}"#);
        let at = points().map(|p| hand.tap(p));
        hand.ev(Phase::Move, hand.pad.viewport().to_screen(Point2::new(140.0, -30.0)));
        assert!(hand.take_draft().is_some() && hand.drawn().is_empty(), "it shows while it is picked");
        if closed {
            hand.tap(at[0]);
        } else {
            hand.cmd(r#"{"do":"finish"}"#);
        }
        assert_eq!(hand.drawn().len(), 1);
        let made = path(&hand.drawn()[0]).clone();
        assert_eq!((made.closed(), made.curves().len()), (closed, if closed { 4 } else { 3 }));
        // The points as the hand took them: the screen's pixels move their last bits.
        let ends = [vec![made.start()], made.spans().map(|s| s.to()).collect()].concat();
        for (p, want) in ends.iter().zip(points()) {
            assert!(p.distance(want) < 1e-9, "it goes through {want:?}");
        }
        assert_eq!(bits(&made), bits(&typed(&ends[..4], closed)));
        // One direction where two pieces meet.
        for w in made.curves().windows(2) {
            assert!(w[0].tangent(1.0).cross(w[1].tangent(0.0)).abs() < 1e-9);
        }
    }
}

#[test]
fn a_smooth_curve_needs_its_points() {
    let mut r = rig();
    for args in [r#"{"refs":[[0,0]]}"#, r#"{"refs":[[0,0],[9,0]],"closed":true}"#, r#"{"refs":[[0,0],[0,0],[9,0]]}"#] {
        assert!(r.pad.call("smooth_curve", &json::parse(args).unwrap(), vec![]).is_err(), "{args}");
    }
}

#[test]
fn a_corner_with_a_smooth_curve_is_refused_by_name() {
    let mut r = rig();
    let made = |r: &mut Rig, id: &str, args: &str| {
        let p = r.pad.call(id, &json::parse(args).unwrap(), vec![]).unwrap();
        let (base, proposal) = (p.base, p.id.clone());
        let item = p.made().next().unwrap().0.clone();
        r.pad.commit_proposal(base, &proposal).unwrap();
        item.0
    };
    let curve = made(&mut r, "smooth_curve", r#"{"refs":[[150,0],[170,20],[190,-5]]}"#);
    let args = format!(r#"{{"pick":{{"curve":{{"item":"{curve}","span":0}},"near":[151,1]}}}}"#);
    let line = made(&mut r, "line", r#"{"refs":[[100,-50],[100,50]]}"#);
    let told = r.pad.call("extend", &json::parse(&args).unwrap(), vec![]).unwrap_err();
    assert!(format!("{told:?}").to_lowercase().contains("curve"), "{told:?} {line}");
}
