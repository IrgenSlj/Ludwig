//! Outlines carried square to a helix: what lies in them, how any plane cuts them, how they are seen and drawn. A point of one is
//! made by hand from the angle it is at and its place in the outline, and never asked of the kernel's own surface.

use crate::piped::{carried, close};
use crate::rig::{Round, arc, circle, rect, straight};
use crate::round_booleans::place;
use crate::seen_round::sees;
use crate::turns::{closed, ring};
use crate::winds_cut::{agrees, chosen, told_alike};
use ludwig_kernel::{Body, Fineness, Run, Uncarried, seen, sweep};
use ludwig_math::area::Span;
use ludwig_math::curve::Plane;
use ludwig_math::tol::Tol;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point3, Vec3};
use proptest::prelude::*;
use std::f64::consts::{PI, TAU};

/// How far the middle of a coil is from z, how far round it goes, and how much it rises for each radian.
#[derive(Clone, Copy, Debug)]
struct Coil {
    out: f64,
    angle: f64,
    climb: f64,
}

impl Coil {
    fn made(&self, rings: &[Round]) -> Result<Body, Uncarried> {
        let run = Run::Helix { center: Point3::ORIGIN, axis: Dir3::Z, angle: self.angle, climb: self.climb };
        Ok(carried(rings, Point3::new(self.out, 0.0, 0.0), &[run], Dir3::Z)?.body)
    }

    /// How long its middle is for each radian.
    fn long(&self) -> f64 {
        self.out.hypot(self.climb)
    }

    /// Where a place of the outline is at an angle: so far out to the right of the way, and so far up square to it.
    fn at(&self, angle: f64, (x, y): (f64, f64)) -> Point3 {
        let (out, round) = (Vec3::new(angle.cos(), angle.sin(), 0.0), Vec3::new(-angle.sin(), angle.cos(), 0.0));
        let up = (Vec3::new(0.0, 0.0, 1.0) * self.out - round * self.climb) * (1.0 / self.long());
        Point3::new(0.0, 0.0, self.climb * angle) + out * (self.out + x) + up * y
    }

    /// The view from a way round and up, so far from the middle of the coil.
    fn eye(&self, way: f64, up: f64, from: f64) -> Frame {
        let z = Dir3::new(Vec3::new(up.cos() * way.cos(), up.cos() * way.sin(), up.sin())).unwrap();
        let middle = Point3::new(0.0, 0.0, 0.5 * self.climb * self.angle);
        Frame::new(middle + z * from, z, Dir3::new(Vec3::new(-way.sin(), way.cos(), 0.0)))
    }
}

/// How finely a coil is drawn for the rays that look at it.
const SEEN: Fineness = Fineness { bow: 2e-3, turn: 0.1 };

/// Outlines about a unit wide each way of the coil's middle.
fn bar() -> impl Strategy<Value = Round> {
    let sizes = (0.3..1.0_f64, 0.3..1.0_f64, -0.4..0.4_f64, -0.4..0.4_f64);
    (sizes, 0u8..4).prop_map(|((w, h, x, y), kind)| match kind {
        0 => straight(&rect(x - w, y - h, x + w, y + h)),
        1 => straight(&vec![(x - w, y - h), (x + w, y - 0.4 * h), (x + 0.2 * w, y + h)]),
        2 => circle(x, y, w),
        _ => vec![((x - w, y), Span::Line), ((x + w, y), arc(x, y, true))],
    })
}

/// A coil whose turns clear each other and its axis, for outlines no more than a unit and a half from its middle.
fn coil() -> impl Strategy<Value = Coil> {
    (2.0..6.0_f64, 0.2..9.0_f64, 3.6..9.0_f64, any::<bool>()).prop_map(|(out, angle, pitch, down)| Coil {
        out,
        angle,
        climb: pitch * out.hypot(1.5) / out / TAU * if down { -1.0 } else { 1.0 },
    })
}

/// A level cut 0.05 mm over the lowest point of a round coil: a sliver thinner than half a millimetre. The second spot lies 0.00001 mm
/// outside of it, as reckoned from the coil's own angle there (found by chance, 2026-12-30).
#[test]
fn a_spot_on_the_rim_of_a_thin_cut_is_no_fault_of_the_cut() {
    let c = Coil { out: 3.774438200625754, angle: 1.9222618905393691, climb: 0.7473713811816337 };
    let r = circle(0.3874925165696996, -0.2975543986128269, 0.5358587624424716);
    let body = c.made(&[r]).unwrap();
    let b = body.bounds();
    let p = Plane::new(b.min.lerp(b.max, 0.02), Dir3::Z);
    told_alike(&body, &p, [b.min, b.max], &[(0.0, 0.0), (0.4009914989831656, 0.11587992413902716)]).unwrap();
}

/// The edge between the end of a coil and its twisted under side: that side looks away from the eye at the edge's middle and
/// towards it farther out, so there the edge shows (found by chance, 2026-12-30).
#[test]
fn an_edge_of_a_twisted_side_shows_from_where_the_side_turns_to_the_eye() {
    let r = straight(&vec![
        (-1.066089833617708, -1.1955524765656338),
        (0.6196237345476695, -0.6603183414755485),
        (-0.05466169271848145, 0.5885613070679843),
    ]);
    let c = Coil { out: 4.782280573557998, angle: 3.7062710790653886, climb: -1.2439697714117726 };
    let own = c.eye(1.8860934201746993, -0.3516159030288788, 30.0);
    let told = || format!("{c:?}");
    sees(&c.made(&[r]).unwrap(), &Transform::IDENTITY, &own, &own, SEEN, &|_| false, &told).unwrap();
}

proptest! {
    #![proptest_config(ProptestConfig { max_global_rejects: 20_000, ..ProptestConfig::with_cases(64) })]

    #[test]
    fn a_coil_holds_its_outline_times_the_way_of_its_middle(r in bar(), c in coil(), place in place()) {
        let body = c.made(std::slice::from_ref(&r)).unwrap();
        let flat = sweep(&[ring(&r)], &Frame::WORLD, 1.0, Tol::RESOLUTION).unwrap().body.measures();
        // Farther out it goes a longer way: what is up or down there does not.
        let long = c.long() + c.out / c.long() * flat.centroid.x;
        let own = body.measures();
        close(own.volume, flat.volume * long * c.angle, 1e-9);
        let there = body.placed(&place).unwrap().measures();
        // So far away a place is known to a billionth of a mm.
        close(there.volume, own.volume, 1e-7);
        close(there.area, own.area, 1e-7);
        prop_assert!(there.centroid.distance(place.apply_point(own.centroid)) < 1e-6);
        // In a mirror it winds the other way.
        let by = Transform::mirror(Point3::new(5.0, 0.0, 0.0), Dir3::X);
        let mirrored = body.placed(&by).unwrap().measures();
        close(mirrored.volume, own.volume, 1e-9);
        prop_assert!(mirrored.centroid.distance(by.apply_point(own.centroid)) < 1e-9);
    }

    #[test]
    fn a_point_is_inside_a_coil_as_it_is_in_its_outline(
        r in bar(), c in coil(), turn in 0.001..0.999_f64, x in -1.5..1.5_f64, y in -1.5..1.5_f64, place in place(),
    ) {
        let flat = sweep(&[ring(&r)], &Frame::WORLD, 1.0, Tol::RESOLUTION).unwrap().body;
        let is = flat.contains(Point3::new(x, y, 0.5));
        let body = c.made(&[r]).unwrap().placed(&place).unwrap();
        prop_assert_eq!(body.contains(place.apply_point(c.at(c.angle * turn, (x, y)))), is);
    }

    #[test]
    fn any_plane_cuts_out_of_a_coil_what_lies_inside(r in bar(), c in coil(), any in chosen()) {
        agrees(&c.made(&[r]).unwrap(), Dir3::Z, any)?;
    }

    #[test]
    fn a_coil_is_drawn_closed_and_near(r in bar(), c in coil(), bow in 0.005..0.2_f64) {
        let body = c.made(&[r]).unwrap();
        let (volume, m) = (closed(&body.draw(Fineness { bow, turn: 0.5 }).unwrap()), body.measures());
        prop_assert!((volume - m.volume).abs() <= 2.0 * bow * m.area, "{volume} for {}", m.volume);
    }
}

proptest! {
    #![proptest_config(ProptestConfig { max_global_rejects: 20_000, ..ProptestConfig::with_cases(24) })]

    /// From the side, from above and below, and from anywhere, some cut by the plane of the view.
    #[test]
    fn a_coil_is_seen_where_rays_say(
        r in bar(), c in coil(), way in 0.0..6.2_f64,
        up in prop_oneof![Just(0.0), Just(0.5 * PI), Just(-0.5 * PI), -1.4..1.4_f64],
        place in place(), from in prop_oneof![Just(30.0), -2.0..2.0_f64],
    ) {
        let made = c.made(std::slice::from_ref(&r)).unwrap();
        let own = c.eye(way, up, from);
        let there = Frame::new(place.apply_point(own.origin), place.apply_dir(own.z()), Some(place.apply_dir(own.x())));
        let told = || format!("{r:?} as {c:?} way {way} up {up} from {from}");
        sees(&made, &place, &own, &there, SEEN, &|_| false, &told)?;
    }
}

/// The inner side of a bar that leans with its climb is twisted: no straight line on it goes nearer to the axis than the bar does.
#[test]
fn a_leaning_side_is_drawn_as_near_as_asked() {
    let c = Coil { out: 2.0, angle: 6.5, climb: -0.7 };
    let body = c.made(&[straight(&rect(-0.36, -0.86, 0.6, 0.86))]).unwrap();
    for bow in [0.05, 0.01, 0.002] {
        let mut near = f64::MAX;
        for f in body.draw(Fineness { bow, turn: 0.1 }).unwrap().faces {
            for [a, b, c] in f.triangles.iter().map(|t| t.map(|i| f.points[i])) {
                near = [(a, b), (b, c), (c, a)]
                    .map(|(p, q)| p.lerp(q, 0.5))
                    .iter()
                    .fold(near, |n, p| n.min(p.x.hypot(p.y)));
            }
        }
        // A diagonal bows once along the way and once by the twist.
        assert!(near > 1.64 - 2.0 * bow, "{near} at {bow}");
    }
}

#[test]
#[ignore = "a measurement"]
fn how_long_a_spring_takes() {
    let eye = |x: f64, y: f64, z: f64| {
        let way = Dir3::new(Vec3::new(x, y, z)).unwrap();
        Frame::new(Point3::ORIGIN + way * 1e4, way, Dir3::new(Vec3::new(-y, x, 0.0)))
    };
    for turns in [1.0, 5.0, 20.0, 50.0] {
        let mut took = vec![];
        let mut timed = |name: &str, mut run: Box<dyn FnMut() + '_>| {
            let from = std::time::Instant::now();
            run();
            took.push(format!("{name} {:.1?}", from.elapsed()));
        };
        let c = Coil { out: 50.0, angle: turns * TAU, climb: 30.0 / TAU };
        let mut body = None;
        timed("made", Box::new(|| body = Some(c.made(&[circle(0.0, 0.0, 10.0)]).unwrap())));
        let body = body.unwrap();
        timed("measured", Box::new(|| assert!(body.measures().volume > 0.0)));
        timed("drawn", Box::new(|| drop(body.draw(Fineness { bow: 0.5, turn: 0.35 }).unwrap())));
        timed(
            "cut",
            Box::new(|| {
                let p = ludwig_math::curve::Plane::new(Point3::new(1.0, 0.0, 0.0), Dir3::X);
                drop(body.section(&p).unwrap());
            }),
        );
        timed("seen", Box::new(|| drop(seen(&[(&body, Transform::IDENTITY)], &eye(1.0, 0.4, 0.3)).unwrap())));
        println!("{turns} turns: {}", took.join(", "));
    }
}
