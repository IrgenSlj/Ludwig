//! Ground between heights (4.16): its volume by its formula, each side named by the outline, cut by other solids and by planes, and
//! what cannot be ground refused by reason.

use crate::linked::{Rig, add, frame, iid, p, pid, polyline, rectangle, side};
use ludwig_book::edit::Edit;
use ludwig_book::extent::heights;
use ludwig_book::frame::Frame;
use ludwig_book::model::{By, Definition, How, With};
use ludwig_book::terrain::Terrain;
use ludwig_engine::solids::{Face, Shape};
use ludwig_math::tol::Tol;
use ludwig_plane::curve::Circle;
use ludwig_plane::path::Path;
use std::sync::Arc;

/// A plot of 10 by 6 m with these heights, each at a place in mm.
fn rig(plot: Path, all: &[[f64; 3]], depth: f64) -> Rig {
    let mut r = Rig::new();
    let ground = Terrain { heights: all.iter().map(|[x, y, z]| (p(*x, *y), *z)).collect(), depth };
    let def = on_plan("Ground", "plot", How::Ground(ground));
    r.edit(vec![add("plot", plot)]);
    r.edit(vec![Edit::AddPart { id: pid("ground"), def }]);
    r
}

fn on_plan(name: &str, outline: &str, how: How) -> Definition {
    let places = vec![Frame::plan(Default::default())].into();
    Definition { name: name.into(), outline: iid(outline), holes: vec![], how, places, ..frame() }
}

fn plot() -> Path {
    rectangle(p(0.0, 0.0), p(10000.0, 6000.0))
}

fn made(r: &Rig) -> Result<Arc<Shape>, String> {
    r.solids.part(&pid("ground")).unwrap().as_ref().map(|s| Arc::clone(&s.shape)).map_err(ToString::to_string)
}

fn holds(r: &Rig, volume: f64) {
    let got = made(r).unwrap().measures.volume_mm3;
    assert!((got - volume).abs() <= 1e-9 * volume, "{got} for {volume}");
}

const SLOPE: [[f64; 3]; 4] = [[0.0, 0.0, 0.0], [10000.0, 0.0, 0.0], [10000.0, 6000.0, 1500.0], [0.0, 6000.0, 1500.0]];

#[test]
fn a_slope_is_one_face_over_a_level_bottom_and_each_side_has_its_name() {
    for plot in [plot(), polyline(&[p(0.0, 0.0), p(0.0, 6000.0), p(10000.0, 6000.0), p(10000.0, 0.0), p(0.0, 0.0)])] {
        let r = rig(plot.clone(), &SLOPE, 500.0);
        // Half a metre under the lowest place, and half the rise on top.
        holds(&r, 10000.0 * 6000.0 * (500.0 + 750.0));
        let shape = made(&r).unwrap();
        let faces: Vec<Face> = shape.faces.iter().map(|f| f[0].clone()).collect();
        assert_eq!(faces.len(), 6);
        for face in (0..4).map(|i| side("plot", i)).chain([Face::Start, Face::End]) {
            assert_eq!(faces.iter().filter(|f| **f == face).count(), 1, "{face:?}");
        }
        let part = r.book.part(&pid("ground")).unwrap();
        let told = heights(&r.book, part, part.def.places.first().unwrap().pose).unwrap();
        assert!((told[0] + 500.0).abs() < 1e-6 && (told[1] - 1500.0).abs() < 1e-6, "{told:?}");
        assert!((shape.measures.max[2] - 1500.0).abs() < 1e-6 && (shape.measures.min[2] + 500.0).abs() < 1e-6);
    }
}

#[test]
fn a_hill_in_the_middle_has_a_face_to_each_side() {
    let level = [[0.0, 0.0], [10000.0, 0.0], [10000.0, 6000.0], [0.0, 6000.0]].map(|[x, y]| [x, y, 0.0]);
    let all: Vec<_> = level.into_iter().chain([[5000.0, 3000.0, 1200.0]]).collect();
    let r = rig(plot(), &all, 1000.0);
    // The block, and a pyramid on it.
    holds(&r, 6.0e7 * 1000.0 + 6.0e7 * 1200.0 / 3.0);
    let top = made(&r).unwrap().faces.iter().filter(|f| f.contains(&Face::End)).count();
    assert_eq!(top, 4);
}

#[test]
fn a_basement_is_cut_out_of_it() {
    let mut r = rig(plot(), &SLOPE, 3000.0);
    r.edit(vec![add("pit", rectangle(p(2000.0, 1000.0), p(6000.0, 5000.0)))]);
    // From 2 m under the plan to well over the ground.
    let mut pit = on_plan("Pit", "pit", How::Depth(6000.0));
    pit.places = vec![Frame::plan(ludwig_math::vec::Point3::new(0.0, 0.0, -2000.0))].into();
    r.edit(vec![Edit::AddPart { id: pid("pit"), def: pit }]);
    let def = r.book.part(&pid("ground")).unwrap().def.clone();
    let with = vec![With { by: By::Cut, part: pid("pit"), kept: false }];
    r.edit(vec![Edit::SetPart { id: pid("ground"), def: Definition { with, ..def } }]);
    // The slope is 750 high over the middle of the pit, which is 4 by 4 m.
    holds(&r, 6.0e7 * (3000.0 + 750.0) - 1.6e7 * (2000.0 + 750.0));
}

#[test]
fn what_cannot_be_ground_is_told() {
    let round = Path::from_circle(Circle::new(p(0.0, 0.0), 3000.0, Tol::RESOLUTION).unwrap(), Tol::RESOLUTION).unwrap();
    let said = made(&rig(round, &SLOPE, 500.0)).err().unwrap();
    assert!(said.contains("draw its outline of lines alone"), "{said}");
    let twice = [[1000.0, 1000.0, 0.0], [1000.0, 1000.0, 300.0]];
    let said = made(&rig(plot(), &twice, 500.0)).err().unwrap();
    assert!(said.contains("heights 1 and 2 differ at one place"), "{said}");
}
