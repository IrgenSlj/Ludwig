//! Where sheet units sit in the world, how a sheet sits on a screen, and what a book stores of either.

use ludwig_book::edit::{Edit, EditError, History, Stamp, commit, undo};
use ludwig_book::frame::Frame;
use ludwig_book::model::{Anchor, Book, SheetId, SheetKind};
use ludwig_book::placed::{self, Seen};
use ludwig_book::section::{self, Shows};
use ludwig_book::view::{CSS_PX_PER_MM, Home, Viewport};
use ludwig_book::{Point2, Point3, Vec2, Vec3};

fn st(nonce: u32) -> Stamp {
    Stamp { nonce, at_ms: 1_797_000_000_000 + nonce as u64 }
}

fn near(a: Point2, b: Point2) -> bool {
    a.distance(b) < 1e-9
}

/// A section looking north: sheet x runs east (model x), sheet y runs up (model z), from a point on grid A/1.
fn section() -> Frame {
    Frame::Plane {
        origin: Point3::new(12_000.0, 4_500.0, 0.0),
        u: Vec3::new(1.0, 0.0, 0.0),
        v: Vec3::new(0.0, 0.0, 1.0),
    }
}

/// A camera at eye height looking along model +y, with a 60 degree vertical field (tan 30° ≈ 0.57735).
fn camera() -> Frame {
    Frame::Camera {
        eye: Point3::new(0.0, 0.0, 1_600.0),
        forward: Vec3::new(0.0, 1.0, 0.0),
        up: Vec3::new(0.0, 0.0, 1.0),
        half_height: 0.577_350_269_189_625_8,
        shift: 0.0,
    }
}

#[test]
fn a_view_plane_maps_model_mm_both_ways() {
    let f = section();
    let w = Point3::new(12_250.0, 4_500.0, 3_000.0);
    let p = f.from_world(w).unwrap();
    assert!(near(p, Point2::new(250.0, 3_000.0)));
    assert_eq!(f.to_world(p), Some(w));
    // A point behind the section plane lands where it is seen; the ray from the sheet looks north.
    assert!(near(f.from_world(Point3::new(12_250.0, 9_000.0, 3_000.0)).unwrap(), p));
    assert_eq!(f.ray(p).dir, Vec3::new(0.0, 1.0, 0.0));
    assert_eq!(f.world_per_unit(), Some(1.0));
}

#[test]
fn a_camera_maps_to_its_image_plane_and_has_no_scale() {
    let f = camera();
    assert!(near(f.from_world(Point3::new(0.0, 5_000.0, 1_600.0)).unwrap(), Point2::new(0.0, 0.0)));
    // At 2 m ahead, the top of the image is 2 m × tan 30° above the eye; right is +x.
    let top = Point3::new(0.0, 2_000.0, 1_600.0 + 2_000.0 * 0.577_350_269_189_625_8);
    assert!(near(f.from_world(top).unwrap(), Point2::new(0.0, 1.0)));
    assert!(f.from_world(Point3::new(500.0, 1_000.0, 1_600.0)).unwrap().x > 0.0);
    assert_eq!(f.from_world(Point3::new(0.0, -10.0, 1_600.0)), None, "behind the eye");
    // The ray through a sheet point passes through the model point that landed there.
    let w = Point3::new(700.0, 3_000.0, 900.0);
    let r = f.ray(f.from_world(w).unwrap());
    let d = w - r.from;
    assert!(d.cross(r.dir).length() < 1e-6);
    assert_eq!(f.world_per_unit(), None);
    assert_eq!(
        Anchor::View { view: "eye".into(), frame: f }.measure(Point2::new(0.0, 0.0), Point2::new(1.0, 0.0)),
        None
    );
}

#[test]
fn anchors_measure_in_real_mm_or_refuse() {
    let (a, b) = (Point2::new(0.0, 0.0), Point2::new(30.0, 40.0));
    assert_eq!(Anchor::Page { scale: Some(50.0) }.measure(a, b), Some(2_500.0));
    assert_eq!(Anchor::PAGE.measure(a, b), None);
    assert_eq!(Anchor::DrawingSheet { sheet: "A-101".into() }.measure(a, b), Some(50.0));
    assert_eq!(Anchor::View { view: "plan".into(), frame: Frame::plan(Point3::default()) }.measure(a, b), Some(50.0));
}

#[test]
fn screen_and_sheet_invert_with_a_turn() {
    let mut v = Viewport::new(Point2::new(1_000.0, 2_000.0), Point2::new(720.0, 450.0), 0.08);
    v.turn = Vec2::new(0.6, 0.8);
    for p in [Point2::new(1_000.0, 2_000.0), Point2::new(-3_500.0, 12.5), Point2::new(4_321.0, -987.0)] {
        assert!(near(v.to_sheet(v.to_screen(p)), p));
    }
    assert!(near(v.to_screen(v.centre), v.at));
    // Sheet y is up, screen y is down.
    let u = Viewport::new(Point2::default(), Point2::new(100.0, 100.0), 2.0);
    assert!(near(u.to_screen(Point2::new(0.0, 10.0)), Point2::new(100.0, 80.0)));
}

#[test]
fn zoom_holds_the_point_under_the_pointer_and_pan_follows_the_drag() {
    let v = Viewport::new(Point2::new(50.0, 50.0), Point2::new(400.0, 300.0), 3.0);
    let px = Point2::new(610.0, 95.0);
    let under = v.to_sheet(px);
    let z = v.zoom_about(px, 1.7);
    assert!(near(z.to_sheet(px), under));
    let p = Point2::new(80.0, 20.0);
    let moved = z.pan(Vec2::new(25.0, -40.0));
    assert!(near(moved.to_screen(p), z.to_screen(p) + Vec2::new(25.0, -40.0)));
}

#[test]
fn the_screen_shows_the_scale_it_is_set_to() {
    let plan = Anchor::View { view: "plan".into(), frame: Frame::plan(Point3::default()) };
    let v = Viewport::new(Point2::default(), Point2::new(500.0, 400.0), 1.0).at_scale(&plan, CSS_PX_PER_MM, 50.0);
    assert!((v.shown_scale(&plan, CSS_PX_PER_MM).unwrap() - 50.0).abs() < 1e-12);
    // 1 m of plan at 1:50 is 20 screen mm.
    let len = v.to_screen(Point2::new(1_000.0, 0.0)).distance(v.to_screen(Point2::default())) / CSS_PX_PER_MM;
    assert!((len - 20.0).abs() < 1e-9);
    // A calibrated screen with denser pixels shows the same 1:50 with more pixels per unit.
    let dense = 6.3;
    assert!((v.at_scale(&plan, dense, 50.0).shown_scale(&plan, dense).unwrap() - 50.0).abs() < 1e-12);
    // No scale where there is none.
    assert_eq!(v.shown_scale(&Anchor::PAGE, CSS_PX_PER_MM), None);
    assert_eq!(v.at_scale(&Anchor::PAGE, CSS_PX_PER_MM, 20.0), v);
}

#[test]
fn a_home_restores_the_same_composition_on_another_screen() {
    let laptop = 4.4;
    let wall = 2.1;
    let v = Viewport::new(Point2::new(300.0, 200.0), Point2::new(640.0, 400.0), 0.9);
    let home = v.home(laptop);
    let w = Viewport::from_home(&home, Point2::new(1920.0, 1080.0), wall);
    // A 1 m line is the same length in screen mm on both screens.
    let mm = |v: &Viewport, ppmm: f64| {
        v.to_screen(Point2::new(1_000.0, 0.0)).distance(v.to_screen(Point2::default())) / ppmm
    };
    assert!((mm(&v, laptop) - mm(&w, wall)).abs() < 1e-9);
    assert_eq!(w.centre, v.centre);
}

fn book_with(anchor: Anchor) -> Result<(Book, History), EditError> {
    let mut b = Book::new("Frame detail");
    let mut h = History::default();
    let add =
        Edit::AddSheet { id: SheetId("s".into()), name: "Over the section".into(), kind: SheetKind::Trace, anchor };
    commit(&mut b, &mut h, vec![add], st(1))?;
    Ok((b, h))
}

/// The middle of a shifted picture lies over the point straight ahead: rays and points agree there, and a file without one is as before.
#[test]
fn a_shifted_camera_sees_the_same_ray_and_point() {
    let Frame::Camera { eye, forward, up, half_height, .. } = camera() else { unreachable!() };
    let shifted = Frame::Camera { eye, forward, up, half_height, shift: 0.75 };
    let w = Point3::new(400.0, 5_000.0, 6_000.0);
    let (p, was) = (shifted.from_world(w).unwrap(), camera().from_world(w).unwrap());
    assert!(near(p, Point2::new(was.x, was.y - 0.75)), "{p:?} {was:?}");
    let ray = shifted.ray(p);
    let to = w - eye;
    assert!((ray.dir - to * (1.0 / to.length())).length() < 1e-12, "{ray:?}");
    let endless = Frame::Camera { eye, forward, up, half_height, shift: f64::NAN };
    assert!(endless.check().is_err() && shifted.check().is_ok());
    let (b, _) = book_with(Anchor::View { view: "street".into(), frame: shifted }).unwrap();
    assert!(b.to_json().contains(r#""shift":0.75"#));
    assert_eq!(Book::from_json(&b.to_json()).unwrap(), b);
    let (b, _) = book_with(Anchor::View { view: "street".into(), frame: camera() }).unwrap();
    assert!(!b.to_json().contains("shift"));
}

#[test]
fn a_bad_frame_or_scale_is_refused() {
    let skew = Frame::Plane { origin: Point3::ORIGIN, u: Vec3::new(1.0, 0.0, 0.0), v: Vec3::new(0.1, 1.0, 0.0) };
    assert!(matches!(book_with(Anchor::View { view: "x".into(), frame: skew }), Err(EditError::Invalid(_))));
    let flat = Frame::Camera {
        eye: Point3::ORIGIN,
        forward: Vec3::new(0.0, 1.0, 0.0),
        up: Vec3::new(0.0, 0.0, 1.0),
        half_height: 0.0,
        shift: 0.0,
    };
    assert!(matches!(book_with(Anchor::View { view: "x".into(), frame: flat }), Err(EditError::Invalid(_))));
    assert!(matches!(book_with(Anchor::Page { scale: Some(-1.0) }), Err(EditError::Invalid(_))));
}

#[test]
fn frame_and_home_are_stored_and_undone() {
    let (mut b, mut h) = book_with(Anchor::View { view: "section-aa".into(), frame: section() }).unwrap();
    let home = Viewport::new(Point2::new(250.0, 1_500.0), Point2::new(600.0, 400.0), 0.15).home(CSS_PX_PER_MM);
    commit(&mut b, &mut h, vec![Edit::SetHome { sheet: SheetId("s".into()), home: Some(home) }], st(2)).unwrap();
    let text = b.to_json();
    assert!(text.contains(r#""anchor":{"on":"view","view":"section-aa","frame":{"kind":"plane""#));
    let back = Book::from_json(&text).unwrap();
    assert_eq!(back, b);
    assert_eq!(back.sheets[0].head.home, Some(home));
    assert!(undo(&mut b, &mut h, st(3)));
    assert_eq!(b.sheets[0].head.home, None);
    let bad = Home { centre: Point2::default(), mm_per_unit: 0.0, turn: Vec2::new(1.0, 0.0) };
    let refused = commit(&mut b, &mut h, vec![Edit::SetHome { sheet: SheetId("s".into()), home: Some(bad) }], st(4));
    assert!(matches!(refused, Err(EditError::Invalid(_))));
}

#[test]
fn a_page_without_a_scale_reads_as_before() {
    let b = Book::from_json(
        r#"{"format":"ludwig.sketch/1","project":"p","sheets":[{"head":{"meta":{"id":"s","version":1,"nonce":1,
        "order":"V","at_ms":0},"name":"n","kind":"paper","anchor":{"on":"page"}},"items":[]}]}"#,
    )
    .unwrap();
    assert_eq!(b.sheets[0].head.anchor, Anchor::PAGE);
}

#[test]
fn a_sheet_is_told_as_the_view_it_is() {
    let on = |id: &str, kind, anchor| Edit::AddSheet { id: SheetId(id.into()), name: id.into(), kind, anchor };
    let view = |frame| Anchor::View { view: "plan".into(), frame };
    let first = Frame::plan(Point3::new(0.0, 0.0, 3_000.0));
    // The same plane from below, as a ceiling is drawn, and one that leans.
    let below = Frame::Plane { origin: Point3::ORIGIN, u: Vec3::new(1.0, 0.0, 0.0), v: Vec3::new(0.0, -1.0, 0.0) };
    let leans = Frame::Plane { origin: Point3::ORIGIN, u: Vec3::new(1.0, 0.0, 0.0), v: Vec3::new(0.0, 0.6, 0.8) };
    let paper = SheetKind::Paper;
    let cut = section::anchor(&SheetId("cut".into()), section());
    let shows = Shows { seen: Seen::Section, beyond: false, hidden: false };
    let edits = vec![
        on("first floor", paper, view(first)),
        on("ceiling", paper, view(below)),
        Edit::AddView { id: SheetId("cut".into()), name: "cut".into(), frame: section(), shows },
        on("north", paper, view(section())),
        on("roof", paper, view(leans)),
        on("page", paper, Anchor::PAGE),
        on("eye", paper, view(camera())),
        on("window", paper, placed::block_anchor(&SheetId("window".into()), first)),
        on("over the plan", SheetKind::Trace, view(first)),
        on("over the cut", SheetKind::Trace, cut),
    ];
    let mut b = Book::new("Views");
    commit(&mut b, &mut History::default(), edits, st(1)).unwrap();
    let seen: Vec<_> = b.sheets.iter().filter_map(|s| Some((s.head.name.as_str(), placed::seen_as(s)?))).collect();
    let (plan, cut, drawn) = (Seen::Plan, Seen::Section, Seen::Elevation);
    let all = [("first floor", plan), ("ceiling", plan), ("cut", cut), ("north", drawn), ("roof", drawn)];
    assert_eq!(seen, all, "no page, camera, block or trace is one of the views");
}

#[test]
fn only_a_view_of_the_solids_has_its_switches() {
    let (cut, plain) = (SheetId("cut".into()), SheetId("plain".into()));
    let shows = Shows { seen: Seen::Section, beyond: false, hidden: false };
    let anchor = Anchor::View { view: "plan".into(), frame: section() };
    let (mut b, mut h) = (Book::new("Views"), History::default());
    let edits = vec![
        Edit::AddView { id: cut.clone(), name: "cut".into(), frame: section(), shows },
        Edit::AddSheet { id: plain.clone(), name: "plain".into(), kind: SheetKind::Paper, anchor },
    ];
    commit(&mut b, &mut h, edits, st(1)).unwrap();
    let switch = |sheet: &SheetId| vec![Edit::SetShows { sheet: sheet.clone(), beyond: true, hidden: true }];
    commit(&mut b, &mut h, switch(&cut), st(2)).unwrap();
    let now = Shows { beyond: true, hidden: true, ..shows };
    assert_eq!(b.sheet(&cut).unwrap().head.shows, Some(now), "what it is called stays");
    assert!(commit(&mut b, &mut h, switch(&plain), st(3)).is_err());
    assert_eq!(b.sheet(&plain).unwrap().head.shows, None);
}

/// Before views were one record, the name of the anchor said what an engine draws on the sheet: a section its cut alone, an
/// elevation the lines hidden in it too.
#[test]
fn a_view_of_an_older_file_shows_what_a_new_one_does() {
    let sheet = |id: &str, view: &str| {
        format!(
            r#"{{"head":{{"meta":{{"id":"{id}","version":1,"nonce":1,"order":"V","at_ms":0}},"name":"{id}","kind":"paper",
            "anchor":{{"on":"view","view":"{view}","frame":{{"kind":"plane","origin":[0,0,0],"u":[1,0,0],"v":[0,0,1]}}}}}},
            "items":[]}}"#
        )
    };
    let all = [
        sheet("a", "section:a"),
        sheet("b", "elevation:b"),
        sheet("c", "floor:c"),
        sheet("d", "north"),
        sheet("over b", "elevation:b"),
    ];
    let text = format!(r#"{{"format":"ludwig.sketch/1","project":"p","sheets":[{}]}}"#, all.join(","));
    let read = Book::from_json(&text).unwrap();
    let shows = |seen, beyond, hidden| Some(Shows { seen, beyond, hidden });
    let want = [
        shows(Seen::Section, true, false),
        shows(Seen::Elevation, true, false),
        shows(Seen::Plan, true, false),
        None,
        None,
    ];
    assert_eq!(read.sheets.iter().map(|s| s.head.shows).collect::<Vec<_>>(), want);
    let on = |i: usize| &read.sheets[i].head.anchor;
    assert!(on(1).lies_with(on(4)), "what was laid over it still is");
    assert!(!on(0).lies_with(on(1)) && !on(1).lies_with(on(3)), "each view is a space of its own");
    assert_eq!(Book::from_json(&read.to_json()).unwrap(), read, "it is written as it is read");
}

/// A face that is flat but for the rounding of a turn opens along world X, from above and from below.
#[test]
fn a_flat_face_off_by_rounding_opens_along_world_x() {
    use ludwig_math::curve::Plane;
    use ludwig_math::vec::Dir3;
    for off in [0.0, 6.1e-17, -6.1e-17, 1e-12] {
        for (x, y) in [(off, 0.0), (0.0, off), (off, -off)] {
            for z in [1.0, -1.0] {
                let n = Dir3::new(Vec3::new(x, y, z)).unwrap();
                let frame = Frame::upright(Plane::new(Point3::ORIGIN, n));
                frame.check().unwrap();
                let Frame::Plane { u, v, .. } = frame else { panic!("a face is no camera") };
                assert!((u - Vec3::new(1.0, 0.0, 0.0)).length() < 1e-9, "{x} {y} {z}: {u:?}");
                assert!((u.cross(v) - n.vec()).length() < 1e-9, "seen from outside");
            }
        }
    }
    let wall = Frame::upright(Plane::new(Point3::ORIGIN, Dir3::X));
    assert_eq!(wall, Frame::Plane { origin: Point3::ORIGIN, u: Vec3::new(0.0, 1.0, 0.0), v: Vec3::new(0.0, 0.0, 1.0) });
}

/// A plane that lies as the drawing's own only takes it along its normal: the axes stay, and the height is the one that was said.
#[test]
fn a_drawing_steps_to_a_plane_that_is_parallel() {
    let seen = |u: [f64; 3], v: [f64; 3], origin: [f64; 3]| Frame::Plane {
        origin: Point3::new(origin[0], origin[1], origin[2]),
        u: Vec3::new(u[0], u[1], u[2]),
        v: Vec3::new(v[0], v[1], v[2]),
    };
    let (x, y, z) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
    let plan = seen(x, y, [10.0, 20.0, 0.3]);
    let up = seen(x, y, [10.0, 20.0, 2800.1]);
    assert_eq!(plan.stepped_to(&seen(x, y, [7.0, 8.0, 2800.1])), Some(up));
    // The underside of a slab, and a face that is level but for the rounding of a turn.
    assert_eq!(plan.stepped_to(&seen(y, x, [7.0, 8.0, 2800.1])), Some(up));
    assert_eq!(plan.stepped_to(&seen([1.0, 0.0, 1e-12], y, [7.0, 8.0, 2800.1])), Some(up));
    assert_eq!(plan.stepped_to(&seen(x, z, [7.0, 8.0, 9.0])), None);
    assert_eq!(plan.stepped_to(&seen([1.0, 0.0, 1e-6], y, [7.0, 8.0, 9.0])), None);
    // On a slant it goes square to itself.
    let slant = seen([0.6, 0.8, 0.0], z, [0.0, 0.0, 0.0]);
    let Some(Frame::Plane { origin, .. }) = slant.stepped_to(&seen([0.6, 0.8, 0.0], z, [100.0, 0.0, 50.0])) else {
        panic!("it is parallel")
    };
    assert!(origin.distance(Point3::new(64.0, -48.0, 0.0)) < 1e-9, "{origin:?}");
}

/// The cross at 0,0,0 (V417) stands where the model has it, however far off the drawing begins, with the two axes seen there.
#[test]
fn a_drawing_has_the_models_zero_and_the_two_axes_seen_there() {
    let zero = |frame: Frame| frame.zero().expect("a plane has one");
    let (x, y) = (Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0));
    let plan = Frame::plan(Point3::new(5_000.0, -200.0, 3_000.0));
    assert_eq!(zero(plan), (Point2::new(-5_000.0, 200.0), [(0, x), (1, y)]));
    assert_eq!(zero(section()), (Point2::new(-12_000.0, 0.0), [(0, x), (2, y)]));
    // From the other side x runs to the left; from the east y is seen, and no x.
    let from = |u| Frame::Plane { origin: Point3::new(0.0, 0.0, 900.0), u, v: Vec3::new(0.0, 0.0, 1.0) };
    assert_eq!(zero(from(Vec3::new(-1.0, 0.0, 0.0))), (Point2::new(0.0, -900.0), [(0, x * -1.0), (2, y)]));
    assert_eq!(zero(from(Vec3::new(0.0, 1.0, 0.0))).1, [(1, x), (2, y)]);
    // Aslant the one of x and y that is seen longer counts, and is as long as the upright.
    assert_eq!(zero(from(Vec3::new(0.6, 0.8, 0.0))).1, [(1, x), (2, y)]);
    assert_eq!(camera().zero(), None);
}
