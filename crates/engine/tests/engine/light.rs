//! The light of a view (V291, V314): which way it comes, where a shadow ends on the ground, and what the light sees.

use crate::linked::{Rig, frame, pid};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::model::Definition;
use ludwig_book::section::Side;
use ludwig_book::shine::{Kind, Shine};
use ludwig_book::{Point3, Vec3};
use ludwig_engine::view::{From, View, spot, stands};
use ludwig_geometry::DVec3;

const SIZE: [f64; 2] = [800.0, 600.0];

fn sun(turn: f64, height: f64) -> Shine {
    Shine { kind: Kind::Sun, sun: [turn, height], ..Shine::default() }
}

/// The frames, one of them upright as a post, and a view from one of the places.
fn standing(at: From) -> (Rig, View) {
    let mut r = Rig::new();
    let (u, v) = (Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0));
    let post = Frame::Plane { origin: Point3::new(300.0, 40.0, 0.0), u, v };
    let def = Definition { places: vec![Frame::plan(Default::default()), post].into(), ..frame() };
    r.edit(vec![Edit::SetPart { id: pid("frame"), def }]);
    let mut view = View::new(SIZE[0], SIZE[1]);
    view.stand(at, r.solids.parts());
    (r, view)
}

fn times(m: &[f32; 16], v: [f64; 4]) -> [f64; 4] {
    std::array::from_fn(|row| (0..4).map(|c| f64::from(m[c * 4 + row]) * v[c]).sum())
}

fn on_screen([x, y, _, w]: [f64; 4]) -> [f64; 2] {
    [(x / w + 1.0) / 2.0 * SIZE[0], (1.0 - y / w) / 2.0 * SIZE[1]]
}

/// A post of height h throws a shadow h / tan(height of the sun) long, away from it.
#[test]
fn a_posts_shadow_is_as_long_as_the_formula_says() {
    for at in [From::Axonometric, From::Perspective, From::Side(Side::Top)] {
        let (r, view) = standing(at);
        let place = r.solids.parts()[0].1.as_ref().unwrap().places[1].at;
        for (height, tan) in [(20.0, 0.363_970_234_266), (45.0, 1.0), (70.0, 2.747_477_419_455)] {
            for (turn, [x, y]) in [(200.0, [-0.939_692_620_786, -0.342_020_143_326]), (90.0, [0.0, 1.0])] {
                let light = view.light(&sun(turn, height)).unwrap();
                assert!(view.throws(light));
                let look = view.looks_in(r.solids.parts(), Some(light))[0][1];
                // The top of the post, 1450 up.
                let own = [110.0, 1450.0, 90.0];
                let top = place.transform_point(DVec3::from_array(own));
                assert!((top.z - 1450.0).abs() < 1e-9);
                let long = 1450.0 / tan;
                let end = view.screen(DVec3::new(top.x - x * long, top.y - y * long, 0.0));
                let foot = times(&look.foot, [own[0], own[1], own[2], 1.0]);
                let shown = on_screen(foot);
                assert!((0..2).all(|k| (shown[k] - end[k]).abs() < 1e-2), "{turn} {height} {shown:?} {end:?}");
                assert!((foot[2] - 1450.0 * 1e-6).abs() < 1e-9, "its height, for what is below the ground");
            }
        }
    }
}

/// What lies below the ground leaves no shade on it (V433, V447), so each point's height goes along with its foot in every look, also in one with
/// no light, whose shade is straight under the solid.
#[test]
fn a_foot_has_the_height_of_its_point_with_a_light_and_without() {
    for at in [From::Axonometric, From::Perspective, From::Side(Side::Top)] {
        let (r, view) = standing(at);
        let light = view.light(&sun(200.0, 45.0));
        for light in [None, light] {
            let look = view.looks_in(r.solids.parts(), light)[0][1];
            // The post stands on the ground: its own height is the model's.
            for own in [[110.0, 1450.0, 90.0], [110.0, 0.0, 90.0], [0.0, -300.0, 0.0]] {
                let foot = times(&look.foot, [own[0], own[1], own[2], 1.0]);
                assert!((foot[2] - own[1] * 1e-6).abs() < 1e-9, "{light:?} {own:?}: {foot:?}");
            }
        }
    }
}

/// Points on one line towards the light are one point to it, the nearer one before the other: in a parallel view and in perspective.
#[test]
fn the_light_sees_what_lies_nearest_to_it() {
    for at in [From::Axonometric, From::Perspective, From::EyeLevel, From::Side(Side::Top)] {
        let (r, mut view) = standing(at);
        for close in [1.0, 6.0] {
            view.zoom([400.0, 300.0], close);
            let parts = r.solids.parts();
            for shine in
                [sun(200.0, 45.0), sun(10.0, 90.0), sun(75.0, 1.0), Shine { kind: Kind::Drawing, ..sun(0.0, 1.0) }]
            {
                let light = view.light(&shine).unwrap();
                assert!((light.length() - 1.0).abs() < 1e-9);
                let (model, falls) = (view.model(parts), view.falls(parts, light));
                let lit = |p: DVec3| {
                    let [x, y, z, w] = times(&falls, times(&model, [p.x, p.y, p.z, 1.0]));
                    assert!((w - 1.0).abs() < 1e-3, "{at:?} {shine:?} {w}");
                    [x, y, z]
                };
                for p in [DVec3::new(10.0, 20.0, 0.0), DVec3::new(900.0, 700.0, 90.0), DVec3::new(350.0, 40.0, 1400.0)]
                {
                    let (a, b) = (lit(p), lit(p + light * 400.0));
                    assert!((0..2).all(|k| (a[k] - b[k]).abs() < 4e-3), "{at:?} {shine:?} {a:?} {b:?}");
                    assert!(b[2] < a[2] - 0.01 && a[2].abs() < 1.0, "{at:?} {shine:?} {a:?} {b:?}");
                }
            }
        }
    }
}

/// As a draughtsman has it: from the upper left, at 45° in a plan and in an elevation alike.
#[test]
fn a_drawings_light_comes_over_the_left_shoulder() {
    let drawing = Shine { kind: Kind::Drawing, ..Shine::default() };
    for at in [From::Side(Side::Top), From::Side(Side::Front)] {
        let (_, view) = standing(at);
        let light = view.light(&drawing).unwrap();
        let (from, to) = (view.screen(light * 100.0), view.screen(DVec3::ZERO));
        let [aside, down] = [to[0] - from[0], to[1] - from[1]];
        assert!(aside > 0.0 && (aside - down).abs() < 1e-6 * aside, "{at:?} {aside} {down}");
        assert!(light.z > 0.5, "from above");
    }
    let (_, view) = standing(From::Axonometric);
    assert_eq!(view.light(&Shine::default()), None);
}

/// The spots of the sky are spread evenly: a face that looks any way has the same share of them before it, each by how straight it looks at it, and one at
/// the foot of a high wall sees half of the sky.
#[test]
fn the_spots_of_the_sky_are_spread_evenly() {
    let all: Vec<DVec3> = (0..64).map(|k| spot(k, 64)).collect();
    assert!(all.iter().all(|d| (d.length() - 1.0).abs() < 1e-12));
    let sees = |face: DVec3, open: &dyn Fn(&DVec3) -> bool| {
        all.iter().filter(|d| open(d)).map(|d| face.dot(*d).max(0.0)).sum::<f64>() / 16.0
    };
    for turn in 0..12 {
        for height in [-90.0, -40.0, 0.0, 25.0, 60.0, 90.0] {
            let ((e, n), (flat, up)) = (way(f64::from(turn) * 30.0), way(height));
            let share = sees(DVec3::new(flat * e, flat * n, up), &|_| true);
            assert!((share - 1.0).abs() < 0.02, "a face {turn} x 30° round and {height}° up sees {share}");
        }
        let (e, n) = way(f64::from(turn) * 30.0 + 0.37); // no spot lies right on the wall
        let half = sees(DVec3::Z, &|d| d.x * e + d.y * n > 0.0);
        assert!((half - 0.5).abs() < 0.003, "with a wall {turn} x 30° round the ground sees {half}");
    }
}

fn way(deg: f64) -> (f64, f64) {
    ludwig_math::angle::direction(deg).map(|d| (d.x(), d.y())).unwrap()
}

/// The shade on the ground is made from straight above, in a square that holds it: twice as far out as the solids are high.
#[test]
fn the_ground_from_above_holds_the_solids_and_their_shade() {
    let (r, _) = standing(From::Side(Side::Top));
    let parts = r.solids.parts();
    let view = View::over(parts).unwrap();
    let clip = view.model(parts);
    let solids = parts.iter().map(|(_, made)| made.as_ref().unwrap());
    let corners: Vec<DVec3> = solids.flat_map(|made| made.seen().flat_map(move |s| stands(made, s))).collect();
    let high = corners.iter().map(|p| p.z).fold(0.0, f64::max);
    assert!(high > 1000.0);
    let mut widest = 0.0_f64;
    for p in corners {
        for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            let [x, y, _, w] = times(&clip, [p.x + dx * 2.0 * high, p.y + dy * 2.0 * high, 0.0, 1.0]);
            assert!((w - 1.0).abs() < 1e-6 && x.abs() <= 1.0 + 1e-6 && y.abs() <= 1.0 + 1e-6, "{x} {y} {w}");
            widest = widest.max(x.abs()).max(y.abs());
        }
    }
    assert!(widest > 0.999, "and no wider: {widest}");
    // x of the model goes to the right and y up, as many mm each way.
    let [right, up] = [[1.0, 0.0], [0.0, 1.0]].map(|[x, y]| {
        let [a, b] = [[0.0; 2], [x, y]].map(|[x, y]| times(&clip, [x, y, 0.0, 1.0]));
        [b[0] - a[0], b[1] - a[1]]
    });
    assert!(right[0] > 0.0 && right[1].abs() < 1e-9 && up[0].abs() < 1e-9 && (up[1] - right[0]).abs() < 1e-9);
}

/// For the shade that solids give each other while the picture moves, each spot of the sky sees all of them, whatever the screen shows.
#[test]
fn each_spot_of_the_sky_sees_the_whole_model() {
    let (r, _) = standing(From::Side(Side::Top));
    let parts = r.solids.parts();
    let solids = parts.iter().map(|(_, made)| made.as_ref().unwrap());
    let corners: Vec<DVec3> = solids.flat_map(|made| made.seen().flat_map(move |s| stands(made, s))).collect();
    for (k, (way, sees)) in View::skies(parts, 16).into_iter().enumerate() {
        assert!(way == spot(k as u32, 32) && way.z > 0.0);
        let mut widest = [0.0_f64; 2];
        for p in &corners {
            let [x, y, z, w] = times(&sees, [p.x, p.y, p.z, 1.0]);
            assert!(w == 1.0 && [x, y, z].iter().all(|n| n.abs() <= 1.0), "{k}: {x} {y} {z} {w}");
            widest = [widest[0].max(x.abs()), widest[1].max(y.abs())];
        }
        assert!(widest.iter().all(|n| *n > 0.95), "{k}: and fills its map: {widest:?}");
    }
}

/// Where the light has the model's zero and a way along it, in texels of its map, and how wide a texel is there.
fn texels(rig: &Rig, view: &View, light: DVec3) -> ([f64; 2], [f64; 2]) {
    let (model, falls) = (view.model(rig.solids.parts()), view.falls(rig.solids.parts(), light));
    let at = |p: DVec3| {
        let [x, y, _, w] = times(&falls, times(&model, [p.x, p.y, p.z, 1.0]));
        [x / w * MAP / 2.0, y / w * MAP / 2.0]
    };
    let (zero, along) = (at(DVec3::ZERO), at(DVec3::new(1000.0, 0.0, 0.0)));
    (zero, [along[0] - zero[0], along[1] - zero[1]])
}
/// Texels each way of the coarsest map of what a light sees.
const MAP: f64 = 1024.0;

#[test]
fn a_view_that_turns_and_shifts_leaves_the_lights_texels_where_they_are() {
    for at in [From::Axonometric, From::Perspective] {
        let (rig, mut view) = standing(at);
        let light = view.light(&sun(210.0, 40.0)).unwrap();
        let whole = texels(&rig, &view, light).1;
        // A parallel view near by sees less of the model; an eye that comes nearer still sees all of it.
        let parallel = matches!(at, From::Axonometric);
        for (near, finer) in [(1.0, false), (4.0, false), (8.0, parallel)] {
            view.zoom([400.0, 300.0], near);
            let mut widths = Vec::new();
            for step in 0..40 {
                view.turned(1.0, 0.0, rig.solids.parts());
                view.pan(1.3, -0.7);
                let (zero, way) = texels(&rig, &view, light);
                let times = [0, 1].map(|k| (way[k] / whole[k]).log2());
                assert!(
                    times.iter().all(|n| (n - n.round()).abs() < 1e-3),
                    "{at:?}, {near} nearer, step {step}: a texel is 2^{times:?} finer"
                );
                let off = zero.map(|n| (n - n.round()).abs());
                assert!(
                    off.iter().all(|n| *n < 0.02),
                    "{at:?}, {near} nearer, step {step}: the texels lie {off:?} off"
                );
                widths.push(times.map(f64::round));
            }
            assert!(!finer || widths.iter().all(|n| n[0].max(n[1]) > 0.0), "{at:?}: near by it is finer: {widths:?}");
            widths.dedup();
            assert!(widths.len() < 6, "{at:?}, {near} nearer: it seldom changes: {widths:?}");
        }
    }
}
