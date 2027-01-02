//! The view of the solids (L5): six frames lying in two rows, seen from the front left and above. What is painted,
//! what is picked and what a drag does all agree.

use crate::linked::{Rig, add, frame, iid, p, pid, polyline, side};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::model::Definition;
use ludwig_book::section::Side;
use ludwig_book::{Point3, Vec3};
use ludwig_engine::solids::{Face, Stood};
use ludwig_engine::view::{EYE_LEVEL, From, Look, Pick, View, stands};
use ludwig_geometry::DVec3;

const SIZE: [f64; 2] = [800.0, 600.0];

fn seen() -> (Rig, View) {
    let (r, mut view) = (Rig::new(), View::new(SIZE[0], SIZE[1]));
    view.fit(r.solids.parts());
    (r, view)
}

/// Straight down on the plan.
fn above(r: &Rig) -> View {
    let mut view = View::new(SIZE[0], SIZE[1]);
    view.turned(-30.0, 400.0, r.solids.parts());
    view.fit(r.solids.parts());
    view
}

fn near(a: [f64; 2], b: [f64; 2], by: f64) -> bool {
    (a[0] - b[0]).abs() <= by && (a[1] - b[1]).abs() <= by
}

fn face(r: &Rig, pick: &Pick) -> Vec<Face> {
    r.shape(&pick.part.0).faces[pick.face.unwrap()].clone()
}

/// Where a look puts a point of the part on the screen, and how deep: from −1, nearest, to 1.
fn painted(look: &Look, at: [f64; 3]) -> ([f64; 2], f64) {
    let (at, z, w) = divided(look, at);
    assert!((w - 1.0).abs() < 1e-12, "a parallel view has no vanishing point");
    (at, z)
}

/// The same for any view, with how far off the point is: 1 at the depth of the view's middle, 0 at the eye.
fn divided(look: &Look, at: [f64; 3]) -> ([f64; 2], f64, f64) {
    let v = [at[0], at[1], at[2], 1.0];
    let [x, y, z, w] = std::array::from_fn(|row| (0..4).map(|c| f64::from(look.clip[c * 4 + row]) * v[c]).sum::<f64>());
    ([(x / w + 1.0) / 2.0 * SIZE[0], (1.0 - y / w) / 2.0 * SIZE[1]], z / w, w)
}

/// The corners of the boxes of all that stands there.
fn view_corners(r: &Rig) -> Vec<DVec3> {
    let placed = r.solids.parts().iter().filter_map(|(_, made)| made.as_ref().ok());
    placed.flat_map(|p| p.seen().flat_map(|s| stands(p, s)).collect::<Vec<_>>()).collect()
}

fn from(r: &Rig, at: From) -> View {
    let mut view = View::new(SIZE[0], SIZE[1]);
    view.stand(at, r.solids.parts());
    view
}

#[test]
fn fitted_all_six_frames_are_on_the_screen_and_fill_it() {
    let (r, view) = seen();
    let corners = [[0.0, 0.0, 0.0], [1200.0, 0.0, 0.0], [1200.0, 1450.0, 90.0], [0.0, 1450.0, 90.0]];
    let looks = view.looks(r.solids.parts());
    assert_eq!((looks.len(), looks[0].len()), (1, 6));
    let all: Vec<_> = looks[0].iter().flat_map(|look| corners.map(|c| painted(look, c))).collect();
    assert!(all.iter().all(|(_, depth)| depth.abs() < 1.0), "nothing is cut off by depth");
    let span = |k: usize| {
        let on = all.iter().map(|(at, _)| at[k]);
        (on.clone().fold(f64::MAX, f64::min), on.fold(f64::MIN, f64::max))
    };
    let (x, y) = (span(0), span(1));
    assert!(x.0 > 0.0 && x.1 < SIZE[0] && y.0 > 0.0 && y.1 < SIZE[1], "{x:?} {y:?}");
    assert!((x.1 - x.0) / SIZE[0] > 0.8 || (y.1 - y.0) / SIZE[1] > 0.8, "{x:?} {y:?}");
}

/// With the eye close to a wall all behind it is still told apart: the graphics tell 2^24 depths, and near the far end a wall that is
/// 10 mm before another one has a good many of them to itself. Else walls far off show through nearer ones, in torn blocks.
#[test]
fn from_very_near_what_lies_far_off_is_still_told_apart() {
    let r = Rig::new();
    for zoom in [1.0, 10.0, 100.0, 1000.0] {
        let mut view = from(&r, From::EyeLevel);
        view.zoom([400.0, 300.0], zoom);
        let model = Look { clip: view.model(r.solids.parts()), eye: [0.0; 3], foot: [0.0; 16] };
        // Along the line of sight `off` grows by 1 on the way from the eye to the middle.
        let grows = DVec3::from_array([3, 7, 11].map(|i| f64::from(model.clip[i])));
        let away = 1.0 / grows.length();
        let off = |mm: f64| {
            let from = divided(&model, [0.0; 3]).2;
            divided(&model, (grows.normalize() * (mm - from * away)).to_array()).1
        };
        let told = (off(3010.0) - off(3000.0)) * f64::from(1 << 23);
        assert!(told > 16.0, "{zoom}: the eye is {away:.1} mm from the middle, and 10 mm are {told:.1} depths");
    }
}

/// How far off a point is runs from 0 at the corner nearest the eye to 1 at the farthest, in a parallel view and in perspective, and evenly between: halfway
/// there is half as far, where a depth in perspective is not (V620).
#[test]
fn how_far_off_a_point_is_runs_evenly_from_the_nearest_corner_to_the_farthest() {
    let (r, mut view) = seen();
    for perspective in [false, true] {
        if perspective {
            view.stand(From::Perspective, r.solids.parts());
        }
        let model = Look { clip: view.model(r.solids.parts()), eye: [0.0; 3], foot: [0.0; 16] };
        let [deep, off, more] = view.distance(r.solids.parts()).map(f64::from);
        let far = |at: [f64; 3]| {
            let (_, z, w) = divided(&model, at);
            z * w * deep + w * off + more
        };
        let corners: Vec<[f64; 3]> = view_corners(&r).into_iter().map(|c| [c.x, c.y, c.z]).collect();
        let (least, most) =
            corners.iter().map(|c| far(*c)).fold((1.0, 0.0), |(a, b): (f64, f64), n| (a.min(n), b.max(n)));
        assert!(least.abs() < 0.01 && (most - 1.0).abs() < 0.01, "{perspective}: {least} {most}");
        let [a, b] = [corners[0], corners[7]];
        let half = far(std::array::from_fn(|i| (a[i] + b[i]) / 2.0));
        assert!((half - (far(a) + far(b)) / 2.0).abs() < 1e-6, "{perspective}: {half}");
    }
}

/// What is drawn in the model beside the solids is painted where a solid there would be, also past them (VC2).
#[test]
fn the_model_itself_is_painted_as_the_solids_in_it_are() {
    let (r, mut view) = seen();
    for perspective in [false, true] {
        if perspective {
            view.stand(From::Perspective, r.solids.parts());
        }
        let model = Look { clip: view.model(r.solids.parts()), eye: [0.0; 3], foot: [0.0; 16] };
        let looks = view.looks(r.solids.parts());
        for (i, look) in looks[0].iter().enumerate() {
            let [x, y] = [1350.0 * (i % 3) as f64, 1750.0 * (i / 3) as f64];
            for own in [[0.0; 3], [1200.0, 1450.0, 90.0], [-9000.0, 300.0, 40.0]] {
                let ((at, deep, _), (to, far, _)) =
                    (divided(look, own), divided(&model, [own[0] + x, own[1] + y, own[2]]));
                assert!(near(at, to, 1e-2) && (deep - far).abs() < 1e-4, "{i} {own:?}: {at:?} {to:?} {deep} {far}");
            }
        }
    }
}

#[test]
fn a_wide_screen_is_filled_by_height_and_a_tall_one_by_width() {
    let r = Rig::new();
    for size in [[1600.0, 200.0], [200.0, 1600.0]] {
        let mut view = View::new(size[0], size[1]);
        view.fit(r.solids.parts());
        let corners = [[0.0, 0.0], [3900.0, 0.0], [3900.0, 3200.0], [0.0, 3200.0]];
        for at in corners.iter().flat_map(|c| [0.0, 90.0].map(|z| view.screen(DVec3::new(c[0], c[1], z)))) {
            assert!((0..2).all(|k| at[k] > 0.0 && at[k] < size[k]), "{at:?} on {size:?}");
        }
    }
}

#[test]
fn what_stands_in_front_is_picked_not_what_it_hides() {
    let (r, mut view) = seen();
    let pick = |view: &View, x: f64, y: f64, z: f64| view.pick(r.solids.parts(), view.screen(DVec3::new(x, y, z)));
    // Low over the ground, the first row hides the foot of the second: we see the opening's far edge in between.
    view.turned(0.0, -25.0, r.solids.parts());
    let met = pick(&view, 600.0, 1750.0, 45.0).unwrap();
    assert_eq!((met.place.0, face(&r, &met)), (0, vec![side("opening", 2)]));
    // Lower still, a frame's own sill hides that edge.
    view.turned(0.0, -3.0, r.solids.parts());
    let met = pick(&view, 1000.0, 1380.0, 10.0).unwrap();
    assert_eq!((met.place.0, face(&r, &met)), (0, vec![side("outline", 0)]));
}

#[test]
fn the_nearest_wall_is_picked_in_whatever_order_the_outline_was_drawn() {
    // A trough drawn from an inner corner, so the inner walls come before the outer ones.
    let corners = [(800, 1000), (800, 200), (200, 200), (200, 1000), (0, 1000), (0, 0), (1000, 0), (1000, 1000)];
    let points: Vec<_> = corners.iter().chain(&corners[..1]).map(|&(x, y)| p(x.into(), y.into())).collect();
    let mut r = Rig::new();
    let def = Definition { outline: iid("trough"), holes: Vec::new(), ..frame() };
    r.edit(vec![add("trough", polyline(&points)), Edit::SetPart { id: pid("frame"), def }]);
    let mut view = View::new(SIZE[0], SIZE[1]);
    view.fit(r.solids.parts());
    let at = DVec3::new(800.0, 900.0, 10.0);
    let wall = |view: &View| face(&r, &view.pick(r.solids.parts(), view.screen(at)).unwrap());
    view.turned(0.0, -28.0, r.solids.parts());
    assert_eq!(wall(&view), [side("trough", 5)], "low, the front hides the inner wall");
    view.turned(0.0, 28.0, r.solids.parts());
    assert_eq!(wall(&view), [side("trough", 0)], "from higher up we look over it");
}

#[test]
fn the_paint_and_the_view_put_a_point_in_the_same_place() {
    let (r, view) = seen();
    let looks = view.looks(r.solids.parts());
    // The fifth place stands at (1350, 1750).
    let on = view.screen(DVec3::new(1350.0 + 110.0, 1750.0 + 200.0, 90.0));
    assert!(near(painted(&looks[0][4], [110.0, 200.0, 90.0]).0, on, 1e-3));
    // From above and the front left: up is up, the right goes right, and the top is nearer than the foot.
    let foot = view.screen(DVec3::ZERO);
    assert!(view.screen(DVec3::new(0.0, 0.0, 90.0))[1] < foot[1]);
    assert!(view.screen(DVec3::new(100.0, 0.0, 0.0))[0] > foot[0]);
    assert!(painted(&looks[0][0], [5.0, 5.0, 90.0]).1 < painted(&looks[0][0], [5.0, 5.0, 0.0]).1);
    // A face looks at us by its normal's share of the way to the eye: the top does, the foot does not.
    let eye = looks[0][0].eye;
    assert!(eye[2] > 0.4 && (eye.iter().map(|x| x * x).sum::<f32>() - 1.0).abs() < 1e-6);
}

/// The shade lies on the ground, at height 0, straight under what casts it, however the part stands.
#[test]
fn a_foot_lies_on_the_ground_straight_under_its_part() {
    let mut r = Rig::new();
    let (u, v) = (Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0));
    let stands = Frame::Plane { origin: Point3::new(300.0, 40.0, 700.0), u, v };
    let def = Definition { places: vec![Frame::plan(Default::default()), stands].into(), ..frame() };
    r.edit(vec![Edit::SetPart { id: pid("frame"), def }]);
    let (_, view) = seen();
    let looks = view.looks(r.solids.parts());
    let places = &r.solids.parts()[0].1.as_ref().unwrap().places;
    for (look, Stood { at: place, .. }) in looks[0].iter().zip(places) {
        for own in [[0.0, 0.0, 0.0], [110.0, 200.0, 90.0], [1200.0, 1450.0, 90.0]] {
            let at = place.transform_point(DVec3::from_array(own));
            let on = view.screen(DVec3::new(at.x, at.y, 0.0));
            let foot = painted(&Look { clip: look.foot, ..*look }, own).0;
            assert!(near(foot, on, 1e-3), "{own:?} {foot:?} {on:?}");
        }
    }
}

#[test]
fn a_face_is_picked_by_the_name_of_the_curve_that_swept_it() {
    let (r, view) = seen();
    let pick = |x: f64, y: f64, z: f64| view.pick(r.solids.parts(), view.screen(DVec3::new(x, y, z)));
    // The top of the fourth frame, in the second row.
    let top = pick(50.0, 1800.0, 90.0).unwrap();
    assert_eq!((&top.part, top.place.0, face(&r, &top)), (&pid("frame"), 3, vec![Face::End]));
    assert!(top.at.distance(DVec3::new(50.0, 1800.0, 90.0)) < 1e-6, "{:?}", top.at);
    // The front, low on it: the outline's first edge. Then the opening's far edge, seen through the opening.
    let front = pick(600.0, 0.0, 45.0).unwrap();
    assert_eq!((front.place.0, face(&r, &front)), (0, vec![side("outline", 0)]));
    let head = pick(600.0, 1380.0, 80.0).unwrap();
    assert_eq!((head.place.0, face(&r, &head)), (0, vec![side("opening", 2)]));
    // The underside is behind the solid, so the top is what is met there.
    assert_eq!(face(&r, &pick(600.0, 190.0, 0.0).unwrap()), [Face::End]);
    // Through the opening's middle there is nothing, nor beside the model.
    assert_eq!(pick(600.0, 790.0, 0.0), None);
    assert_eq!(view.pick(r.solids.parts(), [2.0, 2.0]), None);
}

#[test]
fn turned_over_the_foot_is_what_we_see() {
    let (r, mut view) = seen();
    view.turned(0.0, -400.0, r.solids.parts());
    let under = view.pick(r.solids.parts(), view.screen(DVec3::new(50.0, 700.0, 0.0))).unwrap();
    assert_eq!((under.place.0, face(&r, &under)), (0, vec![Face::Start]));
}

#[test]
fn from_straight_above_the_plan_lies_as_it_is_drawn() {
    let r = Rig::new();
    let view = above(&r);
    let [o, x, y] = [[0.0, 0.0], [1000.0, 0.0], [0.0, 1000.0]].map(|[x, y]| view.screen(DVec3::new(x, y, 90.0)));
    let long = 1000.0 * view.px_per_mm();
    assert!(near(x, [o[0] + long, o[1]], 1e-9) && near(y, [o[0], o[1] - long], 1e-9), "{o:?} {x:?} {y:?}");
}

#[test]
fn a_zoom_keeps_what_is_under_the_pointer_and_a_pan_carries_it() {
    let (r, mut view) = seen();
    let at = [610.0, 170.0];
    let corner = DVec3::new(1200.0, 0.0, 90.0);
    let (scale, was) = (view.px_per_mm(), view.screen(corner));
    view.zoom(at, 2.0);
    let now = view.screen(corner);
    assert_eq!(view.px_per_mm(), scale * 2.0);
    assert!(near(now, [at[0] + 2.0 * (was[0] - at[0]), at[1] + 2.0 * (was[1] - at[1])], 1e-9));
    view.pan(31.0, -17.0);
    assert!(near(view.screen(corner), [now[0] + 31.0, now[1] - 17.0], 1e-9));
    // A whole turn comes back.
    let was = view.screen(corner);
    view.turned(360.0, 0.0, r.solids.parts());
    assert!(near(view.screen(corner), was, 1e-6), "{was:?}");
    // Nothing that is no number gets in, and no zoom runs away.
    let good = view;
    view.zoom(at, f64::NAN);
    view.pan(f64::INFINITY, 0.0);
    view.turned(f64::NAN, 0.0, r.solids.parts());
    view.resize(0.0, 600.0);
    assert_eq!(view, good);
    view.zoom(at, 1e300);
    assert_eq!(view.px_per_mm(), 1e4);
}

#[test]
fn a_frame_stood_upright_far_from_the_origin_is_painted_and_picked_as_exactly() {
    let mut r = Rig::new();
    // 40 km out, on an upright plane that is seen from behind: its x runs to the left.
    let (origin, u, v) = (Point3::new(4.0e7, 0.0, 0.0), Vec3::new(-1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0));
    let def = Definition { places: vec![Frame::Plane { origin, u, v }].into(), ..frame() };
    r.edit(vec![Edit::SetPart { id: pid("frame"), def }]);
    let mut view = View::new(SIZE[0], SIZE[1]);
    view.fit(r.solids.parts());
    let looks = view.looks(r.solids.parts());
    let place = r.solids.parts()[0].1.as_ref().unwrap().places[0].at;
    for own in [[55.0, 700.0, 90.0], [55.0, 700.0, 0.0], [1150.0, 60.0, 90.0]] {
        let at = view.screen(place.transform_point(DVec3::from_array(own)));
        assert!(near(painted(&looks[0][0], own).0, at, 1e-3), "{own:?}");
    }
    // The way to the eye is told in the frame's own axes, for the shade of its faces.
    let own = [0.433013, 0.5, -0.75];
    assert!(looks[0][0].eye.iter().zip(own).all(|(a, b)| (f64::from(*a) - b).abs() < 1e-5), "{:?}", looks[0][0].eye);
    let foot = view.screen(place.transform_point(DVec3::new(55.0, 700.0, 0.0)));
    assert_eq!(face(&r, &view.pick(r.solids.parts(), foot).unwrap()), [Face::Start]);
}

/// The places to look from (W2a): each shows all of the solids, the way a drawing of that name does.
#[test]
fn from_the_top_the_front_and_the_side_the_model_lies_as_a_drawing_does() {
    let r = Rig::new();
    let o = DVec3::ZERO;
    let way = |view: &View, to: DVec3| {
        let (a, b) = (view.screen(o), view.screen(to * 100.0));
        [b[0] - a[0], a[1] - b[1]].map(|n| (n / (100.0 * view.px_per_mm()) * 1e9).round() / 1e9)
    };
    for (at, x, y, z) in [
        (From::Side(Side::Top), [1.0, 0.0], [0.0, 1.0], [0.0, 0.0]),
        (From::Side(Side::Front), [1.0, 0.0], [0.0, 0.0], [0.0, 1.0]),
        (From::Side(Side::Right), [0.0, 0.0], [1.0, 0.0], [0.0, 1.0]),
    ] {
        let view = from(&r, at);
        assert_eq!([way(&view, DVec3::X), way(&view, DVec3::Y), way(&view, DVec3::Z)], [x, y, z], "{at:?}");
    }
    let mut opens = View::new(SIZE[0], SIZE[1]);
    opens.fit(r.solids.parts());
    assert_eq!(from(&r, From::Axonometric), opens, "a new view is an axonometric");
}

/// An axonometric keeps lengths along an axis wherever they lie; a perspective of the same model from the same side shows the
/// far one smaller, and all of the model.
#[test]
fn a_perspective_shows_what_is_far_smaller_and_an_axonometric_does_not() {
    let r = Rig::new();
    let tall = |view: &View, x: f64, y: f64| {
        let (foot, head) = (view.screen(DVec3::new(x, y, 0.0)), view.screen(DVec3::new(x, y, 1000.0)));
        (foot[0] - head[0]).hypot(foot[1] - head[1])
    };
    let [flat, deep] = [From::Axonometric, From::Perspective].map(|at| from(&r, at));
    assert!((tall(&flat, 0.0, 0.0) - tall(&flat, 3900.0, 3200.0)).abs() < 1e-9);
    assert!(tall(&deep, 0.0, 0.0) > 1.1 * tall(&deep, 3900.0, 3200.0));
    for look in deep.looks(r.solids.parts()).iter().flatten() {
        for c in [[0.0, 0.0, 0.0], [1200.0, 0.0, 0.0], [1200.0, 1450.0, 90.0], [0.0, 1450.0, 90.0]] {
            let (at, z, _) = divided(look, c);
            assert!(at[0] > 0.0 && at[0] < SIZE[0] && at[1] > 0.0 && at[1] < SIZE[1] && z.abs() < 1.0, "{at:?} {z}");
        }
    }
}

#[test]
fn at_eye_level_the_eye_stands_level_at_a_persons_height_and_all_is_seen() {
    let r = Rig::new();
    let view = from(&r, From::EyeLevel);
    let looks = view.looks(r.solids.parts());
    let corners = [[0.0, 0.0, 0.0], [1200.0, 0.0, 0.0], [1200.0, 1450.0, 90.0], [0.0, 1450.0, 90.0]];
    let all: Vec<_> = looks[0].iter().flat_map(|look| corners.map(|c| divided(look, c))).collect();
    for (at, z, w) in &all {
        assert!(at[0] > 0.0 && at[0] < SIZE[0] && at[1] > 0.0 && at[1] < SIZE[1], "{at:?}");
        assert!(z.abs() < 1.0 && *w > 0.0, "nothing is cut off by depth: {z} {w}");
    }
    // What is as high as the eye lies on the horizon, in the middle of the screen, however far off it is.
    for (x, y) in [(0.0, 0.0), (4000.0, 3000.0), (-9e4, 8e4)] {
        let at = view.screen(DVec3::new(x, y, EYE_LEVEL));
        assert!((at[1] - SIZE[1] / 2.0).abs() < 1e-6, "{at:?}");
    }
    // Uprights stay upright, and of two of one height the farther is the smaller.
    let tall = |x: f64, y: f64| {
        let (foot, head) = (view.screen(DVec3::new(x, y, 0.0)), view.screen(DVec3::new(x, y, 1000.0)));
        assert!((foot[0] - head[0]).abs() < 1e-6);
        foot[1] - head[1]
    };
    assert!(tall(0.0, 0.0) > 1.2 * tall(3900.0, 3200.0));
}

/// Paint, screen, pick, zoom and pan agree in perspective as they do in a parallel view.
#[test]
fn in_perspective_what_is_painted_is_what_is_picked() {
    let r = Rig::new();
    let mut view = from(&r, From::EyeLevel);
    view.turned(14.0, 24.0, r.solids.parts());
    view.zoom([500.0, 200.0], 1.7);
    let looks = view.looks(r.solids.parts());
    let mut met = 0;
    for x in (10..800).step_by(9) {
        for y in (10..600).step_by(9) {
            let at = [f64::from(x), f64::from(y)];
            let Some(pick) = view.pick(r.solids.parts(), at) else { continue };
            met += 1;
            assert!(near(view.screen(pick.at), at, 1e-6), "{at:?} {pick:?}");
            let place = r.part(&pick.part.0).at(pick.place).unwrap();
            let own = place.basis().transpose() * (pick.at - place.origin());
            assert!(near(divided(&looks[0][pick.place.0 as usize], own.to_array()).0, at, 0.01), "{at:?} {pick:?}");
        }
    }
    assert!(met > 200, "the frames are on the screen: {met}");
    // Nothing behind the eye is picked.
    let mut close = view;
    close.zoom([400.0, 300.0], 1e4);
    for pick in
        [[10.0, 10.0], [400.0, 300.0], [790.0, 590.0]].map(|at| close.pick(r.solids.parts(), at)).into_iter().flatten()
    {
        let place = r.part(&pick.part.0).at(pick.place).unwrap();
        let own = place.basis().transpose() * (pick.at - place.origin());
        assert!(divided(&close.looks(r.solids.parts())[0][pick.place.0 as usize], own.to_array()).2 > 0.0, "{pick:?}");
    }
}

#[test]
fn a_perspective_view_keeps_its_picture_when_the_screen_changes_and_ends_with_the_next_place() {
    let r = Rig::new();
    let mut view = from(&r, From::EyeLevel);
    let p = DVec3::new(700.0, 900.0, 90.0);
    let share = |at: [f64; 2], size: [f64; 2]| [(at[0] - size[0] / 2.0) / size[1], at[1] / size[1]];
    let before = share(view.screen(p), SIZE);
    view.resize(1000.0, 300.0);
    assert!(near(share(view.screen(p), [1000.0, 300.0]), before, 1e-12), "as much is seen from top to bottom");
    view.resize(SIZE[0], SIZE[1]);
    view.stand(From::Side(Side::Top), r.solids.parts());
    assert_eq!(view, from(&r, From::Side(Side::Top)));
}

#[test]
fn a_kept_view_is_looked_from_again_on_this_screen_and_another() {
    let r = Rig::new();
    for at in [From::Axonometric, From::Perspective, From::EyeLevel] {
        let mut view = from(&r, at);
        view.turned(5.0, 2.8, r.solids.parts());
        view.zoom([100.0, 80.0], 1.3);
        let kept = view.kept();
        let mut other = View::new(SIZE[0], SIZE[1]);
        other.look_from(&kept);
        let p = DVec3::new(700.0, 900.0, 90.0);
        assert!(near(other.screen(p), view.screen(p), 1e-9), "{at:?}");
        assert_eq!(other.kept(), kept, "nothing is lost by looking");
        // On a screen twice as high everything is twice as large.
        let mut large = View::new(2.0 * SIZE[0], 2.0 * SIZE[1]);
        large.look_from(&kept);
        assert!(near(large.screen(p), view.screen(p).map(|n| 2.0 * n), 1e-9), "{at:?}");
    }
}

/// ON5 b: the picture under a sketch is the one the sketch was laid on, at any size.
#[test]
fn a_view_is_looked_through_again_from_the_frame_of_a_sketch_over_it() {
    let r = Rig::new();
    let p = DVec3::new(700.0, 900.0, 90.0);
    for at in From::ALL {
        for (dx, dy) in [(0.0, 0.0), (35.0, 12.0), (-160.0, 500.0), (90.0, -500.0)] {
            let mut view = from(&r, at);
            view.turned(dx, dy, r.solids.parts());
            view.zoom([100.0, 80.0], 1.3);
            let (frame, half) = view.frame();
            frame.check().unwrap();
            let mut other = View::new(SIZE[0], SIZE[1]);
            assert!(other.look_through(&frame, half, r.solids.parts()), "{at:?} {dx} {dy}");
            assert!(near(other.screen(p), view.screen(p), 1e-6), "{at:?} {dx} {dy}: {other:?} {view:?}");
            let mut large = View::new(2.0 * SIZE[0], 2.0 * SIZE[1]);
            assert!(large.look_through(&frame, half, r.solids.parts()));
            assert!(near(large.screen(p), view.screen(p).map(|n| 2.0 * n), 1e-6), "{at:?} {dx} {dy}");
        }
    }
    // A camera that leans, or has a lens that none has, has no such view.
    let tilted = Frame::Plane { origin: Point3::default(), u: Vec3::new(0.6, 0.0, 0.8), v: Vec3::new(-0.8, 0.0, 0.6) };
    assert!(!seen().1.look_through(&tilted, 100.0, r.solids.parts()));
    let Frame::Camera { eye, forward, up, shift, .. } = from(&r, From::Perspective).frame().0 else {
        panic!("a camera")
    };
    let through = |half_height| {
        seen().1.look_through(&Frame::Camera { eye, forward, up, half_height, shift }, 1.0, r.solids.parts())
    };
    assert!(through(1.0) && !through(2.0) && !through(0.005));
}

/// A drag turns the solids where they are: about their middle while all of them are in sight, else about the face in the
/// middle of the screen, in a parallel view and in perspective.
#[test]
fn an_orbit_turns_about_the_middle_of_what_is_seen() {
    let r = Rig::new();
    let parts = r.solids.parts();
    let middle = DVec3::new(1950.0, 1600.0, 45.0);
    for at in [From::Axonometric, From::Perspective] {
        // Moved aside, yet all in sight.
        let mut view = from(&r, at);
        view.zoom([400.0, 300.0], 0.4);
        view.pan(-120.0, 90.0);
        let was = view.screen(middle);
        view.orbit(200.0, -40.0, parts);
        assert!(near(view.screen(middle), was, 1e-6), "{at:?}: {was:?} {:?}", view.screen(middle));
        // Close by, a face is in the middle and the rest is out of sight.
        let mut view = from(&r, at);
        let head = view.screen(DVec3::new(600.0, 1420.0, 90.0));
        view.pan(400.0 - head[0], 300.0 - head[1]);
        view.zoom([400.0, 300.0], 6.0);
        let on = view.pick(parts, [400.0, 300.0]).expect("a frame is in the middle").at;
        view.orbit(60.0, 20.0, parts);
        assert!(near(view.screen(on), [400.0, 300.0], 1e-6), "{at:?}: {:?}", view.screen(on));
    }
    // A quarter turn is a drag of 360 px.
    let (mut dragged, mut told) = (from(&r, From::Axonometric), from(&r, From::Axonometric));
    dragged.orbit(360.0, 0.0, parts);
    told.turned(90.0, 0.0, parts);
    assert_eq!(dragged, told);
}
