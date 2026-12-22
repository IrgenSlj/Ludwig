//! Free curves read in as arcs (D2h): each lies within a hundredth of a millimetre of the true curve, which is worked
//! out here by another formula, and runs on smoothly where the curve does.

use crate::dxf::p;
use crate::dxf_blocks::{block, drawn};
use crate::dxf_read::{counted, in_unit, mm, paths};
use ludwig_book::dxf::read::Drawing;
use ludwig_book::{Point2, Vec2};
use ludwig_plane::curve::Curve;
use ludwig_plane::path::Path;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

const WITHIN: f64 = 0.01;

/// How far `q` is from a line or an arc, its ends included.
fn off(c: &Curve, q: Point2) -> f64 {
    let ends = c.ends().unwrap();
    let to_ends = q.distance(ends.0).min(q.distance(ends.1));
    match c {
        Curve::Arc(a) => {
            let turn = |v: Vec2| v.y.atan2(v.x);
            let from = turn(a.start() - a.center());
            let way = if a.ccw() { 1.0 } else { -1.0 };
            let swept = |v: Vec2| ((turn(v) - from) * way).rem_euclid(TAU);
            let within = swept(q - a.center()) <= swept(a.end() - a.center());
            if within { (q.distance(a.center()) - a.radius()).abs() } else { to_ends }
        }
        _ => {
            let along = ends.1 - ends.0;
            let t = ((q - ends.0).x * along.x + (q - ends.0).y * along.y) / along.length().powi(2);
            if (0.0..=1.0).contains(&t) { q.distance(ends.0 + along * t) } else { to_ends }
        }
    }
}

/// The path runs along `curve` from 0 to 1, end to end, no farther from it than it may. Gives the number of its spans.
fn follows(path: &Path, curve: impl Fn(f64) -> Point2) -> usize {
    assert!(path.start().distance(curve(0.0)) < 1e-6 && path.end().distance(curve(1.0)) < 1e-6);
    let mut at = 0;
    for n in 0..=20_000 {
        let q = curve(f64::from(n) / 20_000.0);
        // In order along the path, so that a loop left out would show.
        while off(&path.curves()[at], q) > WITHIN {
            at += 1;
            assert!(at < path.curves().len(), "{q:?} is off the path");
        }
    }
    assert!(at + 1 == path.curves().len(), "the path goes on after the curve");
    at + 1
}

/// The most its direction turns where one span meets the next.
fn corner(path: &Path) -> f64 {
    let way = |c: &Curve, end: bool| match c {
        Curve::Arc(a) => {
            let arm = if end { a.end() } else { a.start() } - a.center();
            Vec2::new(-arm.y, arm.x) * if a.ccw() { 1.0 } else { -1.0 }
        }
        _ => c.ends().unwrap().1 - c.ends().unwrap().0,
    };
    let turn = |w: &[Curve]| {
        let (a, b) = (way(&w[0], true), way(&w[1], false));
        (a.x * b.y - a.y * b.x).atan2(a.x * b.x + a.y * b.y).abs()
    };
    path.curves().windows(2).map(turn).fold(0.0, f64::max)
}

fn only(d: &Drawing) -> &Path {
    assert!(counted(&d.unread).is_empty(), "{:?}", counted(&d.unread));
    assert_eq!(d.items.len(), 1);
    paths(d)[0]
}

fn told(kind: &str) -> String {
    format!("{kind} drawn as arcs that lie within 0.01 mm of it")
}

#[test]
fn an_ellipse_is_followed_by_few_arcs() {
    let oval = |t: f64| p(100.0 + 800.0 * t.cos() - 300.0 * t.sin(), 50.0 + 600.0 * t.cos() + 400.0 * t.sin());
    let whole = mm("0 ELLIPSE 10 100 20 50 11 800 21 600 40 0.5 41 0 42 6.283185307179586");
    let path = only(&whole);
    let spans = follows(path, |t| oval(t * TAU));
    assert!(path.closed() && spans <= 128 && corner(path) < 1e-6, "{spans} spans, {}", corner(path));
    assert_eq!(counted(&whole.changed), [(told("ELLIPSE").as_str(), 1)]);
    // Without its parameters it is whole too, and with a turn that the file rounds up or down.
    for whole in ["", "41 0 42 6.2831853", "41 0 42 6.2831854"] {
        assert_eq!(only(&mm(&format!("0 ELLIPSE 10 100 20 50 11 800 21 600 40 0.5 {whole}"))), path);
    }
    // From one parameter counter-clockwise to the other, past the end of the long axis.
    let part = mm(&format!("0 ELLIPSE 10 100 20 50 11 800 21 600 40 0.5 41 {} 42 {}", 1.5 * PI, 2.5 * PI + 0.2 - TAU));
    follows(only(&part), |t| oval(1.5 * PI + t * (PI + 0.2)));
    // Its plane turned over, the axis stays and it runs the other way.
    let under = mm(&format!("0 ELLIPSE 10 100 20 50 11 800 21 600 40 0.5 41 0 42 {FRAC_PI_2} 230 -1"));
    follows(only(&under), |t| oval(-t * FRAC_PI_2));
    // In metres, and ten times wider for the same tolerance: a pair of arcs errs by the cube of its length, so about
    // twice the arcs.
    let wide = in_unit(6, "0 ELLIPSE 10 0 20 0 11 10 21 0 40 0.5");
    let spans = follows(only(&wide), |t| p(10_000.0 * (t * TAU).cos(), 5_000.0 * (t * TAU).sin()));
    assert!(spans <= 280, "{spans} spans");
}

#[test]
fn a_circle_in_a_stretched_copy_is_an_ellipse() {
    let copy = |things: &str| drawn(&block("b", "10 0 20 0", things), "0 INSERT 2 b 10 5 20 5 41 2 42 -3");
    let at = |x: f64, y: f64| p(5.0 + 2.0 * x, 5.0 - 3.0 * y);
    follows(only(&copy("0 CIRCLE 10 1 20 1 40 50")), |t| {
        at(1.0 + 50.0 * (t * TAU).cos(), 1.0 + 50.0 * (t * TAU).sin())
    });
    let arc = |t: f64| ((300.0 + t * 90.0) * PI / 180.0).sin_cos();
    follows(only(&copy("0 ARC 10 0 20 0 40 50 50 300 51 30")), |t| at(50.0 * arc(t).1, 50.0 * arc(t).0));
    // A half circle on each end of a slot, one of them each way round, and closed.
    let slot = copy("0 LWPOLYLINE 70 1 10 0 20 0 10 40 20 0 42 1 10 40 20 20 10 0 20 20 42 1");
    let path = only(&slot);
    assert!(path.closed() && corner(path) < 1e-6);
    for (x, y) in [(20.0, 0.0), (50.0, 10.0), (20.0, 20.0), (-10.0, 10.0)] {
        assert!(path.curves().iter().any(|c| off(c, at(x, y)) <= WITHIN), "{x} {y}");
    }
    let back = copy("0 LWPOLYLINE 10 0 20 0 42 -1 10 0 20 20");
    follows(only(&back), |t| at(-10.0 * (t * PI).sin(), 10.0 - 10.0 * (t * PI).cos()));
}

/// The spline by its definition: each control point's share, from the shares of one degree less.
fn share(knots: &[f64], i: usize, degree: usize, u: f64) -> f64 {
    if degree == 0 {
        let last = u == knots[knots.len() - 1] && knots[i] < knots[i + 1] && knots[i + 1] == u;
        return if knots[i] <= u && u < knots[i + 1] || last { 1.0 } else { 0.0 };
    }
    let part = |over: f64, under: f64| if under == 0.0 { 0.0 } else { over / under };
    part(u - knots[i], knots[i + degree] - knots[i]) * share(knots, i, degree - 1, u)
        + part(knots[i + degree + 1] - u, knots[i + degree + 1] - knots[i + 1]) * share(knots, i + 1, degree - 1, u)
}

struct Spline {
    degree: usize,
    knots: Vec<f64>,
    points: Vec<(f64, f64)>,
    weights: Vec<f64>,
}

impl Spline {
    fn new(degree: usize, knots: &[f64], points: &[(f64, f64)]) -> Spline {
        Spline { degree, knots: knots.to_vec(), points: points.to_vec(), weights: vec![] }
    }

    fn at(&self, t: f64) -> Point2 {
        let (from, to) = (self.knots[self.degree], self.knots[self.points.len()]);
        let u = from + (to - from) * t;
        let (mut x, mut y, mut w) = (0.0, 0.0, 0.0);
        for (i, q) in self.points.iter().enumerate() {
            let s = share(&self.knots, i, self.degree, u) * self.weights.get(i).copied().unwrap_or(1.0);
            (x, y, w) = (x + q.0 * s, y + q.1 * s, w + s);
        }
        p(x / w, y / w)
    }

    fn file(&self) -> String {
        let list = |code: i32, all: &[f64]| all.iter().map(|v| format!(" {code} {v}")).collect::<String>();
        let points: String = self.points.iter().map(|q| format!(" 10 {} 20 {} 30 0", q.0, q.1)).collect();
        let (knots, weights) = (list(40, &self.knots), list(41, &self.weights));
        format!("0 SPLINE 70 8 71 {}{knots}{weights}{points}", self.degree)
    }
}

const FOUR: [f64; 8] = [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];

#[test]
fn a_spline_is_followed_by_arcs() {
    let wave = [(0.0, 0.0), (100.0, 300.0), (250.0, -200.0), (400.0, 100.0), (420.0, 500.0), (700.0, 0.0)];
    let many = [0.0, 0.0, 0.0, 0.0, 2.0, 5.0, 6.0, 6.0, 6.0, 6.0];
    let mut round = Spline::new(2, &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0], &[(500.0, 0.0), (500.0, 500.0), (0.0, 500.0)]);
    round.weights = vec![1.0, 0.5_f64.sqrt(), 1.0];
    let loose: Vec<f64> = (0..10).map(f64::from).collect();
    for (name, s, most) in [
        ("knots apart", Spline::new(3, &many, &wave), 128),
        ("not held at its ends", Spline::new(3, &loose, &wave), 84),
        ("of degree 5", Spline::new(5, &[[0.0; 6], [1.0; 6]].concat(), &wave), 84),
        ("a loop", Spline::new(3, &FOUR, &[(0.0, 0.0), (900.0, 500.0), (-500.0, 500.0), (400.0, 0.0)]), 84),
        (
            "its first two points in one",
            Spline::new(3, &FOUR, &[(0.0, 0.0), (0.0, 0.0), (90.0, 80.0), (200.0, 0.0)]),
            24,
        ),
        ("a quarter of a circle by weights", round, 2),
    ] {
        let read = mm(&s.file());
        let path = only(&read);
        let spans = follows(path, |t| s.at(t));
        assert!(spans <= most && corner(path) < 0.02, "{name}: {spans} spans, {}", corner(path));
        assert_eq!(counted(&read.changed), [(told("SPLINE").as_str(), 1)], "{name}");
    }
}

/// What is straight stays a line, a corner a corner, and a curve that comes back to its start is closed.
#[test]
fn a_spline_s_lines_corners_and_ends_are_kept() {
    let straight = mm(&Spline::new(3, &FOUR, &[(0.0, 0.0), (1.0, 1.0), (5.0, 5.0), (9.0, 9.0)]).file());
    assert_eq!((only(&straight).curves().len(), counted(&straight.changed).len()), (1, 0));
    let bent = Spline::new(1, &[0.0, 0.0, 1.0, 2.0, 2.0], &[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)]);
    assert_eq!(follows(only(&mm(&bent.file())), |t| bent.at(t)), 2);
    let cusp = Spline::new(3, &FOUR, &[(0.0, 0.0), (100.0, 100.0), (0.0, 100.0), (100.0, 0.0)]);
    follows(only(&mm(&cusp.file())), |t| cusp.at(t));
    let drop = Spline::new(3, &FOUR, &[(0.0, 0.0), (100.0, 100.0), (-100.0, 100.0), (0.0, 0.0)]);
    let read = mm(&drop.file());
    assert!(only(&read).closed());
    follows(only(&read), |t| drop.at(t));
    // An end a hair off the start is the start.
    let near = Spline::new(3, &FOUR, &[(0.0, 0.0), (100.0, 100.0), (-100.0, 100.0), (0.0, 5e-7)]);
    assert!(only(&mm(&near.file())).closed());
    let slot = drawn(
        &block("b", "10 0 20 0", "0 LWPOLYLINE 70 1 10 0 20 0 42 1 10 0 20 20 10 0 20 1e-7"),
        "0 INSERT 2 b 10 0 20 0 41 2 42 1",
    );
    assert!(only(&slot).closed());
}

#[test]
fn a_curve_that_cannot_be_read_says_why() {
    let whole = Spline::new(3, &FOUR, &[(0.0, 0.0), (1.0, 5.0), (5.0, 5.0), (9.0, 9.0)]).file();
    let damaged = "SPLINE with a value missing";
    for (entity, why) in [
        (whole.replacen(" 40 1", "", 1), damaged),
        (whole.replacen(" 40 0", " 40 7", 1), damaged),
        (whole.replacen("71 3", "71 0", 1), damaged),
        (whole.replacen("71 3", "71 26", 1), damaged),
        (whole.replacen(" 20 5", "", 1), damaged),
        (whole.replace(" 40 1", " 40 0"), damaged),
        (format!("{whole} 41 1 41 1 41 0 41 1"), damaged),
        (format!("{whole} 41 1"), damaged),
        (Spline::new(26, &[[0.0; 27], [1.0; 27]].concat(), &[(0.0, 5.0); 27]).file(), damaged),
        (whole.replacen(" 30 0", " 30 1", 1), "SPLINE that does not lie flat"),
        (whole.replacen(" 10 9", " 10 2e7", 1), "SPLINE too far away or too wide"),
        ("0 SPLINE 71 3 11 0 21 0 11 5 21 5".into(), "SPLINE given only by the points it runs through"),
        ("0 ELLIPSE 10 0 20 0 11 5 21 0 40 0".into(), "ELLIPSE with a value missing"),
        ("0 ELLIPSE 10 0 20 0 11 5 21 0 31 2 40 0.5".into(), "ELLIPSE that does not lie flat"),
        ("0 ELLIPSE 10 0 20 0 11 5 21 0 40 0.5 210 1 230 0".into(), "ELLIPSE that does not lie flat"),
        (whole.replacen(" 10 9", " 10 9e200", 1), "SPLINE too far away or too wide"),
        ("0 ELLIPSE 10 0 20 0 11 2e7 21 0 40 0.5".into(), "ELLIPSE too far away or too wide"),
        ("0 ELLIPSE 10 0 20 0 11 1 21 0 40 1e200".into(), "ELLIPSE too far away or too wide"),
        ("0 ELLIPSE 10 0 20 0 11 0 21 0 40 0.5".into(), "ELLIPSE too small to draw"),
    ] {
        assert_eq!(counted(&mm(&entity).unread), [(why, 1)], "{entity}");
    }
}
