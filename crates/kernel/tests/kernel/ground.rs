//! Ground between heights (4.16): what it holds is known from its plan and the heights, and a pit in it is as large as what was dug.

use crate::rig::{prism, rect};
use crate::winds::close;
use ludwig_kernel::{Body, Cover, Join, Source, Sweep, Unlofted, ground, join};
use ludwig_math::curve::Plane;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Dir3, Point3, Vec3};

const T: Tol = Tol::RESOLUTION;

fn points(all: &[[f64; 3]]) -> Vec<Point3> {
    all.iter().map(|[x, y, z]| Point3::new(*x, *y, *z)).collect()
}

/// A plot of 40 by 30 m that rises by 4 and by 2 percent, in one face, with one corner more on its first side.
fn slope(bottom: f64) -> Sweep {
    let z = |x: f64, y: f64| [x, y, 0.04 * x + 0.02 * y];
    let corners = points(&[z(0., 0.), z(40000., 0.), z(40000., 30000.), z(0., 30000.), z(10000., 0.)]);
    let sides = [vec![0, 4], vec![1], vec![2], vec![3]];
    ground(&Cover { corners: &corners, faces: &[vec![0, 4, 1, 2, 3]], sides: &sides }, bottom, T).unwrap()
}

#[test]
fn a_slope_holds_its_mean_height_over_its_plan() {
    let s = slope(-3000.0);
    let c = s.body.counts();
    assert_eq!((c.vertices, c.edges, c.faces), (9, 13, 6));
    close(s.body.measures().volume, 40000. * 30000. * (3000. + 0.04 * 20000. + 0.02 * 15000.), 1e-12);
    let sides = (0..4).map(|span| Source::Side { ring: 0, span });
    assert_eq!(s.sources, [Source::End].into_iter().chain(sides).chain([Source::Start]).collect::<Vec<_>>());
}

#[test]
fn a_hill_holds_a_pyramid_more_whichever_way_its_outline_runs() {
    let corners =
        points(&[[0., 0., 0.], [40000., 0., 0.], [40000., 30000., 0.], [0., 30000., 0.], [20000., 15000., 3000.]]);
    let faces = [vec![0, 1, 4], vec![1, 2, 4], vec![2, 3, 4], vec![3, 0, 4]];
    let sides = [vec![0], vec![1], vec![2], vec![3]];
    let hill = ground(&Cover { corners: &corners, faces: &faces, sides: &sides }, -1000.0, T).unwrap();
    close(hill.body.measures().volume, 40000. * 30000. * 2000., 1e-12);
    let back: Vec<Point3> = [0, 3, 2, 1, 4].map(|k: usize| corners[k]).to_vec();
    let faces = [vec![3, 4, 0], vec![2, 4, 3], vec![1, 4, 2], vec![0, 4, 1]];
    let same = ground(&Cover { corners: &back, faces: &faces, sides: &sides }, -1000.0, T).unwrap();
    close(same.body.measures().volume, hill.body.measures().volume, 1e-12);
}

#[test]
fn a_pit_takes_out_of_a_slope_what_lies_under_it() {
    let s = slope(-3000.0);
    let pit = Body::new(prism(&rect(12000., 9000., 20000., 15000.), &[], -2000.0, 9000.0)).unwrap();
    let dug = join(&s.body, &pit, Join::Cut).unwrap().body;
    let gone = 8000. * 6000. * (2000. + 0.04 * 16000. + 0.02 * 12000.);
    close(s.body.measures().volume - dug.measures().volume, gone, 1e-9);
    // Cut upright along x it is a trapezium less the pit.
    let plane = Plane::new(Point3::new(0., 12000., 0.), Dir3::new(Vec3::new(0., -1., 0.)).unwrap());
    let area = dug.section(&plane).unwrap().area;
    let whole = 40000. * (3000. + 0.02 * 12000. + 0.04 * 20000.);
    close(area, whole - 8000. * (2000. + 0.02 * 12000. + 0.04 * 16000.), 1e-9);
}

#[test]
fn a_cover_that_does_not_fit_is_refused() {
    let corners = points(&[[0., 0., 0.], [10., 0., 0.], [10., 10., 0.], [0., 10., 5.]]);
    let sides = [vec![0], vec![1], vec![2], vec![3]];
    let made = |faces: &[Vec<usize>], bottom| ground(&Cover { corners: &corners, faces, sides: &sides }, bottom, T);
    assert!(matches!(made(&[vec![0, 1, 2, 3]], -1.0), Err(Unlofted::Twisted { .. })));
    assert!(matches!(made(&[vec![0, 1, 9]], -1.0), Err(Unlofted::Unlike { .. })));
    assert!(matches!(made(&[vec![0, 1, 2]], -1.0), Err(Unlofted::Unsound(_))), "a hole in the cover");
    assert!(made(&[vec![0, 1, 2], vec![0, 2, 3]], -1.0).is_ok());
}
