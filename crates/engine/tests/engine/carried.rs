//! Parts carried along a path of their figure (OC15d): a small gutter, drawn on the plan of the flat frame beside its path.

use crate::linked::{Rig, add, frame, iid, p, pid, polyline, sid, side};
use ludwig_book::Vec2;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::model::{Along, Definition, How, Place};
use ludwig_engine::solids::{Face, Shape};
use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Span};
use std::f64::consts::PI;
use std::sync::Arc;

/// An L, 60 wide and 40 high, its upright leg at the left: its area is 60·10 + 10·30.
fn ell() -> path::Path {
    polyline(&[
        p(2000.0, 0.0),
        p(2060.0, 0.0),
        p(2060.0, 10.0),
        p(2010.0, 10.0),
        p(2010.0, 40.0),
        p(2000.0, 40.0),
        p(2000.0, 0.0),
    ])
}

/// Out along x, a corner, and up along y.
fn rig(along: Along) -> Rig {
    let mut r = Rig::new();
    let places = vec![Frame::plan(Default::default())];
    let def = Definition {
        name: "Gutter".into(),
        outline: iid("ell"),
        holes: vec![],
        how: How::Along(along),
        places: places.into(),
        ..frame()
    };
    let way = add("way", polyline(&[p(0.0, 2000.0), p(1000.0, 2000.0), p(1000.0, 3000.0)]));
    r.edit(vec![add("ell", ell()), way, Edit::AddPart { id: pid("gutter"), def }]);
    r
}

fn shape(r: &Rig) -> Arc<Shape> {
    Arc::clone(&r.solids.part(&pid("gutter")).unwrap().as_ref().unwrap_or_else(|e| panic!("{e}")).shape)
}

fn refused(r: &Rig) -> String {
    r.solids.part(&pid("gutter")).unwrap().as_ref().err().unwrap().to_string()
}

fn lies(s: &Shape, min: [f64; 3], max: [f64; 3]) {
    let (m, of) = (&s.measures, [min, max]);
    let near = m.min.iter().chain(&m.max).zip(of.iter().flatten()).all(|(a, b)| (a - b).abs() < 1e-9);
    assert!(near, "{m:?} for {of:?}");
}

/// The middle of its area lies this far right of the middle of its foot.
const ASIDE: f64 = (600.0 * 30.0 + 300.0 * 5.0) / 900.0 - 30.0;

#[test]
fn an_outline_stands_upright_on_its_path_with_its_right_to_the_right() {
    let s = shape(&rig(Along::new(iid("way"))));
    // Right of a path that turns left is outside, and its middle goes a longer way for it.
    lies(&s, [0.0, 1970.0, 0.0], [1030.0, 3000.0, 40.0]);
    assert!((s.measures.volume_mm3 - 900.0 * (2000.0 + 2.0 * ASIDE)).abs() < 1e-6, "{:?}", s.measures);
    // The foot is one face over both pieces and an upright side one for each; both ends are there.
    let named = |span| s.named(&side("ell", span)).count();
    assert_eq!([0, 1, 5].map(named), [1, 2, 2]);
    assert_eq!([Face::Start, Face::End].map(|f| s.named(&f).count()), [1, 1]);
    assert!(s.diagnostics.is_empty(), "{:?}", s.diagnostics);
    let s = shape(&rig(Along { mirrored: true, ..Along::new(iid("way")) }));
    assert!((s.measures.volume_mm3 - 900.0 * (2000.0 - 2.0 * ASIDE)).abs() < 1e-6, "{:?}", s.measures);
    // By the corner of its foot, 900 up.
    let s = shape(&rig(Along { at: Vec2::new(-30.0, -900.0), ..Along::new(iid("way")) }));
    lies(&s, [0.0, 1940.0, 900.0], [1060.0, 3000.0, 940.0]);
}

#[test]
fn it_follows_its_outline_and_its_path_and_a_bend_too() {
    let mut r = rig(Along::new(iid("way")));
    let held = r.held.get();
    // Where the outline is drawn makes no difference, and on its side it lies on its side.
    let place = Place { a: 1.0, b: 0.0, t: Vec2::new(70.0, 90.0) };
    r.edit(vec![Edit::Place { sheet: sid("plan"), id: iid("ell"), place }]);
    lies(&shape(&r), [0.0, 1970.0, 0.0], [1030.0, 3000.0, 40.0]);
    let bend = Span::Arc { to: p(1000.0, 2200.0), center: p(800.0, 2200.0), ccw: true };
    let way = [Span::Line { to: p(800.0, 2000.0) }, bend, Span::Line { to: p(1000.0, 3000.0) }];
    let path = path::Path::new(p(0.0, 2000.0), &way, Tol::RESOLUTION).unwrap();
    assert_eq!(r.edit(vec![Edit::Reshape { sheet: sid("plan"), id: iid("way"), path }]), ["gutter"]);
    let long = 1600.0 + (200.0 + ASIDE) * 0.5 * PI;
    assert!((shape(&r).measures.volume_mm3 - 900.0 * long).abs() < 1e-6);
    // Too wide for its bend it is refused by name; without a path too.
    let bend = Span::Arc { to: p(1000.0, 2000.0), center: p(990.0, 2000.0), ccw: false };
    let path = path::Path::new(p(980.0, 2000.0), &[bend], Tol::RESOLUTION).unwrap();
    r.edit(vec![Edit::Reshape { sheet: sid("plan"), id: iid("way"), path }]);
    assert!(refused(&r).contains("Gutter: ") && refused(&r).contains("reaches the middle"), "{}", refused(&r));
    r.edit(vec![Edit::Delete { sheet: sid("plan"), id: iid("way") }]);
    assert!(refused(&r).starts_with("path_gone"), "{}", refused(&r));
    for _ in 0..4 {
        r.undo();
    }
    lies(&shape(&r), [0.0, 1970.0, 0.0], [1030.0, 3000.0, 40.0]);
    assert_eq!(r.held.get(), held);
}

/// Turned by any angle with its outline, the path gives the same solid turned.
#[test]
fn a_drawing_that_is_turned_gives_the_same_solid_turned() {
    let mut along = Along { at: Vec2::new(7.0, -3.0), ..Along::new(iid("way")) };
    let was = shape(&rig(along.clone()));
    let by = ludwig_plane::place::Motion::mirrored(p(0.0, 0.0), p(300.0, 700.0), Tol::RESOLUTION).unwrap();
    along.carried(&by);
    let mut r = rig(along);
    let edits = [("ell", ell()), ("way", polyline(&[p(0.0, 2000.0), p(1000.0, 2000.0), p(1000.0, 3000.0)]))].map(
        |(id, path)| Edit::Reshape { sheet: sid("plan"), id: iid(id), path: by.path(&path, Tol::RESOLUTION).unwrap() },
    );
    r.edit(edits.into());
    let (now, was) = (shape(&r).measures, was.measures);
    assert!((now.volume_mm3 - was.volume_mm3).abs() < 1e-5, "{now:?} {was:?}");
    // The box of the turned solid lies round the turned corners of the first, and its heights are the same.
    assert!((now.min[2] - was.min[2]).abs() < 1e-8 && (now.max[2] - was.max[2]).abs() < 1e-8, "{now:?} {was:?}");
    let ends = [p(0.0, 2000.0), p(1000.0, 3000.0)].map(|at| by.point(at));
    let within = |at: ludwig_book::Point2| {
        (now.min[0] - 1e-6..=now.max[0] + 1e-6).contains(&at.x)
            && (now.min[1] - 1e-6..=now.max[1] + 1e-6).contains(&at.y)
    };
    assert!(ends.into_iter().all(within), "{now:?}");
}
