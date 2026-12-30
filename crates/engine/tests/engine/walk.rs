//! Walks (4.5, CAM4): along a drawn line at one speed, softly at both ends, looking ahead; through kept views; and what stands in
//! the way is told.

use crate::linked::{Rig, add, iid, p, pid, polyline, rectangle, sid};
use ludwig_book::Point3;
use ludwig_book::edit::Edit;
use ludwig_book::eye::{EyeDef, EyeId, Stand};
use ludwig_book::frame::Frame;
use ludwig_book::model::{Definition, How};
use ludwig_book::walk::{Rail, Walk};
use ludwig_engine::trip::Trip;
use ludwig_engine::view::View;
use ludwig_engine::walk::Way;
use ludwig_geometry::DVec3;

fn eid(id: &str) -> EyeId {
    EyeId(id.into())
}

fn stand(middle: [f64; 3], turn: f64) -> Stand {
    Stand::new(Point3::new(middle[0], middle[1], middle[2]), [turn, 0.0], 4000.0, true)
}

fn walk(name: &str, walk: Walk) -> EyeDef {
    EyeDef { walk: Some(walk), ..EyeDef::new(name, stand([0.0; 3], 0.0)) }
}

fn along(line: &str) -> Walk {
    Walk::along(sid("plan"), iid(line))
}

/// Where the eye is and which way it looks, degrees from +x.
fn at(way: &Way, gone: f64, even: bool) -> (DVec3, f64) {
    let mut view = View::new(800.0, 600.0);
    Trip::Walk(way.clone()).at(&mut view, gone, even);
    let Frame::Camera { eye, .. } = view.frame().0 else { panic!("a walk is seen in perspective") };
    (DVec3::new(eye.x, eye.y, eye.z), (view.kept().turn + 180.0).rem_euclid(360.0))
}

fn near(a: DVec3, b: [f64; 3]) -> bool {
    a.distance(DVec3::from(b)) < 1e-6
}

/// Ten metres to the right, then ten up the plan.
fn corner() -> Rig {
    let mut r = Rig::new();
    r.edit(vec![add("way", polyline(&[p(0.0, -5000.0), p(10_000.0, -5000.0), p(10_000.0, 5000.0)]))]);
    r
}

#[test]
fn a_walk_goes_along_a_line_at_one_speed_and_softly_at_both_ends() {
    let r = corner();
    let way = Way::of(&r.book, &walk("In", along("way"))).unwrap();
    assert!((way.seconds() - (20.0 / 1.4 + 1.0)).abs() < 1e-9, "20 m at 1.4 m a second, and a second for both ends");
    let (from, ahead) = at(&way, 0.0, false);
    assert!(near(from, [0.0, -5000.0, 1600.0]) && ahead < 1e-9, "{from} {ahead}");
    let (to, ahead) = at(&way, 1.0, false);
    assert!(near(to, [10_000.0, 5000.0, 1600.0]) && (ahead - 90.0).abs() < 1e-9, "{to} {ahead}");
    // Half a second is the same way anywhere but at the ends, where it is a quarter of that, or an eighth.
    let half = 0.5 / way.seconds();
    let gone = |t: f64| at(&way, t + half, false).0.distance(at(&way, t, false).0);
    assert!((gone(0.0) - 175.0).abs() < 0.01, "{}", gone(0.0));
    assert!([0.1, 0.2, 0.3, 0.7, 0.9].iter().all(|t| (gone(*t) - 700.0).abs() < 0.01));
    assert!((gone(1.0 - half) - 175.0).abs() < 0.01, "{}", gone(1.0 - half));
    // It turns at the corner, half of it done there, and never faster than a head does.
    let (there, ahead) = at(&way, 0.5, true);
    assert!(near(there, [10_000.0, -5000.0, 1600.0]) && (ahead - 45.0).abs() < 1e-6, "{there} {ahead}");
    let looks: Vec<f64> = (0..=1000).map(|i| at(&way, f64::from(i) / 1000.0, true).1).collect();
    let most = looks.windows(2).map(|w| (w[1] - w[0] + 180.0).rem_euclid(360.0) - 180.0).fold(0.0, f64::max);
    assert!((most / 20.0 * 1400.0 - 31.5).abs() < 0.1, "degrees a second: {}", most / 20.0 * 1400.0);
}

#[test]
fn the_walk_follows_its_line_and_goes_when_that_does() {
    let mut r = corner();
    let mut def = walk("In", along("way"));
    r.edit(vec![Edit::AddEye { id: eid("in"), def: def.clone() }]);
    r.edit(vec![Edit::Delete { sheet: sid("plan"), id: iid("way") }]);
    assert_eq!(Way::of(&r.book, &def), None, "the line is gone");
    // By a curve, from its end, faster and lower.
    r.edit(vec![add(
        "bend",
        ludwig_plane::path::Path::new(
            p(0.0, 0.0),
            &[ludwig_plane::path::Span::Arc { center: p(0.0, 5000.0), to: p(5000.0, 5000.0), ccw: true }],
            ludwig_math::tol::Tol::RESOLUTION,
        )
        .unwrap(),
    )]);
    let by = Rail::Line { on: sid("plan"), line: iid("bend"), eye: 1200.0, back: true };
    def.walk = Some(Walk { by, pace: 2.8 });
    let way = Way::of(&r.book, &def).unwrap();
    let long = 5.0 * std::f64::consts::FRAC_PI_2;
    assert!((way.seconds() - (long / 2.8 + 1.0)).abs() < 1e-3, "{}", way.seconds());
    let (from, ahead) = at(&way, 0.0, false);
    assert!(near(from, [5000.0, 5000.0, 1200.0]) && (225.0..=270.0).contains(&ahead), "{from} {ahead}");
    assert!(near(at(&way, 1.0, false).0, [0.0, 0.0, 1200.0]));
    let half = at(&way, 0.5, false);
    assert!((half.1 - 225.0).abs() < 0.5 && (half.0.distance(DVec3::new(0.0, 5000.0, 1200.0)) - 5000.0).abs() < 1.0);
}

#[test]
fn a_walk_through_views_stands_where_each_does() {
    let mut r = Rig::new();
    let views =
        [stand([0.0, 0.0, 1600.0], 180.0), stand([6000.0, 0.0, 1600.0], 190.0), stand([9000.0, 6000.0, 4600.0], 350.0)];
    let kept = |(i, s): (usize, &Stand)| Edit::AddEye { id: eid(&i.to_string()), def: EyeDef::new(i.to_string(), *s) };
    r.edit(views.iter().enumerate().map(kept).collect());
    let def = walk("Round", Walk::through(vec![eid("0"), eid("1"), eid("2")]));
    let way = Way::of(&r.book, &def).unwrap();
    let eye = |s: &Stand| {
        let mut view = View::new(800.0, 600.0);
        view.look_from(s);
        let Frame::Camera { eye, .. } = view.frame().0 else { panic!() };
        DVec3::new(eye.x, eye.y, eye.z)
    };
    let [a, b, c] = views.map(|s| eye(&s));
    let (from, to) = (at(&way, 0.0, false), at(&way, 1.0, false));
    assert!(
        from.0.distance(a) < 1e-6 && from.1 < 1e-9 && to.0.distance(c) < 1e-6 && (to.1 - 170.0).abs() < 1e-6,
        "{from:?} {to:?}"
    );
    let all: Vec<(DVec3, f64)> = (0..=2000).map(|i| at(&way, f64::from(i) / 2000.0, true)).collect();
    let by = all.iter().min_by(|x, y| x.0.distance(b).total_cmp(&y.0.distance(b))).unwrap();
    assert!(by.0.distance(b) < 10.0 && (by.1 - 10.0).abs() < 0.5, "{by:?} by {b}");
    // From 10 to 170 degrees the nearer way, over 90, and never back.
    assert!(all.windows(2).all(|w| w[1].1 >= w[0].1 - 1.0), "it looks round one way");

    // On the spot it takes its time to turn: 90 degrees at 20 a second.
    let mut turned = views[0];
    turned.turn = 270.0;
    turned.middle = Point3::new(a.x, a.y + (views[0].middle.x - a.x), 1600.0);
    r.edit(vec![Edit::AddEye { id: eid("t"), def: EyeDef::new("Turned", turned) }]);
    let way = Way::of(&r.book, &walk("Look", Walk::through(vec![eid("0"), eid("t")]))).unwrap();
    assert!((way.seconds() - 5.5).abs() < 0.01, "{}", way.seconds());
    // One of the two is gone: there is no way.
    r.edit(vec![Edit::DeleteEye { id: eid("t") }]);
    assert_eq!(Way::of(&r.book, &walk("Look", Walk::through(vec![eid("0"), eid("t")]))), None);
}

#[test]
fn a_walk_says_what_it_goes_through() {
    let mut r = corner();
    let wall = |name: &str, outline: &str, high: f64| Definition {
        name: name.into(),
        outline: iid(outline),
        holes: vec![],
        how: How::Depth(high),
        places: vec![Frame::plan(Point3::new(0.0, 0.0, 0.0))].into(),
        ..crate::linked::frame()
    };
    r.edit(vec![
        add("low", rectangle(p(2000.0, -6000.0), p(2100.0, -4000.0))),
        add("near", rectangle(p(4000.0, -6000.0), p(4200.0, -4000.0))),
        add("far", rectangle(p(9000.0, 1000.0), p(11_000.0, 1300.0))),
    ]);
    r.edit(vec![
        Edit::AddPart { id: pid("far"), def: wall("Far wall", "far", 2700.0) },
        Edit::AddPart { id: pid("low"), def: wall("Bench", "low", 450.0) },
        Edit::AddPart { id: pid("near"), def: wall("Near wall", "near", 2700.0) },
    ]);
    let way = Way::of(&r.book, &walk("In", along("way"))).unwrap();
    let met = way.meets(r.solids.parts());
    let told: Vec<(&str, i64)> = met.iter().map(|m| (&*m.part.0, m.far.round() as i64)).collect();
    assert_eq!(told, [("near", 4000), ("far", 16_000)], "in the order of the walk, and over the bench it goes");
}
