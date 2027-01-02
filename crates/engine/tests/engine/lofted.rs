//! Parts that go straight up to another shape, and those carried along a path that climbs (1.5): each volume by its formula.

use crate::linked::{Rig, add, frame, iid, p, pid, polyline, rectangle, side};
use ludwig_book::edit::Edit;
use ludwig_book::extent::heights;
use ludwig_book::loft::{Loft, Top, nearest};
use ludwig_book::model::{Along, Definition, How, ItemId, Place};
use ludwig_book::{Point2, Vec2};
use ludwig_engine::solids::{Face, Shape};
use ludwig_math::tol::Tol;
use ludwig_plane::path;
use ludwig_plane::spiral::Spiral;
use std::sync::Arc;

/// A figure with these paths, and a solid of the one called `foot`.
fn rig(paths: Vec<Edit>, how: How) -> Rig {
    let mut r = Rig::new();
    let places = vec![ludwig_book::frame::Frame::plan(Default::default())];
    let def =
        Definition { name: "Roof".into(), outline: iid("foot"), holes: vec![], how, places: places.into(), ..frame() };
    r.edit(paths);
    r.edit(vec![Edit::AddPart { id: pid("roof"), def }]);
    r
}

fn made(r: &Rig) -> Result<Arc<Shape>, String> {
    r.solids.part(&pid("roof")).unwrap().as_ref().map(|s| Arc::clone(&s.shape)).map_err(ToString::to_string)
}

/// From where to where the drawing says it reaches, up and down.
fn reaches(r: &Rig) -> Option<[f64; 2]> {
    let part = r.book.part(&pid("roof")).unwrap();
    heights(&r.book, part, part.def.places.first().unwrap().pose)
}

fn refused(r: &Rig) -> String {
    made(r).err().expect("no solid")
}

fn volume(r: &Rig) -> f64 {
    made(r).unwrap().measures.volume_mm3
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * b.abs(), "{a} for {b}");
}

fn up(height: f64, top: Top) -> How {
    How::Loft(Loft { height, top })
}

fn to(path: &str, shift: u32) -> Top {
    Top::Path { path: iid(path), shift }
}

fn foot() -> Edit {
    add("foot", rectangle(p(0.0, 0.0), p(4000.0, 2000.0)))
}

/// Of a foot of 4 by 2 m and a top of 2 by 1 m, 3 m high.
const FRUSTUM: f64 = 3000.0 / 3.0 * (8.0e6 + 2.0e6 + 4.0e6);

#[test]
fn an_outline_goes_up_to_another_one_whatever_way_and_corner_that_begins_with() {
    let small = [p(1000.0, 500.0), p(3000.0, 500.0), p(3000.0, 1500.0), p(1000.0, 1500.0)];
    let outline = [p(0.0, 0.0), p(4000.0, 0.0), p(4000.0, 2000.0), p(0.0, 2000.0)];
    for (first, back) in [(0, false), (2, false), (1, true), (3, true)] {
        let mut corners: Vec<Point2> = small.to_vec();
        if back {
            corners.reverse();
        }
        corners.rotate_left(first);
        let shift = nearest(&outline, &corners);
        corners.push(corners[0]);
        let r = rig(vec![foot(), add("top", polyline(&corners))], up(3000.0, to("top", shift)));
        close(volume(&r), FRUSTUM);
        // Each side is called by the line at its foot, so what is made on it holds.
        let faces: Vec<Face> = made(&r).unwrap().faces.iter().flatten().cloned().collect();
        for face in (0..4).map(|i| side("foot", i)).chain([Face::Start, Face::End]) {
            assert_eq!(faces.iter().filter(|f| **f == face).count(), 1, "{face:?}");
        }
        assert_eq!(reaches(&r), Some([0.0, 3000.0]));
    }
}

#[test]
fn a_point_ends_it_and_a_lean_makes_it_smaller_all_round() {
    let r = rig(vec![foot()], up(1500.0, Top::Point(p(1000.0, 1000.0))));
    close(volume(&r), 8.0e6 * 1500.0 / 3.0);
    // Leaning in by 45 degrees each side comes in as far as it goes up.
    let r = rig(vec![foot()], up(500.0, Top::Lean(45.0)));
    close(volume(&r), 500.0 / 6.0 * (8.0e6 + 3000.0 * 1000.0 + 4.0 * 3500.0 * 1500.0));
    let r = rig(vec![foot()], up(500.0, Top::Lean(-45.0)));
    close(volume(&r), 500.0 / 6.0 * (8.0e6 + 5000.0 * 3000.0 + 4.0 * 4500.0 * 2500.0));
}

#[test]
fn it_follows_both_its_outlines() {
    let small = rectangle(p(1000.0, 500.0), p(3000.0, 1500.0));
    let mut r = rig(vec![foot(), add("top", small)], up(3000.0, to("top", 0)));
    let place = Place { t: Vec2::new(200.0, 0.0), ..Place::IDENTITY };
    r.edit(vec![Edit::Place { sheet: frame().of, id: iid("top"), place }]);
    // A top that is moved leans it, and its volume stays.
    close(volume(&r), FRUSTUM);
    let there = made(&r).unwrap().measures.max;
    assert_eq!(there[2], 3000.0);
    r.edit(vec![Edit::Delete { sheet: frame().of, id: iid("top") }]);
    assert!(refused(&r).contains("path top is gone"));
}

/// A foot of four corners under three, drawn either way: each side has its own face, named after it, the upper ones too.
#[test]
fn unlike_outlines_have_flat_faces_named_after_the_sides_of_both() {
    let mut three = [p(1000.0, 500.0), p(3000.0, 500.0), p(2000.0, 1500.0), p(1000.0, 500.0)];
    for spans in [[1, 2], [0, 1]] {
        let mut r = rig(vec![foot(), add("top", polyline(&three))], up(3000.0, to("top", 0)));
        let shape = made(&r).unwrap();
        let named: Vec<_> = shape.faces.iter().flatten().cloned().collect();
        let mut wanted: Vec<Face> = (0..4).map(|i| side("foot", i)).collect();
        wanted.extend(spans.map(|i| side("top", i)));
        wanted.extend([Face::Start, Face::End]);
        assert_eq!(named.len(), 8, "{named:?}");
        assert!(wanted.iter().all(|f| named.contains(f)), "{named:?}");
        // The foot, the top, and half of (the foot's width by the top's height and the other way round) between them.
        close(volume(&r), 1000.0 * (8e6 + 1e6 + 0.5 * (4000.0 * 1000.0 + 2000.0 * 2000.0)));
        assert_eq!(reaches(&r), Some([0.0, 3000.0]));
        r.edit(vec![Edit::Delete { sheet: frame().of, id: iid("top") }]);
        assert!(refused(&r).contains("path top is gone"));
        three.reverse();
    }
}

#[test]
fn what_would_be_twisted_or_is_unlike_is_told() {
    let turned = [p(2000.0, 300.0), p(3000.0, 1000.0), p(2000.0, 1700.0), p(1000.0, 1000.0), p(2000.0, 300.0)];
    let dent = [(1000.0, 500.0), (3000.0, 500.0), (3000.0, 1500.0), (2000.0, 900.0), (1000.0, 1500.0), (1000.0, 500.0)];
    let dent = dent.map(|(x, y)| p(x, y));
    let round = ludwig_plane::curve::Circle::new(p(2000.0, 1000.0), 500.0, Tol::RESOLUTION).unwrap();
    for (top, why) in [
        (polyline(&turned), "mm; where both outlines change, change them in one step"),
        (polyline(&dent), "not as many corners"),
        (path::Path::from_circle(round, Tol::RESOLUTION).unwrap(), "path top has an arc or a curve"),
    ] {
        let said = refused(&rig(vec![foot(), add("top", top)], up(3000.0, to("top", 0))));
        assert!(said.contains(why), "{said}");
    }
    let said = refused(&rig(vec![foot()], up(1500.0, Top::Lean(45.0))));
    assert!(said.contains("is used up before the top"), "{said}");
}

fn along(path: ItemId, climb: f64, mirrored: bool) -> How {
    How::Along(Along { climb, mirrored, ..Along::new(path) })
}

/// A slab, 800 wide and 200 thick.
fn slab() -> Edit {
    add("foot", rectangle(p(-9000.0, 0.0), p(-8200.0, 200.0)))
}

/// Three turns round, from 5 m out to 2 m.
fn spiral() -> path::Path {
    let s = Spiral { center: p(0.0, 0.0), from: p(5000.0, 0.0), radius: 2000.0, turns: 3.0, arcs: 16 };
    s.draw(Tol::RESOLUTION).unwrap().path
}

#[test]
fn a_ramp_of_three_turns_climbs_evenly_and_holds_what_the_level_one_does() {
    let ramp = |climb, mirrored| rig(vec![slab(), add("way", spiral())], along(iid("way"), climb, mirrored));
    let long: f64 = spiral().curves().iter().map(|c| c.length()).sum();
    let (climbs, level) = (ramp(9000.0, false), ramp(0.0, false));
    // Each upright slice only moves up; its middle runs on the path.
    close(volume(&level), 800.0 * 200.0 * long);
    close(volume(&climbs), volume(&level));
    let m = made(&climbs).unwrap().measures;
    assert!((m.min[2]).abs() < 1e-9 && (m.max[2] - 9200.0).abs() < 1e-9, "{m:?}");
    // Down is up from its other end, and turned over it still begins at the start of its path.
    let down = made(&ramp(-9000.0, false)).unwrap().measures;
    assert!((down.min[2] + 9000.0).abs() < 1e-9 && (down.max[2] - 200.0).abs() < 1e-9, "{down:?}");
    let over = ramp(9000.0, true);
    close(volume(&over), volume(&climbs));
    assert_eq!(reaches(&climbs), Some([0.0, 9200.0]));
}

#[test]
fn a_climb_wants_an_open_way_without_corners() {
    let round = rectangle(p(0.0, 0.0), p(4000.0, 4000.0));
    let said = refused(&rig(vec![slab(), add("way", round)], along(iid("way"), 500.0, false)));
    assert!(said.contains("it cannot climb"), "{said}");
    let bent = polyline(&[p(0.0, 0.0), p(4000.0, 0.0), p(4000.0, 4000.0)]);
    let said = refused(&rig(vec![slab(), add("way", bent)], along(iid("way"), 500.0, false)));
    assert!(said.contains("corner"), "{said}");
    let straight = polyline(&[p(0.0, 0.0), p(4000.0, 0.0)]);
    close(volume(&rig(vec![slab(), add("way", straight)], along(iid("way"), 500.0, false))), 800.0 * 200.0 * 4000.0);
}
