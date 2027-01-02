//! How far apart two bodies are, against closed forms and against points strewn over both.

use crate::pipes::both;
use crate::rig::{Round, arc, circle, moved, prism, rect, round_prism, star, straight};
use crate::round_booleans::place;
use crate::turns::{about_y, half, outline};
use ludwig_kernel::{Body, Fineness, Gap, Stand, gap, stand};
use ludwig_math::transform::Transform;
use ludwig_math::vec::{Dir3, Point3, Vec3};
use proptest::prelude::*;
use std::f64::consts::PI;
use std::time::Instant;

fn slab(x: f64, y: f64, z: f64) -> Body {
    Body::new(prism(&rect(x, y, x + 10.0, y + 10.0), &[], z, 10.0)).unwrap()
}

fn pin(x: f64, y: f64, r: f64) -> Body {
    Body::new(round_prism(&circle(x, y, r), &[], 0.0, 40.0)).unwrap()
}

fn ball(r: f64, at: Vec3) -> Body {
    about_y(&[half(r, 0.0)], None).unwrap().body.placed(&Transform::translation(at)).unwrap()
}

fn to(b: Body, x: f64, y: f64, z: f64) -> Body {
    b.placed(&Transform::translation(Vec3::new(x, y, z))).unwrap()
}

fn apart(a: &Body, b: &Body) -> f64 {
    let there = gap(a, b).unwrap();
    let back = gap(b, a).unwrap();
    assert!((there.distance - back.distance).abs() < 1e-7, "{there:?} {back:?}");
    assert_eq!(there.at[0].distance(there.at[1]), there.distance);
    there.distance
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-7, "{a} for {b}");
}

#[test]
fn the_smallest_distance_by_its_formula() {
    let here = slab(0.0, 0.0, 0.0);
    // Face to face, edge to edge, corner to corner.
    close(apart(&here, &slab(13.0, 0.0, 0.0)), 3.0);
    close(apart(&here, &slab(13.0, 14.0, 0.0)), 5.0);
    close(apart(&here, &slab(12.0, 13.0, 16.0)), 7.0);
    // A pin by a flat face, by a corner, by a pin, across a pin and in a bore.
    close(apart(&here, &pin(20.0, 5.0, 4.0)), 6.0);
    close(apart(&here, &pin(13.0, 14.0, 4.0)), 1.0);
    let post = pin(0.0, 0.0, 300.0);
    close(apart(&post, &pin(600.0, 800.0, 200.0)), 500.0);
    let tipped =
        |b: Body, angle: f64| b.placed(&Transform::rotation(Point3::new(0.0, 0.0, 0.0), Dir3::X, angle)).unwrap();
    let beam = to(tipped(to(pin(0.0, 0.0, 3.0), 0.0, 0.0, -20.0), 63.0), 9.0, 0.0, 20.0);
    close(apart(&pin(0.0, 0.0, 4.0), &beam), 2.0);
    let pipe = Body::new(round_prism(&circle(0.0, 0.0, 9.0), &[circle(0.0, 0.0, 6.0)], 0.0, 40.0)).unwrap();
    close(apart(&pipe, &pin(1.5, 0.0, 4.0)), 0.5);
    close(apart(&pipe, &pin(0.0, 0.0, 4.0)), 2.0);
    // Balls, a ball in a corner's way, and a ball by a cone's side: 3 to 4 to 5.
    close(apart(&ball(5.0, Vec3::ZERO), &ball(2.0, Vec3::new(6.0, 8.0, 0.0))), 3.0);
    close(apart(&here, &ball(1.0, Vec3::new(12.0, 13.0, 16.0))), 6.0);
    let cone = about_y(&[straight(&vec![(0.0, 0.0), (3.0, 0.0), (0.0, 4.0)])], None).unwrap().body;
    close(apart(&cone, &ball(1.0, Vec3::new(1.5 + 4.0, 2.0 + 3.0, 0.0))), 4.0);
    close(apart(&cone, &ball(1.0, Vec3::new(0.0, 7.0, 0.0))), 2.0);
    // A ring, and a pin that goes through it off its middle.
    let ring = about_y(&[circle(20.0, 0.0, 5.0)], None).unwrap().body;
    let through = tipped(to(pin(3.0, 0.0, 4.0), 0.0, 0.0, -20.0), 90.0);
    close(apart(&ring, &through), 8.0);
}

#[test]
fn two_bodies_stand_apart_touch_or_clash() {
    let here = slab(0.0, 0.0, 0.0);
    let volume = |b: &Body| match stand(&here, b).unwrap() {
        Stand::Clashing(both) => both.body.measures().volume,
        other => panic!("{other:?}"),
    };
    close(volume(&slab(9.0, 8.0, 7.0)), 6.0);
    // One wholly in the other, and one gone through.
    close(volume(&ball(2.0, Vec3::new(5.0, 5.0, 5.0))), 32.0 / 3.0 * PI);
    close(volume(&pin(5.0, 5.0, 2.0)), 40.0 * PI);
    for touching in [slab(10.0, 0.0, 0.0), slab(10.0, 10.0, 0.0), slab(10.0, 10.0, 10.0), pin(12.0, 5.0, 2.0)] {
        let found = stand(&here, &touching).unwrap();
        assert!(matches!(found, Stand::Touching(Gap { distance, .. }) if distance <= 1e-6), "{found:?}");
    }
    assert!(matches!(stand(&here, &slab(10.0, 0.0, 10.5)), Some(Stand::Apart(g)) if g.distance == 0.5));
    // A pin that goes in at a slant shares a longer piece of itself.
    let lean = Transform::rotation(Point3::new(5.0, 5.0, 5.0), Dir3::X, 17.0);
    let long = Body::new(round_prism(&circle(5.0, 5.0, 2.0), &[], -20.0, 50.0)).unwrap();
    let leaning = long.placed(&lean).unwrap();
    close(volume(&leaning), 40.0 * PI / 17f64.to_radians().cos());
    // Two pins that cross share what slices level with both add up to.
    let across = |degrees: f64| {
        let lean = Transform::rotation(Point3::new(5.0, 5.0, 5.0), Dir3::X, degrees);
        match stand(&pin(5.0, 5.0, 3.0), &long.placed(&lean).unwrap()).unwrap() {
            Stand::Clashing(both) => both.body.measures().volume,
            other => panic!("{other:?}"),
        }
    };
    assert!((across(90.0) - both(3.0, 2.0, 0.0, 90.0)).abs() < 1e-4);
    // One that leans leaves the other through its end and its side: level with it, an ellipse moves over a circle.
    let (lean, n) = (17f64.to_radians(), 400);
    let middles = |low: f64, high: f64| (0..n).map(move |k| low + (high - low) * (f64::from(k) + 0.5) / f64::from(n));
    let strip = |z: f64, x: f64| {
        let (own, wide, middle) = ((9.0 - x * x).sqrt(), (4.0 - x * x).sqrt() / lean.cos(), (z - 5.0) * lean.tan());
        (own.min(middle + wide) - (-own).max(middle - wide)).max(0.0)
    };
    let sum: f64 = middles(0.0, 40.0).flat_map(|z| middles(-2.0, 2.0).map(move |x| strip(z, x))).sum();
    let want = sum * 160.0 / f64::from(n * n);
    assert!((across(17.0) / want - 1.0).abs() < 1e-3, "{} for {want}", across(17.0));
    // A ring that goes through one is a shape the kernel does not make: that they meet is told, and no more.
    let ring = to(about_y(&[circle(20.0, 0.0, 2.0)], None).unwrap().body, -15.0, 5.0, 5.0);
    let found = stand(&pin(5.0, 5.0, 3.0), &ring);
    assert!(matches!(found, Some(Stand::Unjudged(_))), "{found:?}");
}

/// How many times as long as it takes to draw these finely a search takes, for a busy machine is slow at both: the least of five turns,
/// each of them a drawing and then the search. Timed one after the other, a search of 5 times its drawing came out at 14 beside a build.
fn times_drawn(all: &[&Body], mut search: impl FnMut()) -> f64 {
    let timed = |run: &mut dyn FnMut()| {
        let start = Instant::now();
        run();
        start.elapsed().as_secs_f64()
    };
    let mut draw = || {
        for body in all {
            body.draw(body.eased(Fineness { bow: 0.05, turn: 0.5 })).unwrap();
        }
    };
    (0..5)
        .map(|_| (timed(&mut draw), timed(&mut search)))
        .map(|(drawn, took)| took / drawn)
        .fold(f64::INFINITY, f64::min)
}

/// Two large round solids that go through each other are told soon. A ring and a post share a shape the kernel does not make, so they
/// are told by their distance: one common point says it, where every two triangles by the whole course in common took 5 s.
#[test]
fn solids_that_cross_are_told_by_the_first_common_point() {
    let post = Body::new(round_prism(&circle(0.0, 0.0, 3000.0), &[], 0.0, 9000.0)).unwrap();
    let beam = Body::new(round_prism(&circle(0.0, 0.0, 2000.0), &[], -6000.0, 12_000.0)).unwrap();
    let slant = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(1.0, 2.0, 0.0)).unwrap(), 37.0);
    let beam = beam.placed(&slant.then(&Transform::translation(Vec3::new(900.0, 400.0, 4500.0)))).unwrap();
    let ring = to(about_y(&[circle(6000.0, 0.0, 1500.0)], None).unwrap().body, -5000.0, 400.0, 4500.0);
    for (other, told) in [(&beam, true), (&ring, false)] {
        let took = times_drawn(&[&post, other], || match stand(&post, other) {
            Some(Stand::Clashing(_)) if told => {}
            Some(Stand::Unjudged(_)) if !told => {}
            found => panic!("{found:?}"),
        });
        assert!(took < 100.0, "{took:.1} times as long as to draw them");
    }
}

/// A ball of five metres has hundreds of thousands of triangles, and the search looks at a few hundred of them: to sort them all, at
/// each level of the tree, took longer than all else together: 7 to 9 times the drawing, and as it is 2 to 3.
#[test]
fn only_the_triangles_on_the_way_are_sorted() {
    let (here, there) = (ball(2500.0, Vec3::ZERO), ball(2500.0, Vec3::new(3000.0, 3250.0, 2750.0)));
    let fine = here.eased(Fineness { bow: 0.05, turn: 0.5 });
    assert!(here.draw(fine).unwrap().faces.iter().map(|f| f.triangles.len()).sum::<usize>() > 100_000);
    let apart = 3000f64.hypot(3250.0).hypot(2750.0) - 5000.0;
    let took = times_drawn(&[&here, &there], || close(gap(&here, &there).unwrap().distance, apart));
    assert!(took < 5.0, "{took:.1} times as long as to draw them");
}

/// A drum in a far wider one, both on the ground: the boxes of the wide one's wall hold the small one whole, and a search that went
/// down the first branch compared up to half a million triangles of the walls before it came to the ground they share, by how
/// the wide one was turned.
#[test]
fn a_solid_in_another_on_one_ground_is_found_at_once() {
    let side = 500.0 * 0.5f64.sqrt();
    let corners = [(side, side), (-side, side), (-side, -side), (side, -side)];
    let small: Round = corners.map(|at| (at, arc(0.0, 0.0, true))).to_vec();
    let small = Body::new(round_prism(&small, &[], 0.0, 90.0)).unwrap();
    let wide = about_y(&[straight(&rect(0.0, 0.0, 4700.0, 2100.0))], None).unwrap().body;
    let upright = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(1.0, 0.0, 0.0)).unwrap(), 90.0);
    let turned = |n: u32| {
        let place = Transform::rotation(Point3::ORIGIN, Dir3::Z, 15.0 * f64::from(n));
        let place = upright.then(&place).then(&Transform::translation(Vec3::new(300.0, 250.0, 0.0)));
        wide.placed(&place).unwrap()
    };
    let all: Vec<Body> = (0..24).map(turned).collect();
    let took = times_drawn(&all.iter().collect::<Vec<_>>(), || {
        for wide in &all {
            close(gap(&small, wide).unwrap().distance, 0.0);
        }
    });
    assert!(took < 40.0, "{took:.1} times as long as to draw them");
}

/// A column in a ring whose inner wall leans: the wall is thousands of triangles, each as long as the wall is high and as wide as a
/// finger, and at a slant the upright boxes around them hold the column, near or not. The search measured nearly every two of them: 537
/// times the drawing, and as it is 3. In a ring of 55 m it gave no answer in 15 s (2027-01-01).
#[test]
fn slender_triangles_at_a_slant_are_ruled_out_together() {
    let profile = vec![(9000.0, -6000.0), (16_000.0, -6000.0), (16_000.0, 6000.0), (5000.0, 6000.0)];
    let ring = about_y(&[straight(&profile)], None).unwrap().body;
    let column = Body::new(round_prism(&circle(1500.0, 0.0, 200.0), &[], -2900.0, 5800.0)).unwrap();
    let level = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(1.0, 0.0, 0.0)).unwrap(), 90.0);
    let slant = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(1.0, 2.0, 0.5)).unwrap(), 37.0);
    let (ring, column) = (ring.placed(&slant).unwrap(), column.placed(&level.then(&slant)).unwrap());
    // From the rim of the column's upper end, square to the wall.
    let apart = ((9000.0 - 1700.0) * 12_000.0 - (6000.0 + 2900.0) * 4000.0) / 4000f64.hypot(12_000.0);
    let took = times_drawn(&[&ring, &column], || close(gap(&column, &ring).unwrap().distance, apart));
    assert!(took < 30.0, "{took:.1} times as long as to draw them");
}

/// A column near the middle of a ring that is far wider: much of the ring is as far from it but for a few millimetres, which is less than
/// its triangles may lie off it. So the search measured every two triangles there: 60 times the drawing, and as it is 3. Of two faces
/// only the nearest two triangles count, and what is no nearer than those is passed over.
#[test]
fn what_is_as_far_as_the_nearest_is_passed_over() {
    let ring = about_y(&[circle(2_550_000.0, 0.0, 255_000.0)], None).unwrap().body;
    let column = Body::new(round_prism(&circle(5800.0, 0.0, 200.0), &[], -1000.0, 2700.0)).unwrap();
    let level = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(1.0, 0.0, 0.0)).unwrap(), 90.0);
    let column = column.placed(&level).unwrap();
    let took = times_drawn(&[&ring, &column], || close(gap(&column, &ring).unwrap().distance, 2_289_000.0));
    assert!(took < 30.0, "{took:.1} times as long as to draw them");
}

/// An oval plate with a wall of 240 arcs in the same ring. Each arc is a face of its own, so 88 pairs of faces may hold the nearest points;
/// the box around a triangle of the ring reached past it by more than these differ. The search took 32 times the drawing, and as it is 7:
/// boxes lie along the triangles' sides, two single triangles are told apart by their own corners, and what reaches farther is halved.
#[test]
fn a_box_around_a_triangle_reaches_no_farther_than_it() {
    let ring = about_y(&[circle(2_550_000.0, 0.0, 255_000.0)], None).unwrap().body;
    let n = 240;
    let on = |i: usize| {
        let (sin, cos) = (2.0 * PI * i as f64 / n as f64).sin_cos();
        (5700.0 * cos, 3800.0 * sin)
    };
    // The middle of each arc lies square to its chord, as far in as the oval bends there.
    let wall = |i: usize| {
        let ((ax, ay), (bx, by)) = (on(i), on(i + 1));
        let (mx, my, dx, dy) = ((ax + bx) / 2.0, (ay + by) / 2.0, bx - ax, by - ay);
        let bend = ((mx / 5700.0 * 3800.0).hypot(my / 3800.0 * 5700.0)).powi(3) / (5700.0 * 3800.0);
        let far = bend / dx.hypot(dy);
        ((ax, ay), arc(mx - dy * far, my + dx * far, true))
    };
    let plate: Round = (0..n).map(wall).collect();
    let plate = Body::new(round_prism(&plate, &[], 0.0, 3400.0)).unwrap();
    let level = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(1.0, 0.0, 0.0)).unwrap(), 90.0);
    let plate = plate.placed(&level).unwrap();
    let took = times_drawn(&[&ring, &plate], || close(gap(&plate, &ring).unwrap().distance, 2_289_300.0));
    assert!(took < 20.0, "{took:.1} times as long as to draw them");
}

/// The nearest two of many points of both.
fn strewn(a: &Body, b: &Body) -> f64 {
    let all = |b: &Body| {
        let drawing = b.draw(Fineness { bow: 0.05, turn: 0.2 }).unwrap();
        let points: Vec<Point3> = drawing.faces.iter().flat_map(|f| f.points.iter().copied()).collect();
        points
    };
    let (p, q) = (all(a), all(b));
    p.iter().flat_map(|p| q.iter().map(|q| p.distance(*q))).fold(f64::INFINITY, f64::min)
}

/// A random body near the origin.
fn body() -> impl Strategy<Value = Body> {
    let sharp = proptest::collection::vec(10.0..40.0f64, 3..8).prop_map(|r| prism(&star(&r), &[], -10.0, 20.0));
    let round = (5.0..30.0f64, 5.0..40.0f64).prop_map(|(r, h)| round_prism(&circle(0.0, 0.0, r), &[], 0.0, h));
    let flat = (prop_oneof![sharp, round], place()).prop_map(|(d, at)| Body::new(moved(d, &at)).ok());
    let turned = (outline(), place()).prop_map(|(r, at)| {
        let made = about_y(std::slice::from_ref::<Round>(&r), None).ok()?;
        made.body.placed(&at).ok()
    });
    prop_oneof![3 => flat, 1 => turned].prop_filter_map("no solid", |b| b)
}

proptest! {
    #![proptest_config(ProptestConfig { max_global_rejects: 20_000, ..ProptestConfig::with_cases(40) })]

    /// No two points strewn over the bodies are nearer, and the gap is at least as wide as the room left between them.
    #[test]
    fn no_two_points_are_nearer(a in body(), b in body(), way in (0.0..6.2f64, -1.5..1.5f64), by in 0.1..100.0f64) {
        // Beside each other: their boxes along the way are `by` apart.
        let n = Vec3::new(way.1.cos() * way.0.cos(), way.1.cos() * way.0.sin(), way.1.sin());
        let level = |b: &Body, s: f64| {
            let drawing = b.draw(Fineness { bow: 0.01, turn: 0.2 }).unwrap();
            drawing.faces.iter().flat_map(|f| f.points.iter()).map(|p| p.to_vec().dot(n) * s).fold(f64::NEG_INFINITY, f64::max)
        };
        let beside = Transform::translation(n * (level(&a, 1.0) + level(&b, -1.0) + by));
        let Ok(b) = b.placed(&beside) else { return Err(TestCaseError::reject("out of model space")) };
        let found = gap(&a, &b).unwrap();
        prop_assert!(found.distance >= by - 0.03, "{found:?} for {by}");
        let near = strewn(&a, &b);
        prop_assert!(found.distance <= near + 1e-9, "{found:?} for {near}");
        let back = gap(&b, &a).unwrap();
        prop_assert!((back.distance - found.distance).abs() < 1e-6, "{found:?} {back:?}");
    }
}
