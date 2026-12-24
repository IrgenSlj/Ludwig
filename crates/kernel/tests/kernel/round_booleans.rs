//! Bodies with round faces made one, against shapes whose every point is known to be in or out by a formula.

use crate::rig::{self, moved, prism, rect, round_prism};
use crate::round_cuts::closed_but;
use ludwig_kernel::{Body, Draft, Fineness, Join, Joined, Refusal, join};
use ludwig_math::area::Span;
use ludwig_math::transform::Transform;
use ludwig_math::vec::{Dir3, Point2, Point3, Vec3};
use proptest::prelude::*;
use std::f64::consts::PI;

/// An upright shape: its outline in plan, and from where to where it stands.
#[derive(Clone, Copy, Debug)]
pub struct Upright {
    pub plan: Plan,
    pub z: (f64, f64),
}

#[derive(Clone, Copy, Debug)]
pub enum Plan {
    Box {
        x: (f64, f64),
        y: (f64, f64),
    },
    Pin {
        x: f64,
        y: f64,
        r: f64,
    },
    /// Part of a curved wall round a centre, in quarter turns.
    Wall {
        x: f64,
        y: f64,
        r: (f64, f64),
        from: u8,
        quarters: u8,
    },
}

fn quarter(n: u8) -> (f64, f64) {
    [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)][usize::from(n % 4)]
}

impl Upright {
    pub fn draft(&self) -> Draft {
        let (z, height) = (self.z.0, self.z.1 - self.z.0);
        match self.plan {
            Plan::Box { x, y } => prism(&rect(x.0, y.0, x.1, y.1), &[], z, height),
            Plan::Pin { x, y, r } => round_prism(&rig::circle(x, y, r), &[], z, height),
            Plan::Wall { x, y, r, from, quarters } => {
                let at = |r: f64, n: u8| (x + r * quarter(n).0, y + r * quarter(n).1);
                let to = from + quarters;
                let ring = [(at(r.1, from), rig::arc(x, y, true)), (at(r.1, to), Span::Line)];
                let back = [(at(r.0, to), rig::arc(x, y, false)), (at(r.0, from), Span::Line)];
                round_prism(&ring.into_iter().chain(back).collect(), &[], z, height)
            }
        }
    }

    /// How deep a point lies within, below 0 outside; near a corner it may say too little, and has the right sign.
    fn depth(&self, p: Point3) -> f64 {
        let between = |v: f64, (a, b): (f64, f64)| (v - a).min(b - v);
        let plan = match self.plan {
            Plan::Box { x, y } => between(p.x, x).min(between(p.y, y)),
            Plan::Pin { x, y, r } => r - Point2::new(x, y).distance(Point2::new(p.x, p.y)),
            Plan::Wall { x, y, r, from, quarters } => {
                let (dx, dy) = (p.x - x, p.y - y);
                // In the frame of its first side: how far left of that, and right of the last.
                let left = |n: u8| quarter(n).0 * dy - quarter(n).1 * dx;
                let (a, b) = (left(from), -left(from + quarters));
                between(dx.hypot(dy), r).min(if quarters <= 2 { a.min(b) } else { a.max(b) })
            }
        };
        plan.min(between(p.z, self.z))
    }
}

/// Sizes in small whole numbers, so that sides touch, line up and share their centres often.
pub fn whole() -> impl Strategy<Value = Upright> {
    let at = || (0..7i8).prop_map(f64::from);
    let long = || (1..5i8).prop_map(f64::from);
    let plan = prop_oneof![
        (at(), at(), long(), long()).prop_map(|(x, y, w, h)| Plan::Box { x: (x, x + w), y: (y, y + h) }),
        (at(), at(), long()).prop_map(|(x, y, r)| Plan::Pin { x, y, r }),
        (at(), at(), long(), long(), 0..4u8, 1..4u8).prop_map(|(x, y, r, t, from, quarters)| Plan::Wall {
            x,
            y,
            r: (r, r + t),
            from,
            quarters
        }),
    ];
    (plan, 0..4i8, 1..4i8).prop_map(|(plan, z, h)| Upright { plan, z: (f64::from(z), f64::from(z + h)) })
}

/// The same shapes with sizes that line up with nothing.
pub fn free() -> impl Strategy<Value = Upright> {
    (whole(), prop::array::uniform6(0.01..0.99f64)).prop_map(|(u, d)| {
        let pair = |(a, b): (f64, f64), i: usize| (a + d[i], b + 0.9 + d[i + 1]);
        let plan = match u.plan {
            Plan::Box { x, y } => Plan::Box { x: pair(x, 0), y: pair(y, 2) },
            Plan::Pin { x, y, r } => Plan::Pin { x: x + d[0], y: y + d[1], r: r + d[2] },
            Plan::Wall { x, y, r, from, quarters } => {
                Plan::Wall { x: x + d[0], y: y + d[1], r: pair(r, 2), from, quarters }
            }
        };
        Upright { plan, z: (u.z.0 + d[4], u.z.1 + d[5]) }
    })
}

pub fn how() -> impl Strategy<Value = Join> {
    prop_oneof![Just(Join::Union), Just(Join::Cut), Just(Join::Common)]
}

pub fn place() -> impl Strategy<Value = Transform> {
    let turned =
        ((-1.0..1.0f64, -1.0..1.0f64, 0.1..1.0f64), -180.0..180.0f64, -8e6..8e6f64).prop_map(|(a, degrees, far)| {
            let axis = Dir3::new(Vec3::new(a.0, a.1, a.2)).unwrap();
            let to = Transform::translation(Vec3::new(far, -far, 0.5 * far));
            Transform::rotation(Point3::new(3.0, 2.0, 1.0), axis, degrees).then(&to)
        });
    prop_oneof![Just(Transform::translation(Vec3::new(0.0, 0.0, 0.0))), turned]
}

/// Whether a point is in what the steps make, and how far it is from every surface of theirs.
fn known(first: &Upright, steps: &[(Upright, Join)], p: Point3) -> (bool, f64) {
    let d = first.depth(p);
    steps.iter().fold((d > 0.0, d.abs()), |(solid, near), (u, how)| {
        let d = u.depth(p);
        let solid = match how {
            Join::Union => solid || d > 0.0,
            Join::Cut => solid && d < 0.0,
            Join::Common => solid && d > 0.0,
        };
        (solid, near.min(d.abs()))
    })
}

fn volume(made: Result<Joined, Refusal>) -> Result<f64, Refusal> {
    match made {
        Ok(j) => Ok(j.body.measures().volume),
        Err(Refusal::Nothing) => Ok(0.0),
        Err(e) => Err(e),
    }
}

/// Makes the steps one after another, leaving out those refused, and looks at points all over the result.
/// The result is drawn too, and the drawing must close.
fn agrees(first: &Upright, steps: &[(Upright, Join)], place: &Transform, whole: bool) -> Result<(), TestCaseError> {
    let body = |u: &Upright| Body::new(moved(u.draft(), place)).unwrap();
    let (mut now, mut taken) = (body(first), vec![]);
    for (u, how) in steps {
        let tool = body(u);
        let all = [Join::Union, Join::Cut, Join::Common].map(|h| volume(join(&now, &tool, h)));
        for e in all.iter().filter_map(|v| v.as_ref().err()) {
            // Shapes in no special place meet a corner to a millionth of a mm once in many thousands.
            prop_assert!(matches!(e, Refusal::Unsound { .. }), "{e} after {taken:?}, with {u:?}");
            if !whole {
                return Err(TestCaseError::reject("a hair apart"));
            }
        }
        let (a, b) = (now.measures().volume, tool.measures().volume);
        let near = |x: f64, y: f64| (x - y).abs() < 1e-6 * (a + b);
        if let [Ok(union), _, Ok(common)] = &all {
            prop_assert!(
                near(union + common, a + b),
                "{union} and {common} of {a} and {b}, with {u:?} after {taken:?}"
            );
        }
        if let [_, Ok(cut), Ok(common)] = &all {
            prop_assert!(near(cut + common, a), "{cut} and {common} of {a}, with {u:?} after {taken:?}");
        }
        if let Ok(made) = join(&now, &tool, *how) {
            now = made.body;
            taken.push((*u, *how));
        }
    }
    let d = now.draw(Fineness { bow: 0.02, turn: 0.5 });
    let d = d.ok_or_else(|| TestCaseError::fail(format!("not drawn: {first:?} {taken:?}")))?;
    let (drawn, m) = (closed_but(&d, 0.02), now.measures());
    prop_assert!((drawn - m.volume).abs() < 0.02 * m.area, "{drawn} for {}, {first:?} {taken:?}", m.volume);
    for i in 0..300 {
        let t = f64::from(i);
        let p = Point3::new(
            (t * 0.618_034).fract() * 14.0 - 2.0,
            (t * 0.754_878).fract() * 14.0 - 2.0,
            (t * 0.569_84).fract() * 8.0,
        );
        let (want, near) = known(first, &taken, p);
        if near > 1e-2 {
            prop_assert_eq!(now.contains(place.apply_point(p)), Some(want), "at {:?} of {:?} {:?}", p, first, taken);
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    /// Shapes that touch, line up and share centres: what is made is right, and only what is no solid is refused.
    #[test]
    fn round_shapes_in_whole_numbers(first in whole(), steps in prop::collection::vec((whole(), how()), 1..5), place in place()) {
        agrees(&first, &steps, &place, true)?;
    }

    /// Shapes in whole numbers, each a few millionths of a mm off its place and as little out of true: what is made still
    /// adds up, and the rest is refused by name.
    #[test]
    fn round_shapes_a_hair_off_are_never_wrong(
        first in whole(), place in place(),
        steps in prop::collection::vec((whole(), how(), prop::array::uniform4(-3.0..3.0f64)), 1..4),
    ) {
        let mut now = Body::new(moved(first.draft(), &place)).unwrap();
        for (u, how, off) in &steps {
            let lean = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(1.0, off[3], off[2])).unwrap(), off[3] * 1e-4);
            let hair = lean.then(&Transform::translation(Vec3::new(off[0], off[1], off[2]) * 1e-6)).then(&place);
            let tool = Body::new(moved(u.draft(), &hair)).unwrap();
            let all = [Join::Union, Join::Cut, Join::Common].map(|h| volume(join(&now, &tool, h)));
            let (a, b) = (now.measures().volume, tool.measures().volume);
            if let [Ok(union), _, Ok(common)] = &all {
                prop_assert!((union + common - a - b).abs() < 1e-2, "{union} and {common} of {a} and {b}");
            }
            if let [_, Ok(cut), Ok(common)] = &all {
                prop_assert!((cut + common - a).abs() < 1e-2, "{cut} and {common} of {a}");
            }
            if let Ok(made) = join(&now, &tool, *how) {
                now = made.body;
            }
        }
    }

    /// Shapes in no special place are never refused.
    #[test]
    fn round_shapes_anywhere(first in free(), steps in prop::collection::vec((free(), how()), 1..5), place in place()) {
        agrees(&first, &steps, &place, false)?;
    }
}

/// The area left of `x` under a circle's upper half, from its middle.
fn under(r: f64, x: f64) -> f64 {
    0.5 * (x * (r * r - x * x).sqrt() + r * r * (x / r).asin())
}

/// A round column with a slot cut into its head, and one with a side cut flat.
#[test]
fn a_round_column_cut_square() {
    let column = Body::new(round_prism(&rig::circle(0.0, 0.0, 200.0), &[], 0.0, 3000.0)).unwrap();
    let near =
        |b: &Body, want: f64| assert!((b.measures().volume / want - 1.0).abs() < 1e-12, "{want}: {:?}", b.measures());
    let whole = PI * 200.0 * 200.0;
    let slot = Body::new(prism(&rect(-300.0, -60.0, 300.0, 60.0), &[], 2700.0, 400.0)).unwrap();
    let slotted = join(&column, &slot, Join::Cut).unwrap().body;
    near(&slotted, whole * 3000.0 - 4.0 * under(200.0, 60.0) * 300.0);
    assert_eq!((slotted.genus(), slotted.solids()), (0, 1));
    let side = Body::new(prism(&rect(120.0, -300.0, 300.0, 300.0), &[], -10.0, 4000.0)).unwrap();
    near(&join(&column, &side, Join::Cut).unwrap().body, (0.5 * whole + 2.0 * under(200.0, 120.0)) * 3000.0);
    // The slot's walls, then the floor and the two halves of the round side, all still round or flat where they were.
    assert_eq!(slotted.counts().faces, 2 + 1 + 2 + 3);
}

/// A quarter of a round wall 300 thick with a door and a window, square to it.
#[test]
fn a_curved_wall_with_openings() {
    let wall =
        Upright { plan: Plan::Wall { x: 0.0, y: 0.0, r: (4850.0, 5150.0), from: 0, quarters: 1 }, z: (0.0, 3000.0) };
    let mut now = Body::new(wall.draft()).unwrap();
    let mut want = 0.25 * PI * (5150.0f64.powi(2) - 4850.0f64.powi(2)) * 3000.0;
    for (degrees, z, height, wide) in [(25.0, 0.0, 2100.0, 900.0), (60.0, 900.0, 1200.0, 1500.0)] {
        let tool = prism(&rect(4000.0, -0.5 * wide, 6000.0, 0.5 * wide), &[], z, height);
        let tool = Body::new(moved(tool, &Transform::rotation(Point3::ORIGIN, Dir3::Z, degrees))).unwrap();
        now = join(&now, &tool, Join::Cut).unwrap().body;
        want -= 2.0 * (under(5150.0, 0.5 * wide) - under(4850.0, 0.5 * wide)) * height;
    }
    let m = now.measures();
    assert!((m.volume / want - 1.0).abs() < 1e-12, "{} for {want}", m.volume);
    // The door is a notch from below, which leaves the foot in two; the window is a way through.
    assert_eq!((now.genus(), now.counts().shells, now.counts().faces), (1, 1, 6 + 1 + 3 + 4));
}

/// Every way two bodies are put together and turned, so that no answer hangs on rounding.
fn everywhere(a: Draft, b: Draft, look: impl Fn(&dyn Fn(Join) -> Result<Body, Refusal>, usize)) {
    for i in 0..60usize {
        let t = i as f64;
        let axis = Dir3::new(Vec3::new((t * 1.7).sin(), (t * 2.3).cos(), 0.4)).unwrap();
        let far = Transform::translation(Vec3::new(t * 1e5, -t * 7e4, 3.0 * t));
        let by = Transform::rotation(Point3::ORIGIN, axis, t * 13.7).then(&far);
        let [a, b] = [&a, &b].map(|d| Body::new(moved(d.clone(), &by)).unwrap());
        look(&|how| join(&a, &b, how).map(|j| j.body), i);
    }
}

fn pin(x: f64, y: f64, r: f64, z: f64, height: f64) -> Draft {
    round_prism(&rig::circle(x, y, r), &[], z, height)
}

fn is(made: Result<Body, Refusal>, volume: f64, faces: usize, genus: usize, what: &str) {
    let b = made.unwrap_or_else(|e| panic!("{what}: {e}"));
    assert!((b.measures().volume - volume).abs() < 1e-5, "{what}: {} for {volume}", b.measures().volume);
    assert_eq!((b.counts().faces, b.genus()), (faces, genus), "{what}");
}

#[test]
fn a_pin_fills_its_hole_and_a_plug_its_own() {
    let plate = |hole| round_prism(&rig::straight(&rect(0.0, 0.0, 100.0, 60.0)), &[hole], 0.0, 8.0);
    let (whole, disc) = (100.0 * 60.0 * 8.0, 100.0 * PI);
    let hole = rig::circle(50.0, 30.0, 10.0);
    // As long as the plate is thick, its ends stay faces of their own; a longer one stands out on both sides.
    everywhere(plate(hole.clone()), pin(50.0, 30.0, 10.0, 0.0, 8.0), |made, i| {
        is(made(Join::Union), whole, 8, 0, &format!("a pin, turn {i}"));
        assert_eq!(made(Join::Common), Err(Refusal::Nothing), "turn {i}");
        is(made(Join::Cut), whole - 8.0 * disc, 8, 1, &format!("cut, turn {i}"));
    });
    everywhere(plate(hole), pin(50.0, 30.0, 10.0, -5.0, 18.0), |made, i| {
        is(made(Join::Union), whole + 10.0 * disc, 6 + 6, 0, &format!("a long pin, turn {i}"));
    });
    // A lens between two arcs of radius 10 with centres 12 apart: its corners join arcs of two circles.
    let lens = vec![((0.0, -8.0), rig::arc(-6.0, 0.0, true)), ((0.0, 8.0), rig::arc(6.0, 0.0, true))];
    let lens: rig::Round = lens
        .into_iter()
        .map(|((x, y), s)| {
            (
                (x + 50.0, y + 30.0),
                match s {
                    Span::Arc { center, ccw } => rig::arc(center.x + 50.0, center.y + 30.0, ccw),
                    Span::Line => Span::Line,
                    Span::Free { .. } => unreachable!("these outlines are lines and arcs"),
                },
            )
        })
        .collect();
    everywhere(plate(lens.clone()), round_prism(&lens, &[], 0.0, 8.0), |made, i| {
        is(made(Join::Union), whole, 8, 0, &format!("a plug, turn {i}"));
    });
}

#[test]
fn round_faces_that_only_touch() {
    // As thick as the wall it stands in: it touches both sides of it along a line, and parts its top.
    // Half way along each half of the wall lies where the pin turns back.
    let wall = prism(&rect(-20.0, -10.0, 20.0, 10.0), &[], 0.0, 30.0);
    let (volume, disc) = (40.0 * 20.0 * 30.0, 100.0 * PI);
    everywhere(wall.clone(), pin(0.0, 0.0, 10.0, 0.0, 30.0), |made, i| {
        is(made(Join::Union), volume, 6, 0, &format!("flush, turn {i}"));
        is(made(Join::Common), 30.0 * disc, 4, 0, &format!("common, turn {i}"));
        // The wall in two that touch along both lines.
        assert!(matches!(made(Join::Cut), Err(Refusal::Unsound { .. })), "turn {i}");
    });
    everywhere(
        wall,
        moved(pin(0.0, 0.0, 10.0, 0.0, 40.0), &Transform::rotation(Point3::ORIGIN, Dir3::Z, 25.0)),
        |made, i| {
            is(made(Join::Union), volume + 10.0 * disc, 6 + 1 + 3, 0, &format!("a taller one, turn {i}"));
        },
    );
    // Beside each other, and one within the other's side.
    everywhere(pin(0.0, 0.0, 10.0, 0.0, 30.0), pin(9.0, 12.0, 5.0, -5.0, 40.0), |made, i| {
        is(made(Join::Cut), 30.0 * disc, 4, 0, &format!("beside, turn {i}"));
        assert_eq!(made(Join::Common), Err(Refusal::Nothing), "turn {i}");
        assert!(matches!(made(Join::Union), Err(Refusal::Unsound { .. })), "turn {i}");
    });
    everywhere(pin(0.0, 0.0, 10.0, 0.0, 30.0), pin(3.0, 4.0, 5.0, 0.0, 30.0), |made, i| {
        is(made(Join::Union), 30.0 * disc, 4, 0, &format!("within, turn {i}"));
        is(made(Join::Common), 7.5 * disc, 4, 0, &format!("within, common, turn {i}"));
    });
    // Round one axis, and not touching at all.
    everywhere(pin(0.0, 0.0, 6.0, 0.0, 30.0), pin(0.0, 0.0, 10.0, 0.0, 30.0), |made, i| {
        // Each end is the core's disc and the ring round it, by the same rule as a pin in its hole.
        is(made(Join::Union), 30.0 * disc, 6, 0, &format!("a core, turn {i}"));
        is(made(Join::Common), 10.8 * disc, 4, 0, &format!("a core, common, turn {i}"));
    });
    // A block across its rim leaves no mark there.
    everywhere(pin(0.0, 0.0, 10.0, 0.0, 30.0), prism(&rect(2.0, -20.0, 30.0, 20.0), &[], 30.0, 9.0), |made, i| {
        let left = made(Join::Cut).unwrap();
        assert_eq!((left.counts().vertices, left.counts().edges, left.counts().faces), (4, 6, 4), "turn {i}");
    });
}

/// A point half a micrometre from an edge still has a side.
#[test]
fn a_point_close_to_an_edge_has_a_side() {
    let column = Body::new(pin(0.0, 0.0, 10.0, 0.0, 30.0)).unwrap();
    let near = |r: f64, z: f64| column.contains(Point3::new(0.6 * r, 0.8 * r, z));
    let hair = 5e-4;
    assert_eq!(near(10.0 - hair, 30.0 - hair), Some(true));
    assert_eq!(near(10.0 + hair, 30.0 - hair), Some(false));
    assert_eq!(near(10.0 - hair, 30.0 + hair), Some(false));
}

/// A piece of a face 0.13 mm long and 0.003 wide, between two arcs that nearly touch at a corner of it.
#[test]
fn a_sliver_has_a_side() {
    let wall = Upright { plan: Plan::Wall { x: 1.0, y: 1.0, r: (1.0, 4.0), from: 0, quarters: 1 }, z: (0.0, 2.0) };
    let above = Upright { plan: Plan::Pin { x: 5.0, y: 5.0, r: 3.0 }, z: (2.0, 3.0) };
    let block = Upright { plan: Plan::Box { x: (1.0, 5.0), y: (2.0, 3.0) }, z: (1.0, 2.0) };
    let turned = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(0.3, 0.5, 0.7)).unwrap(), 77.0);
    for place in [Transform::translation(Vec3::new(0.0, 0.0, 0.0)), turned] {
        let steps = [(above, Join::Union), (block, Join::Union)];
        agrees(&wall, &steps, &place, true).unwrap();
        let two = join(
            &Body::new(moved(wall.draft(), &place)).unwrap(),
            &Body::new(moved(above.draft(), &place)).unwrap(),
            Join::Union,
        );
        assert!(join(&two.unwrap().body, &Body::new(moved(block.draft(), &place)).unwrap(), Join::Union).is_ok());
    }
}

/// A box whose corner stands four millionths of a mm outside a pin, which the random test above found. The piece between
/// them is too narrow for a side of its own: the corner is taken to be on the pin.
#[test]
fn a_corner_a_hair_off_a_pin_is_joined() {
    let first = Upright {
        plan: Plan::Pin { x: 6.380_459_238_773_806, y: 0.593_251_836_217_692_6, r: 1.053_160_100_943_759_2 },
        z: (0.01, 3.01),
    };
    let wall = Plan::Wall {
        x: 3.917_447_637_544_552,
        y: 0.811_810_486_441_991_8,
        r: (1.01, 3.569_232_038_612_406_6),
        from: 1,
        quarters: 3,
    };
    let block = Plan::Box { x: (3.01, 7.402_753_059_743_743), y: (0.340_132_766_190_277_7, 1.91) };
    let [first, wall, block] =
        [first, Upright { plan: wall, z: (0.756_465_423_151_996_5, 1.01) }, Upright { plan: block, z: (0.01, 1.01) }]
            .map(|u| Body::new(u.draft()).unwrap());
    let both = join(&first, &wall, Join::Union).unwrap().body;
    near_a_corner(&both, &block, 4e-6).unwrap();
}

/// Two bodies with a corner of the second `gap` from the face of the first: what they make together and what they have in common
/// add up to the two. Cut away, the second leaves a solid too, or within a hair of the face one that touches itself there.
fn near_a_corner(one: &Body, two: &Body, gap: f64) -> Result<(), String> {
    let of = |b: &Body| b.measures().volume;
    let made = |how| join(one, two, how).map(|j| of(&j.body));
    let (all, common) = (made(Join::Union), made(Join::Common));
    let (all, common) = (all.map_err(|e| format!("together: {e}"))?, common.map_err(|e| format!("in common: {e}"))?);
    let cut = match made(Join::Cut) {
        Err(Refusal::Unsound { .. }) if gap.abs() < 2e-5 => of(one) - common,
        cut => cut.map_err(|e| format!("cut: {e}"))?,
    };
    let off = (all + common - of(one) - of(two)).abs().max((cut + common - of(one)).abs());
    if off < 1e-3 { Ok(()) } else { Err(format!("{off} mm³ off")) }
}

/// However near a corner stands to a round face, inside it or outside.
#[test]
fn a_corner_at_any_distance_from_a_pin_joins() {
    let pin = Body::new(pin(0.0, 0.0, 10.0, 0.0, 30.0)).unwrap();
    let mut refused = vec![];
    for k in 0..=60 {
        let gap = 1e-7 * 10f64.powf(0.1 * f64::from(k));
        for gap in [gap, -gap] {
            for (x, y) in [(0.6, 0.8), (0.28, 0.96)].map(|(x, y)| (x * (10.0 + gap), y * (10.0 + gap))) {
                let block = Body::new(prism(&rect(x - 25.0, y - 25.0, x, y), &[], 5.0, 20.0)).unwrap();
                if let Err(why) = near_a_corner(&pin, &block, gap) {
                    refused.push(format!("{gap:e} from the pin at {x:.1}, {why}"));
                }
            }
        }
    }
    assert!(refused.is_empty(), "{refused:#?}");
}
