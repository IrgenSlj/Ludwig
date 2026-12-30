//! Roofs over usual plans (6.2): hipped and with gables, over an L and over a court, each side with one face and one name, each volume by its
//! formula, and what cannot be one refused by reason.

use crate::linked::{Rig, add, frame, iid, p, pid, polyline, rectangle, side};
use ludwig_book::edit::Edit;
use ludwig_book::extent::{heights, risen};
use ludwig_book::model::{Definition, How};
use ludwig_book::refs::CurveRef;
use ludwig_book::roof::{Roof, Side};
use ludwig_engine::solids::{Face, Shape};
use ludwig_math::tol::Tol;
use ludwig_plane::curve::Circle;
use ludwig_plane::path::Path;
use std::sync::Arc;

fn of(item: &str, span: usize, slope: f64) -> Side {
    Side { of: CurveRef { item: iid(item), span }, slope }
}

fn rig(paths: Vec<Edit>, holes: &[&str], slope: f64, sides: Vec<Side>) -> Rig {
    let mut r = Rig::new();
    let def = Definition {
        name: "Roof".into(),
        outline: iid("eaves"),
        holes: holes.iter().map(|h| iid(h)).collect(),
        how: How::Roof(Roof { slope, sides }),
        places: vec![ludwig_book::frame::Frame::plan(Default::default())].into(),
        ..frame()
    };
    r.edit(paths);
    r.edit(vec![Edit::AddPart { id: pid("roof"), def }]);
    r
}

fn made(r: &Rig) -> Result<Arc<Shape>, String> {
    r.solids.part(&pid("roof")).unwrap().as_ref().map(|s| Arc::clone(&s.shape)).map_err(ToString::to_string)
}

fn ell() -> Edit {
    let all = [(0.0, 0.0), (12000.0, 0.0), (12000.0, 5000.0), (5000.0, 5000.0), (5000.0, 12000.0), (0.0, 12000.0)];
    let mut corners: Vec<_> = all.iter().map(|(x, y)| p(*x, *y)).collect();
    corners.push(corners[0]);
    add("eaves", polyline(&corners))
}

/// One face for each of these sides and one for the foot, all named, the volume to a part in 10⁹, and as high as the drawing says.
fn stands(r: &Rig, sides: &[(&str, usize)], volume: f64, high: f64) {
    let shape = made(r).unwrap();
    let faces: Vec<Face> = shape.faces.iter().map(|f| f[0].clone()).collect();
    assert_eq!(faces.len(), sides.len() + 1);
    for face in sides.iter().map(|(item, i)| side(item, *i)).chain([Face::Start]) {
        assert_eq!(faces.iter().filter(|f| **f == face).count(), 1, "{face:?}");
    }
    let m = &shape.measures;
    assert!((m.volume_mm3 - volume).abs() <= 1e-9 * volume, "{} for {volume}", m.volume_mm3);
    let part = r.book.part(&pid("roof")).unwrap();
    let told = heights(&r.book, part, part.def.places.first().unwrap().pose).unwrap();
    assert!((m.max[2] - high).abs() < 1e-6 && (told[1] - high).abs() < 1e-6 && told[0] == 0.0, "{} {told:?}", m.max[2]);
    assert_eq!(risen(&r.book, part), Some(told[1]));
}

fn disc() -> Path {
    let round = Circle::new(p(0.0, 0.0), 3000.0, Tol::RESOLUTION).unwrap();
    Path::from_circle(round, Tol::RESOLUTION).unwrap()
}

fn round(item: &str, n: usize) -> Vec<(&str, usize)> {
    (0..n).map(|i| (item, i)).collect()
}

#[test]
fn over_a_box_it_is_hipped_or_has_gables() {
    let eaves = || add("eaves", rectangle(p(0.0, 0.0), p(10000.0, 6000.0)));
    // A ridge: h b (3 a - b) / 6. A gable at each end: half a box.
    let hipped = 3000.0 * 6000.0 * (30000.0 - 6000.0) / 6.0;
    stands(&rig(vec![eaves()], &[], 45.0, vec![]), &round("eaves", 4), hipped, 3000.0);
    let ends = vec![of("eaves", 1, 90.0), of("eaves", 3, 90.0)];
    stands(&rig(vec![eaves()], &[], 45.0, ends), &round("eaves", 4), 9.0e10, 3000.0);
}

#[test]
fn over_an_l_two_wings_meet_in_a_hip_and_a_valley() {
    // Each wing is 5 m wide, so 2.5 m high. The volume is that of every level: what is left of the L, h in from all its sides.
    let left = |h: f64| (12000.0 - 2.0 * h) * (5000.0 - 2.0 * h) + (5000.0 - 2.0 * h) * 7000.0;
    let volume = 2500.0 / 6.0 * (left(0.0) + 4.0 * left(1250.0) + left(2500.0));
    stands(&rig(vec![ell()], &[], 45.0, vec![]), &round("eaves", 6), volume, 2500.0);
    // With a gable at the end of each wing the ridges go to the ends.
    let ends = vec![of("eaves", 1, 90.0), of("eaves", 4, 90.0)];
    let left = |h: f64| (12000.0 - h) * (5000.0 - 2.0 * h) + (5000.0 - 2.0 * h) * (7000.0 + h);
    let volume = 2500.0 / 6.0 * (left(0.0) + 4.0 * left(1250.0) + left(2500.0));
    stands(&rig(vec![ell()], &[], 45.0, ends), &round("eaves", 6), volume, 2500.0);
}

#[test]
fn over_a_court_it_goes_round_and_leans_to_both_sides() {
    let paths = || {
        vec![
            add("eaves", rectangle(p(0.0, 0.0), p(20000.0, 16000.0))),
            add("court", rectangle(p(6000.0, 6000.0), p(14000.0, 10000.0))),
        ]
    };
    let left = |h: f64| (20000.0 - 2.0 * h) * (16000.0 - 2.0 * h) - (8000.0 + 2.0 * h) * (4000.0 + 2.0 * h);
    let volume = 3000.0 / 6.0 * (left(0.0) + 4.0 * left(1500.0) + left(3000.0));
    let all = [round("eaves", 4), round("court", 4)].concat();
    stands(&rig(paths(), &["court"], 45.0, vec![]), &all, volume, 3000.0);
    // A side of the court stands upright, as a wall that goes on.
    let r = rig(paths(), &["court"], 45.0, vec![of("court", 0, 90.0)]);
    assert_eq!(made(&r).unwrap().faces.len(), 9);
}

#[test]
fn a_turned_roof_with_unlike_slopes_is_a_solid_too() {
    let turned = |(x, y): (f64, f64)| p(0.8 * x - 0.6 * y + 40000.0, 0.6 * x + 0.8 * y - 7000.0);
    let all = [
        (0.0, 0.0),
        (12000.0, 0.0),
        (12000.0, 4000.0),
        (8000.0, 4000.0),
        (8000.0, 9000.0),
        (4000.0, 9000.0),
        (4000.0, 4000.0),
        (0.0, 4000.0),
    ];
    let mut corners: Vec<_> = all.into_iter().map(turned).collect();
    corners.push(corners[0]);
    let eaves = || add("eaves", polyline(&corners));
    for sides in
        [vec![], vec![of("eaves", 0, 30.0), of("eaves", 4, 90.0)], vec![of("eaves", 2, 60.0), of("eaves", 5, 20.0)]]
    {
        let r = rig(vec![eaves()], &[], 38.5, sides);
        assert_eq!(made(&r).unwrap().faces.len(), 9);
    }
}

#[test]
fn what_never_closes_is_refused_by_reason() {
    let eaves = || add("eaves", rectangle(p(0.0, 0.0), p(10000.0, 6000.0)));
    let why = made(&rig(vec![eaves()], &[], 90.0, vec![])).err().unwrap();
    assert!(why.contains("with these upright ends the other sides never meet"), "{why}");
    let round = add("eaves", disc());
    let why = made(&rig(vec![round], &[], 30.0, vec![])).err().unwrap();
    assert!(why.contains("draw its outline of lines alone"), "{why}");
}
