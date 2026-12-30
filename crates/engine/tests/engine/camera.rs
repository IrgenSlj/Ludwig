//! A view as a camera (4.3): its lens, a picture of its own format, and upright lines that stay upright.

use crate::linked::Rig;
use ludwig_book::Point3;
use ludwig_book::eye::{LENS, Stand};
use ludwig_engine::trip::Trip;
use ludwig_engine::view::{From, View};
use ludwig_geometry::DVec3;

const SIZE: [f64; 2] = [800.0, 600.0];

/// At the ground's zero, an eye round to the south that looks this much down on it, 3 m from top to bottom.
fn stand(tilt: f64, lens: f64, upright: bool, format: Option<[f64; 2]>) -> Stand {
    let usual = Stand::new(Point3::default(), [-90.0, tilt], 3000.0, true);
    Stand { lens, upright, format, ..usual }
}

fn from(at: &Stand) -> View {
    let mut view = View::new(SIZE[0], SIZE[1]);
    view.look_from(at);
    view
}

fn eye(view: &View) -> DVec3 {
    let sight = view.sight([123.0, 45.0]);
    sight.through + sight.eye * sight.away.unwrap()
}

fn near(a: [f64; 2], b: [f64; 2], by: f64) -> bool {
    (a[0] - b[0]).abs() <= by && (a[1] - b[1]).abs() <= by
}

/// All ways to look that differ in what a camera adds.
fn cameras() -> Vec<Stand> {
    let mut all = Vec::new();
    for tilt in [-40.0, -5.0, 0.0, 25.0, 60.0] {
        for lens in [14.0, 24.0, LENS, 85.0] {
            for upright in [false, true] {
                all.extend([None, Some([3.0, 2.0]), Some([4.0, 5.0])].map(|format| stand(tilt, lens, upright, format)));
            }
        }
    }
    all
}

/// Before a picture 24 mm high and 36 mm wide, what is d away and shows from edge to edge is d · 24 / lens high and d · 36 / lens wide.
#[test]
fn a_lens_shows_what_the_formula_says() {
    for lens in [14.0, 24.0, 50.0, 200.0] {
        let view = from(&stand(0.0, lens, false, Some([36.0, 24.0])));
        let away = 3000.0 * lens / 24.0;
        assert!((eye(&view) - DVec3::new(0.0, -away, 0.0)).length() < 1e-6, "{lens}: {}", eye(&view));
        // As wide as the window, and lower than it.
        let [wide, tall] = view.picture();
        assert!(near([wide, tall], [800.0, 1600.0 / 3.0], 1e-9), "{wide} {tall}");
        for far in [0.5 * away, away, 7.0 * away] {
            let (x, z) = (far * 18.0 / lens, far * 12.0 / lens);
            let corner = view.screen(DVec3::new(x, far - away, z));
            assert!(near(corner, [800.0, 300.0 - tall / 2.0], 1e-6), "{lens} at {far}: {corner:?}");
        }
    }
}

/// Looking up or down, an upright line is upright on the screen, and a level one across the look is level; without it they run together.
#[test]
fn upright_lines_stay_upright_and_what_is_looked_at_stays_in_the_middle() {
    for tilt in [-60.0, -20.0, 10.0, 45.0] {
        let (view, leaning) = (from(&stand(tilt, 24.0, true, None)), from(&stand(tilt, 24.0, false, None)));
        assert!(near(view.screen(DVec3::ZERO), [400.0, 300.0], 1e-9));
        for x in [-900.0, 300.0, 1100.0] {
            let line = |view: &View| [-700.0, 800.0].map(|z| view.screen(DVec3::new(x, 0.0, z)));
            let [low, high] = line(&view);
            assert!((low[0] - high[0]).abs() < 1e-9 && low[1] > high[1], "{tilt} {x}: {low:?} {high:?}");
            let [low, high] = line(&leaning);
            assert!((low[0] - high[0]).abs() > 5.0, "{tilt} {x}: {low:?} {high:?}");
        }
        // A wall square to the look has its true shape: 1 m is 200 px both ways, wherever it is on it.
        for (x, z) in [(0.0, 0.0), (900.0, 700.0), (-800.0, -400.0)] {
            let at = view.screen(DVec3::new(x, 0.0, z));
            assert!(near(at, [400.0 + x / 5.0, 300.0 - z / 5.0], 1e-9), "{tilt}: {at:?}");
        }
    }
}

/// The eye stays where it is and looks at the same point; only the picture changes.
#[test]
fn another_lens_or_upright_lines_leave_the_eye_where_it_stands() {
    for at in cameras() {
        let was = from(&at);
        let mut view = was;
        view.look_with(35.0);
        assert!((eye(&view) - eye(&was)).length() < 1e-6, "{at:?}");
        view.look_with(at.lens);
        assert!((view.kept().height - at.height).abs() < 1e-9, "{at:?}: there and back");
        view.stand_up(!at.upright);
        assert!((eye(&view) - eye(&was)).length() < 1e-6, "{at:?}");
        assert!(near(view.screen(DVec3::ZERO), [400.0, 300.0], 1e-9));
        view.crop(None);
        assert!((eye(&view) - eye(&was)).length() < 1e-6, "{at:?}");
        assert!((view.kept().height - from(&Stand { upright: !at.upright, ..view.kept() }).kept().height).abs() < 1e-9);
    }
    // No lens is as short as that.
    let mut view = from(&stand(10.0, 24.0, false, None));
    view.look_with(2.0);
    assert_eq!(view.kept().lens, 24.0);
    // Looking steeper than upright lines can bear, it comes down.
    let mut view = from(&stand(85.0, 24.0, false, None));
    view.stand_up(true);
    assert_eq!((view.kept().tilt, view.kept().fault()), (60.0, None));
    // A parallel view has no lens: with one it is in perspective, and at its middle as much is seen.
    let mut view = View::new(SIZE[0], SIZE[1]);
    let before = view.kept();
    view.look_with(50.0);
    assert_eq!(view.kept(), Stand { perspective: true, lens: 50.0, ..before });
}

#[test]
fn whatever_the_camera_what_is_painted_is_what_is_picked() {
    let r = Rig::new();
    let parts = r.solids.parts();
    for at in cameras() {
        let mut view = from(&at);
        view.fit(parts);
        let looks = view.looks(parts);
        let mut met = 0;
        for x in (10..800).step_by(37) {
            for y in (10..600).step_by(37) {
                let on = [f64::from(x), f64::from(y)];
                let Some(pick) = view.pick(parts, on) else { continue };
                met += 1;
                assert!(near(view.screen(pick.at), on, 1e-6), "{at:?} {on:?} {pick:?}");
                let place = r.part(&pick.part.0).at(pick.place).unwrap();
                let own = place.basis().transpose() * (pick.at - place.origin());
                let look = &looks[0][pick.place.0 as usize];
                let v = [own.x, own.y, own.z, 1.0];
                let [x, y, z, w] =
                    std::array::from_fn(|row| (0..4).map(|c| f64::from(look.clip[c * 4 + row]) * v[c]).sum::<f64>());
                let shown = [(x / w + 1.0) / 2.0 * SIZE[0], (1.0 - y / w) / 2.0 * SIZE[1]];
                assert!(near(shown, on, 0.01), "{at:?} {on:?} {shown:?}");
                assert!(w > 0.0 && (z / w).abs() <= 1.0, "{at:?}: within the depth that is painted");
            }
        }
        assert!(met > 3 || at.tilt.abs() < 6.0, "{at:?}: the frames are on the screen: {met}");
    }
}

/// Fitted, all of the solids are in the picture, and it is full one way.
#[test]
fn a_fit_fills_the_picture_not_the_screen_round_it() {
    let r = Rig::new();
    let parts = r.solids.parts();
    for at in cameras() {
        let mut view = from(&at);
        view.fit(parts);
        let [wide, tall] = view.picture();
        let mut most = 0.0_f64;
        for (_, placed) in parts {
            for seen in placed.as_ref().unwrap().seen() {
                for p in ludwig_engine::view::stands(placed.as_ref().unwrap(), seen) {
                    let [x, y] = view.screen(p);
                    most = most.max((x - 400.0).abs() * 2.0 / wide).max((y - 300.0).abs() * 2.0 / tall);
                }
            }
        }
        // The middle of their box lies in the middle of the picture, so with perspective one side of them has the edge. An eye that
        // looks level stands at a person's height.
        assert!((most - 0.86).abs() < 1e-6, "{at:?}: {most}");
    }
}

#[test]
fn a_drag_turns_about_the_solids_and_no_steeper_than_upright_lines_bear() {
    let r = Rig::new();
    let parts = r.solids.parts();
    let middle = DVec3::new(1950.0, 1600.0, 45.0);
    for upright in [false, true] {
        let mut view = from(&stand(20.0, 24.0, upright, None));
        view.fit(parts);
        view.zoom([400.0, 300.0], 0.4);
        view.pan(60.0, -40.0);
        let before = view.screen(middle);
        for (dx, dy) in [(80.0, 30.0), (-300.0, -60.0), (0.0, 90.0)] {
            view.orbit(dx, dy, parts);
            assert!(near(view.screen(middle), before, 1e-6), "{upright}: {:?} {before:?}", view.screen(middle));
        }
        view.orbit(0.0, 4000.0, parts);
        assert_eq!(view.kept().tilt, if upright { 60.0 } else { 90.0 });
        assert_eq!(view.kept().fault(), None);
    }
}

/// A sketch laid over such a view lies on the same picture, and the view comes back from it.
#[test]
fn a_sheet_over_a_camera_has_its_lens_and_its_shift() {
    let r = Rig::new();
    let p = DVec3::new(700.0, 900.0, 90.0);
    for at in cameras() {
        let mut view = from(&at);
        view.fit(r.solids.parts());
        let (frame, half) = view.frame();
        frame.check().unwrap();
        // The sheet's own place of a point is the one it has on the screen.
        let on = frame.from_world(Point3::new(p.x, p.y, p.z)).unwrap();
        let shown = [400.0 + on.x * 300.0 / half, 300.0 - on.y * 300.0 / half];
        assert!(near(shown, view.screen(p), 1e-6), "{at:?}: {shown:?} {:?}", view.screen(p));
        for size in [SIZE, [1000.0, 750.0]] {
            let mut other = View::new(size[0], size[1]);
            assert!(other.look_through(&frame, half, r.solids.parts()), "{at:?}");
            let there = other.screen(p).map(|n| n * SIZE[0] / size[0]);
            assert!(near(there, view.screen(p), 1e-5), "{at:?}: {there:?}");
            assert!(at.tilt.abs() < 1e-9 || other.kept().upright == at.upright, "{at:?}");
        }
        // Into the view it was laid on it comes back with its lens and format.
        let mut same = view;
        assert!(same.look_through(&frame, half, r.solids.parts()));
        let (now, was) = (same.kept(), view.kept());
        assert!((now.lens - was.lens).abs() < 1e-9 && now.format == was.format && now.upright == was.upright, "{at:?}");
    }
}

#[test]
fn a_picture_of_its_own_format_shows_the_same_in_any_window() {
    let p = DVec3::new(500.0, 300.0, 400.0);
    for at in cameras().into_iter().filter(|s| s.format.is_some()) {
        let mut view = from(&at);
        let share = |view: &View, size: [f64; 2]| {
            let ([x, y], [wide, tall]) = (view.screen(p), view.picture());
            [(x - size[0] / 2.0) / wide, (y - size[1] / 2.0) / tall]
        };
        let before = share(&view, SIZE);
        for size in [[1000.0, 300.0], [200.0, 900.0]] {
            view.resize(size[0], size[1]);
            assert!(near(share(&view, size), before, 1e-9), "{at:?} {size:?}");
            let [wide, tall] = view.picture();
            assert!(
                wide <= size[0] + 1e-9 && tall <= size[1] + 1e-9 && (wide > size[0] - 1e-9 || tall > size[1] - 1e-9)
            );
        }
    }
}

/// On the way from one camera to another nothing jumps: neither where it starts and ends nor between.
#[test]
fn from_one_camera_to_another_the_picture_goes_evenly() {
    let p = DVec3::new(500.0, 300.0, 400.0);
    let all = [
        stand(30.0, 24.0, false, None),
        stand(-20.0, 85.0, true, Some([3.0, 2.0])),
        stand(50.0, 14.0, true, Some([1.0, 2.0])),
        stand(0.0, LENS, false, None),
    ];
    for from in all {
        for to in all {
            let trip = Trip::To { from, to };
            let mut view = View::new(SIZE[0], SIZE[1]);
            trip.at(&mut view, 0.0, true);
            let (mut last, way) = (view.screen(p), 1.0 / 2000.0);
            for i in 1..=2000 {
                trip.at(&mut view, f64::from(i) * way, true);
                let now = view.screen(p);
                assert!(near(now, last, 6.0), "{from:?} {to:?} {i}: {last:?} {now:?}");
                last = now;
            }
            assert_eq!(view.kept().format, to.format);
        }
    }
}

/// The six places always look alike, whatever camera was looked through before.
#[test]
fn a_place_to_look_from_has_the_usual_lens() {
    let r = Rig::new();
    let mut view = from(&stand(30.0, 85.0, true, Some([3.0, 2.0])));
    view.stand(From::Perspective, r.solids.parts());
    let mut fresh = View::new(SIZE[0], SIZE[1]);
    fresh.stand(From::Perspective, r.solids.parts());
    assert_eq!(view, fresh);
}
