//! Spiral by hand and by call: they make the same, and what works on a line works on it.

use crate::rig::{Rig, bits, path};
use ludwig_book::json;
use ludwig_drafting::ENTRIES;
use ludwig_plane::curve::Curve;
use ludwig_plane::path::Path;
use ludwig_sketchbook::tool::catalogue::Catalogue;
use ludwig_sketchbook::{Point2, Vec2};
use std::f64::consts::TAU;

fn rig() -> Rig {
    Rig::new(Catalogue::with(&ENTRIES))
}

/// What the call said beside what it made.
fn call(r: &mut Rig, id: &str, args: &str) -> Result<String, String> {
    let p = r.pad.call(id, &json::parse(args).unwrap(), vec![]).map_err(|e| format!("{e:?}"))?;
    let (base, id, notes) = (p.base, p.id.clone(), p.notes.join("; "));
    r.pad.commit_proposal(base, &id).map(|_| notes).map_err(|e| format!("{e:?}"))
}

fn drawn(r: &Rig) -> Path {
    path(r.drawn().last().unwrap()).clone()
}

/// From `a` to `b`, half a turn at the most, counter-clockwise.
fn angle(a: Vec2, b: Vec2) -> f64 {
    ludwig_math::num::atan2(a.cross(b), a.dot(b))
}

/// How often it goes round `center`, counter-clockwise.
fn turns(path: &Path, center: Point2) -> f64 {
    let points = path.curves().iter().flat_map(|c| [0.0, 0.25, 0.5, 0.75].map(|t| c.at(t))).chain([path.end()]);
    let ways: Vec<_> = points.map(|p| p - center).collect();
    ways.windows(2).map(|w| angle(w[0], w[1])).sum::<f64>() / TAU
}

#[test]
fn picks_and_a_call_make_the_same_spiral_and_it_ends_where_it_is_picked() {
    let (center, from, to) = (Point2::new(3.0, 5.0), Point2::new(24.0, 14.0), Point2::new(-31.0, 78.0));
    let part = angle(from - center, to - center) / TAU;
    for (clockwise, round) in [(false, 2.0 + part), (true, part - 3.0)] {
        let mut hand = rig();
        hand.cmd(r#"{"do":"pick","tool":"spiral"}"#);
        hand.cmd(r#"{"do":"typed","text":"turns 2"}"#);
        if clockwise {
            hand.cmd(r#"{"do":"cycle"}"#);
        }
        let [center, from, to] = [center, from, to].map(|p| hand.tap(p));
        let path = drawn(&hand);
        assert!(path.start().distance(from) < 1e-6 && path.end().distance(to) < 1e-6);
        assert!((turns(&path, center) - round).abs() < 1e-3, "{}", turns(&path, center));
        let [center, from, to] = [center, from, to].map(|p| json::to_string(&p));
        let mut typed = rig();
        let ccw = !clockwise;
        let args = format!(r#"{{"center":{center},"from":{from},"to":{to},"turns":2,"ccw":{ccw}}}"#);
        assert_eq!(call(&mut typed, "spiral", &args).unwrap(), "16 arcs a turn, within 0.01 mm of the true spiral");
        assert_eq!(bits(&path), bits(&drawn(&typed)));
    }
}

/// A click on the ray it begins on lies a hair beside it, as seen from afar: it goes round as often as was said, either way.
#[test]
fn an_end_clicked_on_the_ray_it_begins_on_adds_no_turn() {
    for beside in [-0.0005, 0.0005] {
        for (clockwise, round) in [(false, 3.0), (true, -3.0)] {
            let mut r = rig();
            r.cmd(r#"{"do":"pick","tool":"spiral"}"#);
            if clockwise {
                r.cmd(r#"{"do":"cycle"}"#);
            }
            let ends = [Point2::new(0.0, 0.0), Point2::new(200.0, 0.0), Point2::new(1500.0, beside)];
            let [center, _, to] = ends.map(|p| r.tap(p));
            let path = drawn(&r);
            assert!((turns(&path, center) - round).abs() < 1e-3, "{beside} {clockwise}: {}", turns(&path, center));
            assert_eq!(path.curves().len(), 48, "{beside} {clockwise}");
            assert!(path.end().distance(to) < 0.001);
        }
    }
}

/// The last radius typed ends it on the ray it began on; turns that lie a distance apart go round as often as that gives.
#[test]
fn numbers_are_typed_in_place_of_the_last_point() {
    for (said, args, round) in [
        (&["turns 4"][..], r#""turns":4"#, 4.0),
        (&["apart 600"], r#""pitch":600"#, 2.5),
        (&["turns 4", "apart 600", "arcs 24"], r#""pitch":600,"arcs":24"#, 2.5),
        (&["apart 600", "turns 4"], r#""turns":4"#, 4.0),
    ] {
        let mut hand = rig();
        hand.cmd(r#"{"do":"pick","tool":"spiral"}"#);
        for text in said.iter().chain(&["0,0", "500,0", "2000"]) {
            hand.cmd(&format!(r#"{{"do":"typed","text":"{text}"}}"#));
        }
        assert_eq!(hand.drawn().len(), 1, "{said:?}");
        let mut typed = rig();
        call(&mut typed, "spiral", &format!(r#"{{"center":[0,0],"from":[500,0],"radius":2000,{args}}}"#)).unwrap();
        let path = drawn(&typed);
        assert_eq!(bits(&drawn(&hand)), bits(&path), "{said:?}");
        assert!((turns(&path, Point2::new(0.0, 0.0)) - round).abs() < 1e-3);
        assert!((path.end().distance(Point2::new(0.0, 0.0)) - 2000.0).abs() < 1e-6);
    }
}

#[test]
fn what_is_no_spiral_is_refused_by_name() {
    let mut r = rig();
    for (args, why) in [
        (r#""to":[2000,0],"turns":2.5"#, "whole `turns`"),
        (r#""to":[2000,0],"pitch":500"#, "whole `turns`"),
        (r#""to":[0,500],"turns":2"#, "that is a circle"),
        (r#""to":[2000,0],"turns":0"#, "up to 100 times"),
        (r#""to":[2000,0],"radius":2000,"turns":2"#, "`to` or `radius`"),
        (r#""turns":2"#, "`to` or `radius`"),
        (r#""radius":2000"#, "`turns` or `pitch`"),
        (r#""radius":2000,"turns":2,"pitch":500"#, "`turns` or `pitch`"),
        (r#""radius":2000,"pitch":1"#, "up to 100 times"),
        (r#""radius":2000,"turns":2,"arcs":15"#, "an even number"),
        (r#""radius":2000,"turns":-2"#, "above zero"),
        (r#""to":[2000,0],"turns":-2"#, "above zero"),
        (r#""radius":2000,"pitch":-500"#, "above zero"),
        (r#""radius":-2000,"turns":2"#, "above zero"),
    ] {
        let said = call(&mut r, "spiral", &format!(r#"{{"center":[0,0],"from":[500,0],{args}}}"#)).unwrap_err();
        assert!(said.contains(why), "{args}: {said}");
    }
    assert!(r.drawn().is_empty());
}

/// Out of its very centre and into it; offset it keeps its distance, and a line trims it at each turn.
#[test]
fn what_works_on_a_line_works_on_a_spiral() {
    let mut r = rig();
    call(&mut r, "spiral", r#"{"center":[-9000,0],"from":[-9000,0],"to":[-7000,0],"turns":4}"#).unwrap();
    call(&mut r, "spiral", r#"{"center":[9000,0],"from":[11000,0],"to":[9000,0],"turns":4}"#).unwrap();
    call(&mut r, "spiral", r#"{"center":[0,0],"from":[500,0],"to":[2000,0],"turns":3}"#).unwrap();
    let (id, path) = (r.drawn()[2].meta.id.clone(), drawn(&r));
    assert!(path.curves().iter().all(|c| matches!(c, Curve::Arc(_))));
    call(&mut r, "offset", &format!(r#"{{"item":"{id}","distance":100,"side":"left"}}"#)).unwrap();
    let beside = drawn(&r);
    for p in beside.curves().iter().map(|c| c.at(0.5)) {
        let off = path.curves().iter().filter_map(|c| c.nearest(p)).map(|(_, q)| q.distance(p));
        assert!((off.fold(f64::INFINITY, f64::min) - 100.0).abs() < 1e-3);
    }
    call(&mut r, "line", r#"{"refs":[[-3000,-50],[3000,-50]]}"#).unwrap();
    let trim = format!(r#"{{"pick":{{"curve":{{"item":"{id}","span":47}},"near":[1960,-200]}}}}"#);
    call(&mut r, "trim", &trim).unwrap();
    let left = r.drawn().iter().find(|i| i.meta.id == id).map(|i| crate::rig::path(i).curves().len());
    assert!(left.unwrap() < path.curves().len());
}
