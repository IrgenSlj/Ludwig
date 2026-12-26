//! Cones and balls cut by any plane: in parts of ellipses and of circles.

use crate::rig::{Round, arc, circle, straight};
use crate::round_cuts::cut as checked;
use crate::turned_cuts::{close, length};
use crate::turns::{about_y, half};
use ludwig_kernel::{Body, CutArc, Section, Unclear};
use ludwig_math::area::Span;
use ludwig_math::curve::Plane;
use ludwig_math::sorted::sort_by;
use ludwig_math::transform::Transform;
use ludwig_math::vec::{Dir3, Point3, Vec3};
use proptest::prelude::*;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

fn plane(at: Point3, n: (f64, f64, f64)) -> Plane {
    Plane::new(at, Dir3::new(Vec3::new(n.0, n.1, n.2)).unwrap())
}

/// Both ways the plane may look.
fn both(b: &Body, p: &Plane) -> Section {
    let [one, two] = [*p, p.reversed()].map(|p| b.section(&p).unwrap());
    close(one.area, two.area, 1e-9);
    assert_eq!(one.loops.len(), two.loops.len());
    one
}

#[test]
fn a_ball_is_cut_in_a_circle_by_every_plane() {
    let ball = about_y(&[half(5.0, 2.0)], None).unwrap().body;
    let middle = Point3::new(0.0, 2.0, 0.0);
    let ways = [
        (1.0, 0.0, 0.0),
        (0.0, 0.0, 1.0),
        (-1.0, 0.0, 0.0),
        (1.0, 1.0, 0.0),
        (0.3, -2.0, 0.7),
        (1e-3, 1.0, 0.0),
        (-0.2, 1.0, 5.0),
    ];
    for n in ways {
        for off in [-4.999, -3.0, 0.0, 1e-4, 1.0, 4.0, 4.99] {
            let p = plane(middle, n);
            let p = Plane::new(middle + p.normal() * off, p.normal());
            let s = both(&ball, &p);
            let r2: f64 = 25.0 - off * off;
            assert_eq!(s.loops.len(), 1, "{n:?} {off}");
            close(s.area, r2 * PI, 1e-9);
            close(length(&s), r2.sqrt() * TAU, 1e-9);
            assert!(s.loops[0].arcs.iter().all(|a| matches!(a, Some(CutArc::Round(_)))));
        }
        let p = plane(middle, n);
        for off in [-5.1, -5.0, 5.0, 5.1] {
            assert!(ball.section(&Plane::new(middle + p.normal() * off, p.normal())).unwrap().area < 1e-4);
        }
    }
    // A ball hollowed by another, and a cut wholly inside one of the faces, clear of every edge.
    let shell = vec![
        ((0.0, -5.0), arc(0.0, 0.0, true)),
        ((0.0, 5.0), Span::Line),
        ((0.0, 3.0), arc(0.0, 0.0, false)),
        ((0.0, -3.0), Span::Line),
    ];
    let shell = about_y(&[shell], None).unwrap().body;
    let s = both(&shell, &plane(Point3::new(0.5, 1.0, 1.0), (1.0, 2.0, 2.0)));
    let d2 = (4.5f64 / 3.0).powi(2);
    assert_eq!(s.loops.len(), 2);
    close(s.area, 16.0 * PI, 1e-12);
    close(length(&s), TAU * ((25.0 - d2).sqrt() + (9.0 - d2).sqrt()), 1e-12);
    close(both(&shell, &plane(Point3::new(0.0, 0.0, 4.5), (0.0, 0.0, 1.0))).area, 4.75 * PI, 1e-12);
}

#[test]
fn a_cone_is_cut_in_an_ellipse() {
    let cone = about_y(&[straight(&vec![(0.0, 0.0), (3.0, 0.0), (0.0, 12.0)])], None).unwrap().body;
    // Up the axis to 6, where the radius is 1.5; the plane rises by a half for every one it goes out.
    let s = both(&cone, &plane(Point3::new(0.0, 6.0, 0.0), (0.5, 1.0, 0.0)));
    let e = 0.25 * 0.5f64;
    close(s.area, PI * 1.5 * 1.5 * 1.25f64.sqrt() / (1.0 - e * e).powf(1.5), 1e-12);
    assert!(s.loops.len() == 1 && s.loops[0].arcs.iter().all(|a| matches!(a, Some(CutArc::Oval(_)))));
    // Through the tip it only touches, and so it does a hair above; a hair below it cuts a tiny piece.
    for y in [12.0, 12.0 + 1e-7, 12.1] {
        assert!(both(&cone, &plane(Point3::new(0.0, y, 0.0), (0.5, 1.0, 0.0))).loops.is_empty(), "{y}");
    }
    assert_eq!(both(&cone, &plane(Point3::new(0.0, 11.9, 0.0), (0.5, 1.0, 0.0))).loops.len(), 1);
}

/// A plane beside a cone's axis cuts it in a hyperbola, one along its side in a parabola.
#[test]
fn a_cone_is_cut_in_open_curves_within_the_resolution() {
    let cone = about_y(&[straight(&vec![(0.0, 0.0), (300.0, 0.0), (0.0, 400.0)])], None).unwrap().body;
    // The tip is 400 up and the side comes out by 3/4 of what it goes down.
    let off = |p: Point3| (p.x.hypot(p.z) - 0.75 * (400.0 - p.y)).abs();
    let at = |[p, a, b, q]: [Point3; 4], t: f64| {
        let (m, n) = (a.lerp(b, t), p.lerp(a, t));
        n.lerp(m, t).lerp(m.lerp(b.lerp(q, t), t), t)
    };
    let within = |s: &Section, most: f64| {
        let l = &s.loops[0];
        for (i, arc) in l.arcs.iter().enumerate() {
            let ends = [l.points[i], l.points[(i + 1) % l.points.len()]];
            let Some(CutArc::Bent([a, b])) = *arc else { continue };
            for k in 0..=20 {
                let far = off(at([ends[0], a, b, ends[1]], f64::from(k) / 20.0));
                assert!(far <= most, "{far}");
            }
        }
        l.arcs.iter().filter(|a| a.is_some()).count()
    };
    for beside in [1e-4, 0.01, 1.0, 100.0, 299.0] {
        let s = both(&cone, &plane(Point3::new(beside, 0.0, 0.0), (1.0, 0.0, 0.0)));
        let count = within(&s, 1.25e-6);
        assert!(s.loops.len() == 1 && count < 80, "{count} at {beside}");
        // ∫ 2 √(r² − d²) dy, y from the foot to where r is d.
        let area = 4.0 / 3.0 * (300.0 * (9e4 - beside * beside).sqrt() - beside * beside * (300.0 / beside).acosh());
        close(s.area, area, 1e-8);
    }
    // Along the side: exact, in one piece each half of the cone.
    let s = both(&cone, &plane(Point3::new(0.0, 0.0, 0.0), (400.0, 300.0, 0.0)));
    assert!(within(&s, 1e-10) <= 2, "{s:?}");
    close(s.area, 2.0 / 3.0 * 600.0 * 250.0, 1e-9);
}

/// Through the tip the cut is a triangle, whichever way the plane looks.
#[test]
fn a_plane_through_the_tip_cuts_two_straight_lines() {
    let cone = about_y(&[straight(&vec![(0.0, 0.0), (3.0, 0.0), (0.0, 4.0)])], None).unwrap().body;
    for turn in 0..8 {
        let a = 0.3 + f64::from(turn);
        let s = both(&cone, &plane(Point3::new(0.0, 4.0, 0.0), (2.0 * a.cos(), 1.0, 2.0 * a.sin())));
        // It meets the foot 2 from the axis, in a chord 2√5 long, 2√5 from the tip.
        close(s.area, 10.0, 1e-9);
        assert!(s.loops.len() == 1 && s.loops[0].arcs.iter().all(Option::is_none));
    }
}

#[test]
fn a_ring_cut_beside_its_axis_is_refused_by_name() {
    let torus = about_y(&[circle(10.0, 1.0, 3.0)], None).unwrap().body;
    let e = torus.section(&plane(Point3::new(9.0, 0.0, 0.0), (1.0, 0.2, 0.0))).unwrap_err();
    assert!(matches!(e, Unclear::Slanting { .. }) && e.to_string().contains("ring"), "{e}");
}

/// An arc that goes almost all the way round and only just dips under the plane at both ends is cut at both, not twice at
/// the one lowest point between them.
#[test]
fn a_nearly_whole_drum_is_cut_all_but_flush_with_its_foot() {
    let drum = straight(&vec![(0.0, 0.0), (5.0, 0.0), (5.0, 20.0), (0.0, 20.0)]);
    let drum = about_y(&[drum], Some(TAU - 0.1)).unwrap().body;
    for lean in [2e-6, 1e-5, 1e-4, 1e-2] {
        let s = both(&drum, &plane(Point3::new(5.0, 0.0, 0.0), (lean, 1.0, 0.0)));
        assert_eq!(s.loops.len(), 1);
        close(s.area, 12.5 * (TAU - 0.1) * (1.0 + lean * lean).sqrt(), 1e-6);
    }
}

/// One piece of an outline between two heights: how far out it is there, squared, and a cone's slope.
#[derive(Clone, Debug)]
struct Piece {
    y: [f64; 2],
    r: [f64; 2],
    round: bool,
}

impl Piece {
    fn squared(&self, y: f64) -> f64 {
        let ([a, b], [p, q]) = (self.y, self.r);
        if self.round {
            let c = self.middle();
            return p * p + (a - c).powi(2) - (y - c).powi(2);
        }
        (p + (q - p) * (y - a) / (b - a)).powi(2)
    }

    /// Where on the axis the ball through both ends has its middle.
    fn middle(&self) -> f64 {
        let ([a, b], [p, q]) = (self.y, self.r);
        ((q * q + b * b) - (p * p + a * a)) / (2.0 * (b - a))
    }

    /// The area of the plane `x = x0 + v c`, `y = y0 + v s` within it, all the way round.
    fn area(&self, [x0, y0]: [f64; 2], [c, s]: [f64; 2]) -> f64 {
        let g = |v: f64| self.squared(y0 + v * s) - (x0 + v * c).powi(2);
        let [low, high] = self.y.map(|y| (y - y0) / s);
        let (low, high) = (low.min(high), low.max(high));
        // Along the plane it is a parabola: its two roots part where there is some width from where there is none.
        let h = 100.0;
        let (a, b, d) = ((g(h) + g(-h) - 2.0 * g(0.0)) / (2.0 * h * h), (g(h) - g(-h)) / (2.0 * h), g(0.0));
        let mut at = vec![low, high];
        let root = (b * b - 4.0 * a * d).max(0.0).sqrt();
        let q = -0.5 * (b + root.copysign(b));
        at.extend([q / a, d / q].into_iter().filter(|v| low < *v && *v < high));
        sort_by(&mut at, f64::total_cmp);
        let part = |w: &[f64]| {
            let (mid, half) = (0.5 * (w[0] + w[1]), 0.5 * (w[1] - w[0]));
            // By the sine of an angle, as the width goes to nothing like a root; a five-point Gauss rule on 24 stretches.
            let width = |t: f64| 2.0 * g(mid + half * t.sin()).max(0.0).sqrt() * half * t.cos();
            let rule = [
                (0.0, 0.284_444_444_444_444_4),
                (0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
                (0.906_179_845_938_664, 0.236_926_885_056_189_1),
            ];
            let h = PI / 48.0;
            let one = |k: i32| {
                let m = h * (2.0 * f64::from(k) + 1.0) - FRAC_PI_2;
                let pair = |(x, w): &(f64, f64)| w * h * (width(m - h * x) + width(m + h * x));
                rule.iter().map(pair).sum::<f64>()
            };
            (0..24).map(one).sum::<f64>()
        };
        at.windows(2).map(part).sum()
    }
}

fn pieces() -> impl Strategy<Value = Vec<Piece>> {
    let step = (5.0..200.0f64, 20.0..200.0f64, any::<bool>());
    (prop::collection::vec(step, 2..6), any::<bool>()).prop_map(|(steps, tip)| {
        let mut y = 0.0;
        let mut out = vec![];
        for (i, w) in steps.windows(2).enumerate() {
            let from = if tip && i == 0 { 0.0 } else { w[0].0 };
            out.push(Piece { y: [y, y + w[0].1], r: [from, w[1].0], round: w[0].2 });
            y += w[0].1;
        }
        out
    })
}

/// The pieces as a solid, as one with a bore, or as a hollow in a drum.
fn drawn(all: &[Piece], how: u8) -> Round {
    let mut ring: Round = vec![];
    let last = &all[all.len() - 1];
    if how == 2 {
        ring.extend([((300.0, 0.0), Span::Line), ((300.0, last.y[1]), Span::Line)]);
        for p in all.iter().rev() {
            let span = if p.round { arc(0.0, p.middle(), false) } else { Span::Line };
            ring.push(((p.r[1], p.y[1]), span));
        }
        ring.push(((all[0].r[0], 0.0), Span::Line));
        return ring;
    }
    let bore = if how == 1 { 3.0 } else { 0.0 };
    if all[0].r[0] > bore {
        ring.push(((bore, 0.0), Span::Line));
    }
    for p in all {
        ring.push(((p.r[0], p.y[0]), if p.round { arc(0.0, p.middle(), true) } else { Span::Line }));
    }
    ring.extend([((last.r[1], last.y[1]), Span::Line), ((bore, last.y[1]), Span::Line)]);
    ring
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(ProptestConfig::default().cases.max(1500)))]

    /// The area is that of the outline's own integral, a body and the part of it that is missing make up the whole.
    #[test]
    fn any_plane_cuts_cones_and_balls_right(
        all in pieces(), how in 0u8..3, angle in 0.1..6.2f64, lean in prop_oneof![0.0002..0.2f64, 0.2..3.0f64, 0.0..0.0001f64],
        way in 0.0..TAU, at in 0.0..1.0f64, aside in -150.0..150.0f64, kind in 0u8..4, over in any::<bool>(), corner in any::<prop::sample::Index>(),
    ) {
        // A bore needs a foot to go through, and a drum one to stand on.
        let how = if all[0].r[0] > 0.0 { how } else { 0 };
        prop_assume!(lean > 0.0 && (lean - PI).abs() > 1e-9);
        let top = all[all.len() - 1].y[1];
        let own = &all[corner.index(all.len())];
        let [s, c] = [lean.sin(), lean.cos()];
        // Any place, a corner of the outline, or where it touches a ball or passes a corner's circle at its outermost.
        let [x0, y0] = match kind {
            0 => [aside, at * top],
            1 => [own.r[0] * (TAU * at).cos(), own.y[0]],
            2 if own.round => {
                let r = own.squared(own.middle()).sqrt();
                [r * s, own.middle() + r * c]
            }
            2 => [own.r[0], own.y[0]],
            _ => [0.0, at * top],
        };
        let n = Vec3::new(s * way.cos(), c, s * way.sin());
        let foot = Point3::new(x0 * way.cos(), y0, x0 * way.sin());
        let turn = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(1.0, 2.0, 3.0)).unwrap(), 77.0);
        let place = turn.then(&Transform::translation(Vec3::new(8.5e4, -8.5e4, 100.0)));
        let n = if over { -n } else { n };
        let p = Plane::new(place.apply_point(foot), place.apply_dir(Dir3::new(n).unwrap()));
        let ring = drawn(&all, how);
        let whole = about_y(std::slice::from_ref(&ring), None).map_err(|e| TestCaseError::fail(format!("{e:?}")))?.body;
        let whole = whole.placed(&place).unwrap();
        let cut = |b: &Body| checked(b, &p);
        // The two refusals by name: hardly slanting, corners lie in the plane or not by their tolerances alone; and all but
        // along a drum's axis the ellipse is too long.
        let named = |e: &Unclear| match e {
            Unclear::Corners { .. } => s.abs() < 1e-6,
            Unclear::Steep { .. } => c.abs() < 1e-4,
            Unclear::Slanting { .. } | Unclear::Rising { .. } => false,
        };
        let whole = match cut(&whole) {
            Ok(s) => s,
            Err(e) => {
                prop_assert!(named(&e), "{e}");
                return Ok(());
            }
        };
        let line = ([x0, y0], [c, -s]);
        let inner: f64 = all.iter().map(|p| p.area(line.0, line.1)).sum();
        let straight = |r: f64| Piece { y: [0.0, top], r: [r, r], round: false }.area(line.0, line.1);
        let want = match how { 0 => inner, 1 => inner - straight(3.0), _ => straight(300.0) - inner };
        // What lies within the tolerance of the plane counts as below it: a strip the wider, the less the plane slants.
        let most = all.iter().fold(0.0, |m: f64, p| m.max(p.r[0]).max(p.r[1])) + if how == 2 { 300.0 } else { 0.0 };
        let strip = (1e-5 / s.abs()).min(2.0 * most) * most;
        prop_assert!((whole.area - want).abs() <= 1e-6 * want.abs() + 1e-3 + strip, "{} for {want}", whole.area);

        let part = about_y(std::slice::from_ref(&ring), Some(angle)).unwrap().body.placed(&place).unwrap();
        let rest = about_y(&[ring], Some(TAU - angle)).unwrap().body;
        let on = Transform::rotation(Point3::ORIGIN, Dir3::Y, angle.to_degrees());
        let rest = rest.placed(&on.then(&place)).unwrap();
        let sum = [part, rest].map(|b| cut(&b).map(|s| s.area));
        let [a, b] = match &sum {
            [Ok(a), Ok(b)] => [*a, *b],
            [Err(e), _] | [_, Err(e)] => {
                prop_assert!(named(e), "{e}");
                return Ok(());
            }
        };
        prop_assert!((a + b - whole.area).abs() <= 1e-6 * whole.area + 1e-3 + strip, "{a} and {b} for {}", whole.area);
    }
}
