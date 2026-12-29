//! Parts along a way in space (6.3): a spring and a bent handrail hold what the formula says, square and round and hollow, stand
//! where the book says they reach, are cut and seen, and one that crosses itself is refused by name.

use crate::linked::{Rig, add, frame, iid, p, pid, rectangle, side};
use ludwig_book::edit::Edit;
use ludwig_book::extent::along;
use ludwig_book::model::{Definition, How, Pipe};
use ludwig_book::pipe::Leg;
use ludwig_book::{Point3, Vec3};
use ludwig_engine::solids::{Face, Shape};
use ludwig_math::tol::Tol;
use ludwig_plane::curve::Circle;
use ludwig_plane::path;
use std::f64::consts::PI;
use std::sync::Arc;

fn at(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn round(radius: f64) -> path::Path {
    let circle = Circle::new(p(5000.0, 700.0), radius, Tol::RESOLUTION).unwrap();
    path::Path::from_circle(circle, Tol::RESOLUTION).unwrap()
}

/// A rectangle drawn away from the figure's zero.
fn flat(wide: f64, high: f64) -> path::Path {
    rectangle(p(700.0, -300.0), p(700.0 + wide, -300.0 + high))
}

/// A solid of `outline` along the way, with `hole` through it.
fn rig(outline: path::Path, hole: Option<path::Path>, pipe: Pipe) -> Rig {
    let mut r = Rig::new();
    let holes = hole.iter().map(|_| iid("bore")).collect();
    let places = vec![ludwig_book::frame::Frame::plan(Default::default())].into();
    let def = Definition { name: "Rail".into(), outline: iid("bar"), holes, how: How::Pipe(pipe), places, ..frame() };
    r.edit([add("bar", outline)].into_iter().chain(hole.map(|h| add("bore", h))).collect());
    r.edit(vec![Edit::AddPart { id: pid("rail"), def }]);
    r
}

fn made(r: &Rig) -> Result<Arc<Shape>, String> {
    r.solids.part(&pid("rail")).unwrap().as_ref().map(|s| Arc::clone(&s.shape)).map_err(ToString::to_string)
}

fn holds(r: &Rig, volume: f64) {
    let have = made(r).unwrap().measures.volume_mm3;
    assert!((have - volume).abs() <= 1e-9 * volume, "{have} for {volume}");
}

/// What the book says of how far it reaches is what the solid does.
fn reaches(r: &Rig, ways: &[usize]) {
    let part = r.book.part(&pid("rail")).unwrap();
    let measures = made(r).unwrap().measures;
    for &k in ways {
        let way = [Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 0.0, 1.0)][k];
        let said = along(&r.book, part, part.def.places.first().unwrap().pose, way).unwrap();
        let has = [measures.min[k], measures.max[k]];
        assert!(said.iter().zip(has).all(|(a, b)| (a - b).abs() < 1e-6), "{k}: {said:?} for {has:?}");
    }
}

/// Up a stair, level round its landing, and down to a wall.
fn handrail(bend: f64) -> Pipe {
    let points = [
        [0.0, 0.0, 900.0],
        [3000.0, 0.0, 2700.0],
        [4000.0, 0.0, 2700.0],
        [4000.0, 1200.0, 2700.0],
        [4000.0, 1200.0, 2300.0],
    ];
    Pipe::through(&points.map(|[x, y, z]| at(x, y, z)), bend).unwrap()
}

/// How long the middle of a way is: each corner is cut by twice its tangent, and has its arc for that.
fn long(pipe: &Pipe) -> f64 {
    let ends = pipe.legs.iter().filter_map(|leg| if let Leg::To(p) = leg { Some(*p) } else { None });
    let points: Vec<Point3> = std::iter::once(pipe.from).chain(ends).collect();
    let legs: f64 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
    let bend = |w: &[Point3]| {
        let (a, b) = (w[1] - w[0], w[2] - w[1]);
        let turn = (a.dot(b) / (a.length() * b.length())).acos();
        pipe.bend * (turn - 2.0 * (turn / 2.0).tan())
    };
    legs + points.windows(3).map(bend).sum::<f64>()
}

#[test]
fn a_bent_handrail_holds_its_outline_times_its_length() {
    let rail = handrail(120.0);
    let r = rig(round(21.0), None, rail.clone());
    holds(&r, PI * 21.0 * 21.0 * long(&rail));
    reaches(&r, &[0, 1, 2]);
    // Its one round side is one name all along, and its two ends are its own.
    let shape = made(&r).unwrap();
    assert!(shape.faces.iter().all(|f| f.len() == 1) && shape.diagnostics.is_empty());
    let count = |face: &Face| shape.faces.iter().flatten().filter(|f| *f == face).count();
    assert_eq!([count(&Face::Start), count(&Face::End)], [1, 1]);
    assert!(count(&side("bar", 0)) >= 7);

    let r = rig(flat(60.0, 25.0), None, rail.clone());
    holds(&r, 60.0 * 25.0 * long(&rail));
    reaches(&r, &[0, 1, 2]);
    let r = rig(round(21.0), Some(round(18.0)), rail.clone());
    holds(&r, PI * (21.0 * 21.0 - 18.0 * 18.0) * long(&rail));
    // With sharp corners the mitres take on one side what they give on the other.
    let sharp = handrail(0.0);
    for (outline, area) in [(round(21.0), PI * 21.0 * 21.0), (flat(60.0, 25.0), 60.0 * 25.0)] {
        let r = rig(outline, None, sharp.clone());
        holds(&r, area * long(&sharp));
        reaches(&r, &[0, 1, 2]);
    }
}

#[test]
fn a_spring_holds_its_outline_times_its_length() {
    for degrees in [2880.0, -2880.0, 250.0] {
        let spring = Pipe::coil(40.0, degrees, 120.0);
        let long = (40.0 * degrees.to_radians()).hypot(120.0);
        let r = rig(round(3.0), None, spring.clone());
        holds(&r, PI * 9.0 * long);
        reaches(&r, &[2]);
        let r = rig(flat(5.0, 4.0), None, spring);
        holds(&r, 20.0 * long);
        reaches(&r, &[2]);
    }
}

#[test]
fn an_arch_goes_over_where_it_is_highest() {
    let axis = Vec3::new(0.0, 0.6, 0.8);
    let arch = Leg::Round { center: at(0.0, 0.0, 200.0), axis, degrees: 235.0, climb: 0.0 };
    let r = rig(flat(80.0, 30.0), None, Pipe { from: at(-500.0, 0.0, 200.0), legs: vec![arch], bend: 0.0 });
    holds(&r, 2400.0 * 500.0 * 235.0_f64.to_radians());
    reaches(&r, &[0, 1, 2]);
}

#[test]
fn what_crosses_itself_is_refused_by_name() {
    let close = rig(round(3.0), None, Pipe::coil(40.0, 2880.0, 45.0));
    let said = made(&close).err().unwrap();
    assert!(said.contains("one turn meets the next"), "{said}");
    let points =
        [[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 500.0, 0.0], [500.0, 500.0, 0.0], [500.0, -500.0, 10.0]];
    let pipe = |bend| Pipe::through(&points.map(|[x, y, z]| at(x, y, z)), bend).unwrap();
    let said = made(&rig(round(20.0), None, pipe(0.0))).err().unwrap();
    assert!(said.contains("pieces 1 and 4 of the path meet"), "{said}");
    let said = made(&rig(round(20.0), None, pipe(300.0))).err().unwrap();
    assert!(said.contains("does not fit at corner 3"), "{said}");
    let thick = made(&rig(round(130.0), None, handrail(120.0))).err().unwrap();
    assert!(thick.contains("reaches the middle"), "{thick}");
}
