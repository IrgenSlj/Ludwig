//! A view that a section cuts open (V400): what stands before its plane is neither painted nor picked, from wherever the eye looks before it,
//! and the faces laid on the cut are those of the section's drawing.

use crate::linked::{Rig, sid};
use ludwig_book::edit::Edit;
use ludwig_book::figures;
use ludwig_book::frame::Frame;
use ludwig_book::placed::Seen;
use ludwig_book::section::Shows;
use ludwig_book::shine::{Kind, Shine};
use ludwig_book::{Point3, Vec3};
use ludwig_engine::view::View;
use ludwig_geometry::DVec3;

const SIZE: [f64; 2] = [800.0, 600.0];

/// Upright through the first row of frames, 700 mm along y, looked at from the front.
const PLANE: Frame =
    Frame::Plane { origin: Point3::new(0.0, 700.0, 0.0), u: Vec3::new(1.0, 0.0, 0.0), v: Vec3::new(0.0, 0.0, 1.0) };

fn times(m: &[f32; 16], v: [f64; 4]) -> [f64; 4] {
    std::array::from_fn(|row| (0..4).map(|c| f64::from(m[c * 4 + row]) * v[c]).sum())
}

/// Where a view paints a point of the model, and how deep: seen from −1 to 1, and never where it lies behind the eye.
fn painted(view: &View, r: &Rig, p: DVec3) -> ([f64; 2], f64) {
    let [x, y, z, w] = times(&view.model(r.solids.parts()), [p.x, p.y, p.z, 1.0]);
    let deep = if w > 0.0 { z / w } else { f64::NEG_INFINITY };
    ([(x / w + 1.0) / 2.0 * SIZE[0], (1.0 - y / w) / 2.0 * SIZE[1]], deep)
}

/// The views that look at the plane from before it: straight, from the sides and above, near, and parallel.
fn before(r: &Rig) -> Vec<View> {
    let parts = r.solids.parts();
    let mut straight = View::new(SIZE[0], SIZE[1]);
    straight.stand_before(&PLANE, parts);
    let mut all = vec![straight];
    for (right, up) in [(50.0, 0.0), (-40.0, 35.0), (10.0, 80.0)] {
        let mut view = straight;
        view.turned(right, up, parts);
        all.push(view);
    }
    let mut near = straight;
    near.zoom([400.0, 300.0], 3.0);
    all.push(near);
    let mut parallel = View::new(SIZE[0], SIZE[1]);
    parallel.cut(Some(&PLANE));
    all.push(parallel);
    all
}

#[test]
fn nothing_before_the_plane_is_in_the_pictures_depth() {
    let r = Rig::new();
    for (i, view) in before(&r).iter().enumerate() {
        assert!(view.is_open(), "{i}");
        for (x, z) in [(0.0, 0.0), (900.0, 90.0), (3900.0, 40.0)] {
            let mut last = f64::NEG_INFINITY;
            for y in [0.0, 600.0, 690.0, 700.0, 710.0, 1450.0, 1750.0, 3200.0] {
                let p = DVec3::new(x, y, z);
                let (at, deep) = painted(view, &r, p);
                let to = view.screen(p);
                assert!((0..2).all(|k| (at[k] - to[k]).abs() < 0.05), "{i} {p:?} {at:?} {to:?}");
                match y {
                    700.0 => assert!((deep + 1.0).abs() < 1e-5, "{i} {p:?} {deep}"),
                    y if y < 700.0 => assert!(deep < -1.0 - 1e-6, "{i} {p:?} {deep}"),
                    _ => assert!(deep > -1.0 + 1e-6 && deep <= 1.0, "{i} {p:?} {deep}"),
                }
                assert!(deep > last || deep == f64::NEG_INFINITY, "{i} {p:?}: farther behind the plane is deeper");
                last = deep;
            }
        }
    }
}

#[test]
fn all_that_is_left_is_in_sight_and_looked_at_straight() {
    let r = Rig::new();
    let view = before(&r)[0];
    let corners =
        [0.0, 3900.0].into_iter().flat_map(|x| [700.0, 3200.0].map(|y| [0.0, 90.0].map(|z| DVec3::new(x, y, z))));
    let at: Vec<_> = corners.flatten().map(|p| view.screen(p)).collect();
    assert!(at.iter().all(|at| (0..2).all(|k| at[k] > 0.0 && at[k] < SIZE[k])), "{at:?}");
    let [a, b] = [0.0, 3900.0].map(|x| view.screen(DVec3::new(x, 700.0, 0.0)));
    assert!((a[1] - b[1]).abs() < 1e-9 && b[0] - a[0] > 0.8 * SIZE[0], "{a:?} {b:?}");
}

#[test]
fn from_behind_the_plane_the_solids_are_whole() {
    let r = Rig::new();
    let mut view = before(&r)[0];
    view.turned(180.0, 0.0, r.solids.parts());
    assert!(!view.is_open());
    let ends = [0.0, 3200.0].map(|y| painted(&view, &r, DVec3::new(10.0, y, 0.0)).1);
    assert!(ends.iter().all(|deep| deep.abs() < 1.0), "{ends:?}");
    view.turned(180.0, 0.0, r.solids.parts());
    assert!(view.is_open(), "and round again it is cut");
    view.cut(None);
    assert!(!view.is_open());
}

#[test]
fn a_click_goes_through_what_is_cut_away_and_stops_on_the_cut() {
    let r = Rig::new();
    for (i, view) in before(&r).iter().enumerate().filter(|(i, _)| *i != 4) {
        // In the left stile of the first frame: the cut itself.
        let on = DVec3::new(50.0, 700.0, 45.0);
        let met = view.pick(r.solids.parts(), view.screen(on)).unwrap();
        assert_eq!(met.place.0, 0, "{i}");
        assert!((met.at - on).length() < 1e-6, "{i} {:?}", met.at);
    }
    // Straight through the opening: the far side of it, or what is seen past that, and never the sill before the plane.
    let view = before(&r)[0];
    let met = view.pick(r.solids.parts(), view.screen(DVec3::new(600.0, 1380.0, 45.0))).unwrap();
    assert!((met.at.y - 1380.0).abs() < 1e-6 && met.place.0 == 0, "{met:?}");
}

/// The light sees the same model, though the depth of the view goes on otherwise.
#[test]
fn a_shadow_falls_in_a_cut_view_as_in_a_whole_one() {
    let r = Rig::new();
    let parts = r.solids.parts();
    for (i, view) in before(&r).iter().enumerate() {
        let light = view.light(&Shine { kind: Kind::Sun, ..Shine::default() }).unwrap();
        let (cut, falls) = (view.model(parts), view.falls(parts, light));
        let lit = |p: DVec3| times(&falls, times(&cut, [p.x, p.y, p.z, 1.0]));
        for p in [DVec3::new(10.0, 20.0, 0.0), DVec3::new(900.0, 1400.0, 90.0)] {
            let (a, b) = (lit(p), lit(p + light * 400.0));
            assert!((a[3] - 1.0).abs() < 1e-3 && (0..2).all(|k| (a[k] - b[k]).abs() < 4e-3), "{i} {a:?} {b:?}");
            assert!(b[2] < a[2] - 0.01, "{i} {a:?} {b:?}");
        }
    }
}

#[test]
fn the_faces_on_the_cut_are_those_of_the_drawing() {
    let mut r = Rig::new();
    let shows = Shows { seen: Seen::Section, beyond: true, hidden: false };
    r.edit(vec![Edit::AddView { id: sid("a"), name: "a".into(), frame: PLANE, shows }]);
    assert!(r.recut());
    let bytes = figures::section(&r.book, &sid("a")).unwrap();
    let count = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
    let faces = &bytes[4..4 + count * 12];
    let numbers: Vec<f32> = faces.chunks_exact(4).map(|n| f32::from_le_bytes(n.try_into().unwrap())).collect();
    let corners: Vec<DVec3> =
        numbers.chunks_exact(3).map(|p| DVec3::new(p[0].into(), p[1].into(), p[2].into())).collect();
    assert!(corners.iter().all(|p| p.y == 700.0));
    let area: f64 = corners.chunks_exact(3).map(|t| (t[1] - t[0]).cross(t[2] - t[0]).length() / 2.0).sum();
    // Two stiles of 110 by 90 in each of the three frames of the first row.
    assert_eq!(area, 6.0 * 110.0 * 90.0);
    // Their outlines, four sides each, and nothing of what is drawn behind the cut.
    let drawn = &bytes[4 + count * 12..];
    assert_eq!(drawn[..4], [0; 4], "no area among them");
    assert_eq!(drawn[4..].len(), 6 * 4 * 2 * 16);
    assert!(figures::section(&r.book, &sid("plan")).is_none() && figures::section(&r.book, &sid("no")).is_none());
}
