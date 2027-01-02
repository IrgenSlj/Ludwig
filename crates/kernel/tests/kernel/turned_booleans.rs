//! Bodies with cones, balls and rings made one, against shapes whose every point is known to be in or out by a formula.

use crate::rig::{arc, circle, moved, prism, rect, straight};
use crate::round_booleans::{how, place};
use crate::round_cuts::closed_but;
use crate::turns::{half, ring};
use ludwig_kernel::{Body, Fault, Fineness, Join, Refusal, join, turn};
use ludwig_math::area::Span;
use ludwig_math::tol::Tol;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point2, Point3, Vec3};
use proptest::prelude::*;
use std::f64::consts::PI;

/// A shape round the z axis, or one cut square.
#[derive(Clone, Copy, Debug)]
enum Shape {
    /// From one height and width to another; either may be a tip.
    Cone {
        z: (f64, f64),
        r: (f64, f64),
    },
    Ball {
        z: f64,
        r: f64,
    },
    /// Its middle line and how thick it is, `r` the less.
    Ring {
        z: f64,
        wide: f64,
        r: f64,
    },
    /// All that lies on one side of a plane through the axis, or between two heights.
    Side {
        degrees: f64,
    },
    Slab {
        z: (f64, f64),
    },
    /// An upright block anywhere.
    Block {
        x: (f64, f64),
        y: (f64, f64),
        z: (f64, f64),
    },
}

/// Farther than any shape reaches.
const FAR: f64 = 60.0;

impl Shape {
    /// The same, wider or thicker by a hair; a tip stays one.
    fn grown(self, by: f64) -> Self {
        let wider = |r: f64| if r > 0.0 { r + by } else { r };
        match self {
            Shape::Cone { z, r } => Shape::Cone { z, r: (wider(r.0), wider(r.1)) },
            Shape::Ball { z, r } => Shape::Ball { z, r: r + by },
            Shape::Ring { z, wide, r } => Shape::Ring { z, wide, r: r + by },
            Shape::Side { degrees } => Shape::Side { degrees: degrees + by },
            Shape::Slab { z } => Shape::Slab { z: (z.0, z.1 + by) },
            Shape::Block { x, y, z } => {
                let wide = |(from, to): (f64, f64)| (from - by, to + by);
                Shape::Block { x: wide(x), y: wide(y), z: wide(z) }
            }
        }
    }

    fn body(&self, by: &Transform) -> Body {
        let turned = |r: crate::rig::Round| {
            let frame = Frame::new(by.apply_point(Point3::ORIGIN), by.apply_dir(-Dir3::Y), Some(by.apply_dir(Dir3::X)));
            let axis = [Point2::ORIGIN, Point2::new(0.0, 1.0)];
            turn(&[ring(&r)], &frame, axis, None, Tol::RESOLUTION).unwrap().body
        };
        let block = |x: (f64, f64), y: (f64, f64), z: (f64, f64)| prism(&rect(x.0, y.0, x.1, y.1), &[], z.0, z.1 - z.0);
        let all = (-FAR, FAR);
        match *self {
            Shape::Cone { z, r } => {
                let mut outline = vec![(0.0, z.0), (r.0, z.0), (r.1, z.1), (0.0, z.1)];
                outline.dedup();
                turned(straight(&outline))
            }
            Shape::Ball { z, r } => turned(half(r, z)),
            Shape::Ring { z, wide, r } => turned(circle(wide, z, r)),
            Shape::Side { degrees } => {
                let round = Transform::rotation(Point3::ORIGIN, Dir3::Z, degrees);
                Body::new(moved(block((0.0, FAR), all, all), &round.then(by))).unwrap()
            }
            Shape::Slab { z } => Body::new(moved(block(all, all, z), by)).unwrap(),
            Shape::Block { x, y, z } => Body::new(moved(block(x, y, z), by)).unwrap(),
        }
    }

    /// How deep a point lies within, below 0 outside: never too much, and of the right sign.
    fn depth(&self, p: Point3) -> f64 {
        let between = |v: f64, (a, b): (f64, f64)| (v - a).min(b - v);
        let out = p.x.hypot(p.y);
        match *self {
            Shape::Cone { z, r } => {
                let slope = (r.1 - r.0) / (z.1 - z.0);
                between(p.z, z).min((r.0 + slope * (p.z - z.0) - out) / 1.0f64.hypot(slope))
            }
            Shape::Ball { z, r } => r - out.hypot(p.z - z),
            Shape::Ring { z, wide, r } => r - (out - wide).hypot(p.z - z),
            Shape::Side { degrees } => p.x * degrees.to_radians().cos() + p.y * degrees.to_radians().sin(),
            Shape::Slab { z } => between(p.z, z),
            Shape::Block { x, y, z } => between(p.x, x).min(between(p.y, y)).min(between(p.z, z)),
        }
    }
}

/// In small whole numbers, so that circles, tips and flat ends fall together often.
fn whole() -> impl Strategy<Value = Shape> {
    let n = |r: std::ops::Range<i8>| r.prop_map(f64::from);
    prop_oneof![
        (n(0..6), n(1..5), n(0..6), n(0..6)).prop_filter_map("a line", |(z, h, a, b)| {
            (a > 0.0 || b > 0.0).then_some(Shape::Cone { z: (z, z + h), r: (a, b) })
        }),
        (n(0..8), n(1..6)).prop_map(|(z, r)| Shape::Ball { z, r }),
        (n(0..8), n(1..4), n(1..4)).prop_map(|(z, r, more)| Shape::Ring { z, wide: r + more, r }),
        (0..8u8).prop_map(|k| Shape::Side { degrees: 45.0 * f64::from(k) }),
        (n(0..8), n(1..5)).prop_map(|(z, h)| Shape::Slab { z: (z, z + h) }),
    ]
}

/// The same with sizes that line up with nothing.
fn free() -> impl Strategy<Value = Shape> {
    (whole(), prop::array::uniform4(0.05..0.95f64)).prop_map(|(s, d)| match s {
        Shape::Cone { z, r } => {
            let wider = |r: f64, by: f64| if r > 0.0 { r + by } else { r };
            Shape::Cone { z: (z.0 + d[0], z.1 + d[1] + 1.0), r: (wider(r.0, d[2]), wider(r.1, d[3])) }
        }
        Shape::Ball { z, r } => Shape::Ball { z: z + d[0], r: r + d[1] },
        Shape::Ring { z, wide, r } => Shape::Ring { z: z + d[0], wide: wide + d[1] + 1.0, r: r + d[2] },
        Shape::Side { degrees } => Shape::Side { degrees: degrees + 40.0 * d[0] },
        Shape::Slab { z } => Shape::Slab { z: (z.0 + d[0], z.1 + d[1] + 1.0) },
        block => block,
    })
}

fn block() -> impl Strategy<Value = Shape> {
    let n = |r: std::ops::Range<i8>| r.prop_map(f64::from);
    (n(-6..6), n(-6..6), n(0..8), n(1..6), n(1..6), n(1..5)).prop_map(|(x, y, z, a, b, c)| Shape::Block {
        x: (x, x + a),
        y: (y, y + b),
        z: (z, z + c),
    })
}

/// How far a volume may be out, mm³: an edge as long as 50 mm may lie the resolution off each of its faces, some mm from where
/// the volume is counted from.
const STRIP: f64 = 2e-4;

fn volume(made: Result<ludwig_kernel::Joined, Refusal>) -> Result<f64, Refusal> {
    match made {
        Ok(j) => Ok(j.body.measures().volume),
        Err(Refusal::Nothing) => Ok(0.0),
        Err(e) => Err(e),
    }
}

/// What is left touches itself in a point or along a line; an open or folded body would be a fault of ours.
fn touches(e: &Refusal) -> bool {
    use Fault::{Crowded, Meet, Pinched, Twice};
    matches!(e, Refusal::Unsound { fault: Meet { .. } | Pinched { .. } | Twice { .. } | Crowded { .. }, .. })
}

/// A round face is left with more than four sides.
fn patch(e: &Refusal) -> bool {
    matches!(e, Refusal::Unsound { fault: Fault::Patch { .. }, .. })
}

/// Makes the steps one after another, leaving out those refused for a reason `may` allows. What is made adds up, holds the points
/// it should, and its drawing closes.
fn agrees(
    first: &Shape,
    steps: &[(Shape, Join)],
    place: &Transform,
    may: impl Fn(&Refusal) -> bool,
) -> Result<usize, TestCaseError> {
    let (mut now, mut taken) = (first.body(place), vec![]);
    for (u, how) in steps {
        let tool = u.body(place);
        let ways = [Join::Union, Join::Cut, Join::Common];
        let all = ways.map(|h| volume(join(&now, &tool, h)));
        for (e, h) in all.iter().zip(ways).filter_map(|(v, h)| Some((v.as_ref().err()?, h))) {
            // By chance a rim may touch a side, a corner lie on two parts a hair apart, or an edge go through the one point where a ball
            // stands on a block: then a tool a hair smaller or larger doesn't.
            let passes = |by: f64| volume(join(&now, &u.grown(by).body(place), h)).map_or_else(|e| may(&e), |_| true);
            let near = touches(e) || matches!(e, Refusal::Unclear { .. } | Refusal::Open { .. });
            let chance = || near && passes(1e-4) && passes(-1e-4);
            prop_assert!(may(e) || chance(), "{e}: {first:?} after {taken:?}, with {u:?}");
        }
        let (a, b) = (now.measures().volume, tool.measures().volume);
        // A face of some square mm that lies a hundredth of the resolution off, kilometres from the origin, is right.
        let near = |x: f64, y: f64| (x - y).abs() < 1e-8 * (a + b) + STRIP;
        if let [Ok(union), _, Ok(common)] = &all {
            prop_assert!(near(union + common, a + b), "{union}, {common} of {a}, {b}: {first:?} {taken:?} {u:?}");
        }
        if let [_, Ok(cut), Ok(common)] = &all {
            prop_assert!(near(cut + common, a), "{cut} and {common} of {a}: {first:?} {taken:?} {u:?}");
        }
        if let Ok(made) = join(&now, &tool, *how) {
            now = made.body;
            taken.push((*u, *how));
        }
    }
    let d = now.draw(Fineness { bow: 0.02, turn: 0.5 });
    let d = d.ok_or_else(|| TestCaseError::fail(format!("not drawn: {first:?} {taken:?}")))?;
    let (drawn, m) = (closed_but(&d, 0.02), now.measures());
    // A ball bows both ways at once.
    prop_assert!((drawn - m.volume).abs() < 0.04 * m.area, "{drawn} for {}, {first:?} {taken:?}", m.volume);
    for i in 0..200 {
        let t = f64::from(i);
        let at = |step: f64, wide: f64| (t * step).fract() * wide;
        let p = Point3::new(at(0.618_034, 16.0) - 8.0, at(0.754_878, 16.0) - 8.0, at(0.569_84, 18.0) - 5.0);
        let (mut want, mut near) = (first.depth(p) > 0.0, first.depth(p).abs());
        for (u, how) in &taken {
            let d = u.depth(p);
            near = near.min(d.abs());
            want = match how {
                Join::Union => want || d > 0.0,
                Join::Cut => want && d < 0.0,
                Join::Common => want && d > 0.0,
            };
        }
        if near > 1e-2 {
            prop_assert_eq!(now.contains(place.apply_point(p)), Some(want), "at {:?} of {:?} {:?}", p, first, taken);
        }
    }
    Ok(taken.len())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    /// Shapes about one axis in no special place, cut level and through it: none is refused, but for two wedges that touch
    /// along the axis alone, for a round face left with more than four sides, and for a touch by chance.
    #[test]
    fn turned_shapes_anywhere(first in free(), steps in prop::collection::vec((free(), how()), 1..4), place in place()) {
        let side = |s: &Shape| matches!(s, Shape::Side { .. });
        let wedges = steps.iter().filter(|(s, _)| side(s)).count() + usize::from(side(&first)) > 1;
        agrees(&first, &steps, &place, |e| patch(e) || wedges && touches(e))?;
    }

    /// In whole numbers, where circles fall together and surfaces touch: right, or no solid.
    #[test]
    fn turned_shapes_in_whole_numbers(first in whole(), steps in prop::collection::vec((whole(), how()), 1..4), place in place()) {
        agrees(&first, &steps, &place, |e| patch(e) || touches(e))?;
    }

    /// Upright blocks beside, on and across them: made right, or refused by name.
    #[test]
    fn blocks_and_turned_shapes(first in whole(), steps in prop::collection::vec((block(), how()), 1..4), place in place()) {
        agrees(&first, &steps, &place, |e| patch(e) || touches(e) || matches!(e, Refusal::Slanting { .. }))?;
    }
}

/// A narrow wedge under a plate, hollowed by a cone with its tip in the wedge: close to the tip the cone's face is narrow, then goes
/// far round. A side of a triangle from there to the tip leaves the face.
#[test]
fn a_cone_narrow_at_its_tip_and_wide_above_is_drawn() {
    let wedge = Shape::Side { degrees: 2.0 };
    let steps =
        [(Shape::Slab { z: (1.05, 3.05) }, Join::Union), (Shape::Cone { z: (0.05, 2.05), r: (0.0, 1.05) }, Join::Cut)];
    assert_eq!(agrees(&wedge, &steps, &Transform::IDENTITY, |_| false).unwrap(), 2);
}

/// A cone hollowed from below by another with its tip inside it or under it, in a wedge: what is left of its face.
#[test]
fn a_cone_hollowed_by_another_in_a_wedge_is_drawn() {
    let cone = |z, r| Shape::Cone { z, r };
    let wedge = Shape::Side { degrees: 148.93475750896835 };
    let steps = [
        (cone((4.05, 6.797786773284179), (1.05, 2.904210175247445)), Join::Union),
        (cone((3.573062911980993, 7.884004049669454), (0.0, 4.05)), Join::Cut),
    ];
    assert_eq!(agrees(&wedge, &steps, &Transform::IDENTITY, |_| false).unwrap(), 2);
}

/// The same with a narrow wedge joined to a cone on its tip, and one on its base taken away.
#[test]
fn a_cone_on_its_tip_cut_by_one_on_its_base_is_drawn() {
    let cone = |z, r| Shape::Cone { z, r };
    let steps = [
        (Shape::Side { degrees: 2.0 }, Join::Union),
        (cone((3.05, 5.939992381474889), (4.7164749131477395, 0.0)), Join::Cut),
    ];
    assert_eq!(
        agrees(&cone((2.05, 5.712988848287499), (0.0, 3.808827779763366)), &steps, &Transform::IDENTITY, |_| false)
            .unwrap(),
        2
    );
}

/// Two blocks beside each other with one side in common, which cuts a flat cone in a steep curve: the second goes on along the curve
/// that the first has left.
#[test]
fn a_steep_cut_goes_on_along_one_that_is_there() {
    let cone = Shape::Cone { z: (2.0, 3.0), r: (1.0, 5.0) };
    let block = |x, y| (Shape::Block { x, y, z: (0.0, 3.0) }, Join::Union);
    for far in [-2.0, -1.0] {
        let steps = [block((-6.0, -2.0), (1.0, 3.0)), block((-3.0, far), (-1.0, 2.0))];
        assert_eq!(agrees(&cone, &steps, &Transform::IDENTITY, |_| false).unwrap(), 2);
    }
}

/// The mark a ball left in a flat side, and a pin whose axis lies in that side: the mark goes over the axis from one side of the
/// pin to the other.
#[test]
fn a_pin_goes_through_an_arc_that_crosses_its_axis() {
    let side = Shape::Side { degrees: 225.0 };
    for (r, top) in [(2.0, 5.0), (2.0, 7.0), (3.5, 6.0), (4.9, 4.0)] {
        let pin = Shape::Cone { z: (1.0, top), r: (r, r) };
        for how in [Join::Union, Join::Cut, Join::Common] {
            let steps = [(side, Join::Union), (side, Join::Common), (pin, how)];
            assert_eq!(agrees(&Shape::Ball { z: 0.0, r: 5.0 }, &steps, &Transform::IDENTITY, |_| false).unwrap(), 3);
        }
    }
}

fn near(b: &Body, want: f64) {
    let v = b.measures().volume;
    assert!((v / want - 1.0).abs() < 1e-12, "{v} for {want}");
}

/// A round top 30 thick with its lower edge rounded, on four square legs and on four round ones.
#[test]
fn a_table_with_a_rounded_edge_stands_on_its_legs() {
    let top = vec![
        ((0.0, 700.0), Span::Line),
        ((490.0, 700.0), arc(490.0, 710.0, true)),
        ((500.0, 710.0), Span::Line),
        ((500.0, 730.0), Span::Line),
        ((0.0, 730.0), Span::Line),
    ];
    let frame = Frame::new(Point3::ORIGIN, -Dir3::Y, Some(Dir3::X));
    let top = turn(&[ring(&top)], &frame, [Point2::ORIGIN, Point2::new(0.0, 1.0)], None, Tol::RESOLUTION).unwrap().body;
    let whole = top.measures().volume;
    for round in [false, true] {
        let mut table = top.clone();
        for (x, y) in [(-280.0, -280.0), (240.0, -280.0), (240.0, 240.0), (-280.0, 240.0)] {
            let leg = if round {
                crate::rig::round_prism(&circle(x + 20.0, y + 20.0, 20.0), &[], 0.0, 700.0)
            } else {
                prism(&rect(x, y, x + 40.0, y + 40.0), &[], 0.0, 700.0)
            };
            table = join(&table, &Body::new(leg).unwrap(), Join::Union).unwrap().body;
        }
        near(&table, whole + 4.0 * 700.0 * if round { 400.0 * PI } else { 1600.0 });
        assert_eq!((table.solids(), table.genus()), (1, 0));
    }
}

/// A door's knob: a turned one stands on the door's face, and joins it on both sides.
#[test]
fn a_knob_stands_on_a_door() {
    let door = Body::new(prism(&rect(0.0, 0.0, 900.0, 40.0), &[], 0.0, 2100.0)).unwrap();
    let knob: crate::rig::Round = vec![
        ((0.0, 0.0), Span::Line),
        ((25.0, 0.0), Span::Line),
        ((10.0, 15.0), Span::Line),
        ((10.0, 40.0), arc(0.0, 40.0 + 600.0f64.sqrt(), true)),
        ((0.0, 40.0 + 600.0f64.sqrt() + 700.0f64.sqrt()), Span::Line),
    ];
    let mut now = door.clone();
    let mut want = door.measures().volume;
    for (y, out) in [(0.0, -Dir3::Y), (40.0, Dir3::Y)] {
        // The outline's own up is the way out of the door.
        let x = Dir3::X;
        let frame = Frame::new(Point3::new(830.0, y, 1000.0), Dir3::new(x.vec().cross(out.vec())).unwrap(), Some(x));
        let line = [Point2::ORIGIN, Point2::new(0.0, 1.0)];
        let knob = turn(&[ring(&knob)], &frame, line, None, Tol::RESOLUTION).unwrap().body;
        want += knob.measures().volume;
        now = join(&now, &knob, Join::Union).unwrap().body;
    }
    near(&now, want);
    assert_eq!((now.solids(), now.genus()), (1, 0));
    // A block cuts the knob beside its axis, 1 mm off the door: each slice of it loses what lies beyond a chord.
    let aside = Body::new(prism(&rect(835.0, -100.0, 900.0, -1.0), &[], 900.0, 200.0)).unwrap();
    let cut = join(&now, &aside, Join::Cut).unwrap().body;
    let (ball, middle) = (700.0f64.sqrt(), 40.0 + 600.0f64.sqrt());
    let wide = |y: f64| match y {
        y if y < 15.0 => 25.0 - y,
        y if y < 40.0 => 10.0,
        y => (700.0 - (y - middle).powi(2)).max(0.0).sqrt(),
    };
    let slice = |y: f64| {
        let (r, off) = (wide(y), 5.0);
        if r <= off { 0.0 } else { r * r * (off / r).acos() - off * ((r - off) * (r + off)).sqrt() }
    };
    let steps = 400_000;
    let step = (middle + ball - 1.0) / f64::from(steps);
    let gone: f64 = (0..steps).map(|k| slice(1.0 + (f64::from(k) + 0.5) * step) * step).sum();
    let got = now.measures().volume - cut.measures().volume;
    assert!((got - gone).abs() < 1e-3, "{got} for {gone}");
}

/// Half a ball, a quarter and an eighth, by planes through its middle; and a hole along the axis with its edge sunk.
#[test]
fn a_ball_in_parts_and_a_sunk_hole() {
    let by = Transform::translation(Vec3::new(0.0, 0.0, 0.0));
    let mut now = Shape::Ball { z: 3.0, r: 5.0 }.body(&by);
    let whole = 500.0 * PI / 3.0;
    let cuts = [Shape::Side { degrees: 20.0 }, Shape::Side { degrees: 110.0 }, Shape::Slab { z: (3.0, 20.0) }];
    for (i, cut) in cuts.into_iter().enumerate() {
        now = join(&now, &cut.body(&by), Join::Common).unwrap().body;
        near(&now, whole / f64::from(2 << i));
    }
    assert_eq!(now.counts().faces, 4);
    let plate = Body::new(prism(&rect(-20.0, -20.0, 20.0, 20.0), &[], 0.0, 10.0)).unwrap();
    let hole = Shape::Cone { z: (-1.0, 11.0), r: (3.0, 3.0) }.body(&by);
    let sink = Shape::Cone { z: (7.0, 11.0), r: (2.0, 6.0) }.body(&by);
    let made = join(&join(&plate, &hole, Join::Cut).unwrap().body, &sink, Join::Cut).unwrap().body;
    // From 3 wide at 8 to 5 at the top.
    near(&made, 16000.0 - PI * (9.0 * 8.0 + 2.0 / 3.0 * (9.0 + 15.0 + 25.0)));
    assert_eq!((made.genus(), made.counts().faces), (1, 6 + 2 + 2));
}

/// X20: on a ball the equator and a meridian have one centre, and are two circles. A corner between them stays where pieces of the
/// ball are joined again.
#[test]
fn a_corner_between_two_great_circles_stays() {
    let by = Transform::IDENTITY;
    let side = Shape::Side { degrees: 0.0 }.body(&by);
    let ball = Shape::Ball { z: 4.0, r: 5.0 }.body(&by);
    let ring = Shape::Ring { z: 6.0, wide: 5.0, r: 2.0 }.body(&by);
    let both = join(&ring, &side, Join::Union).unwrap().body;
    let all = join(&both, &ball, Join::Union).unwrap().body;
    let again = join(&all, &ball, Join::Union).unwrap().body;
    near(&again, all.measures().volume);
    near(&join(&all, &ball, Join::Common).unwrap().body, ball.measures().volume);
}

/// X21: a ball and a ring that bite a thousandth of a mm into each other meet in two circles, at two degrees. One of them lies a hair
/// from the ball's equator, and its mirror image below that is near both surfaces, but no place where they meet again.
#[test]
fn a_ball_and_a_ring_join_at_a_small_angle() {
    let by = Transform::IDENTITY;
    let (z, r, wide, thick) = (4.157053808531669, 3.3972753145311896, 5.541946300739048, 2.146416022591156);
    let ball = Shape::Ball { z, r }.body(&by);
    let ring = Shape::Ring { z: 4.243607070019589, wide, r: thick }.body(&by);
    let [both, shared] = [Join::Union, Join::Common].map(|how| join(&ball, &ring, how).unwrap().body.measures().volume);
    let whole = 4.0 / 3.0 * PI * r.powi(3) + 2.0 * PI * PI * wide * thick * thick;
    assert!((both + shared - whole).abs() < 1e-9 && shared > 0.0, "{both} and {shared} for {whole}");
    let side = Shape::Side { degrees: 2.0 }.body(&by);
    let one = join(&side, &ball, Join::Union).unwrap().body;
    // Half of each stands out of the half space.
    near(&join(&one, &ring, Join::Union).unwrap().body, FAR * 4.0 * FAR * FAR + 0.5 * both);
}

/// X22: two half spaces that look away from each other, a hundredth of a degree off one plane and less. Their outer faces cross at
/// that angle too, and in a strip at the edge each lies within the other.
#[test]
fn half_spaces_almost_in_one_plane_join() {
    let by = Transform::IDENTITY;
    let whole = 4.0 * FAR.powi(3);
    let first = 197.22686936427863;
    for second in [17.218511292663983, first - 180.01, first - 180.001, first - 179.99] {
        let sides = [first, second].map(|degrees| Shape::Side { degrees }.body(&by));
        // They share a wedge along the axis, and leave out its like across it.
        let wedge = (first - second - 180.0).abs().to_radians() * FAR.powi(3);
        for (how, want) in [(Join::Union, 2.0 * whole - wedge), (Join::Cut, whole - wedge), (Join::Common, wedge)] {
            let made = volume(join(&sides[0], &sides[1], how)).unwrap();
            assert!((made - want).abs() < 1e-8 * whole, "{second}, {how:?}: {made} for {want}");
        }
    }
}

/// Two circles that two rings meet in end above each other at a cut through the axis: neither runs from one end to the other.
#[test]
fn a_lens_of_two_rings_joins_a_half_space() {
    let by = Transform::IDENTITY;
    let first = Shape::Ring { z: 6.5, wide: 4.8, r: 1.1 }.body(&by);
    let lens = join(&first, &Shape::Ring { z: 3.3, wide: 5.4, r: 2.7 }.body(&by), Join::Common).unwrap().body;
    let side = Shape::Side { degrees: 342.0 }.body(&by);
    let all = join(&lens, &side, Join::Union).unwrap().body;
    near(&all, side.measures().volume + 0.5 * lens.measures().volume);
}

/// X23: a cap a few thousandths of a millimetre high, cut in two. Its flat side and its round one cross at so small an angle
/// that a point half way between two corners on the rim lies near both; it is still their one edge.
#[test]
fn a_cap_as_thin_as_paper_is_cut_in_two() {
    let by = Transform::IDENTITY;
    for r in [2.9, 10.0] {
        for high in [3e-5, 3e-4, 3e-3, 3e-2] {
            let ball = Shape::Ball { z: 0.0, r }.body(&by);
            let cap = join(&ball, &Shape::Slab { z: (r - high, r + 3.0) }.body(&by), Join::Common).unwrap().body;
            for degrees in [10.0, 45.0, 92.466_921_190_862_01, 200.0] {
                let side = Shape::Side { degrees }.body(&by);
                for how in [Join::Common, Join::Cut] {
                    let half = join(&cap, &side, how).unwrap_or_else(|e| panic!("{e}: {r} {high} {degrees}")).body;
                    let (v, want) = (half.measures().volume, PI * high * high * (3.0 * r - high) / 6.0);
                    assert!((v - want).abs() < 1e-9 + 1e-3 * want, "{v} for {want}: {r} {high} {degrees}");
                }
            }
        }
    }
}

/// A cone goes through a ring so near its inner equator that the edge there lies on the cone, by 0.000,002 mm. They cross at a
/// flat angle, so the line both have is four times as far from the edge: the edge stands for it.
#[test]
fn a_cone_through_the_edge_inside_a_ring() {
    let ring = Shape::Ring { z: 4.842689800532856, wide: 5.686378878684367, r: 1.6964915661469244 };
    for off in [-2e-6, -1e-6, 0.0, 1e-6, 2e-6, 8e-6] {
        let cone = Shape::Cone {
            z: (3.1740632781727425, 6.88111816030023),
            r: (4.423538434196554 + off, 3.460125812850904 + off),
        };
        for place in [Transform::IDENTITY, Transform::translation(Vec3::new(3e5, -2e5, 40.0))] {
            let (a, b) = (cone.body(&place), ring.body(&place));
            let [union, cut, common] = [Join::Union, Join::Cut, Join::Common].map(|h| volume(join(&a, &b, h)).unwrap());
            let (one, two) = (a.measures().volume, b.measures().volume);
            assert!((union + common - one - two).abs() < STRIP, "{off}: {union} and {common} of {one} and {two}");
            assert!((cut + common - one).abs() < STRIP, "{off}: {cut} and {common} of {one}");
            assert!((common - 0.797).abs() < 1e-3, "{off}: {common}");
        }
    }
}

/// One random case of `blocks_and_turned_shapes` stopped here (2026-12-31). So far from the origin a block that touches a ball is
/// parted from it by the rounding, and both stay; the next one has a corner on the two of them. It is refused by name, and
/// made where it is a hair smaller; a hair larger it cuts the ball at a slant, which is refused by name as well.
#[test]
fn a_corner_on_a_ball_and_a_block_a_hair_apart() {
    let turned = Transform::rotation(Point3::new(3.0, 2.0, 1.0), Dir3::Z, 42.897);
    let place =
        turned.then(&Transform::translation(Vec3::new(2_117_168.151_369_991, -2_117_168.15, 1_058_584.355_230_731_7)));
    let ball = Shape::Ball { z: 6.0, r: 1.0 };
    let beside = Shape::Block { x: (-1.0, 1.0), y: (-3.0, -1.0), z: (3.0, 7.0) };
    let corner = Shape::Block { x: (0.0, 1.0), y: (-4.0, -1.0), z: (4.0, 6.0) };
    let two = join(&ball.body(&place), &beside.body(&place), Join::Union).unwrap().body;
    assert_eq!(two.solids(), 2);
    let refused = join(&two, &corner.body(&place), Join::Union);
    assert!(matches!(refused, Err(Refusal::Unclear { .. })), "{refused:?}");
    let steps = [(beside, Join::Union), (corner, Join::Union)];
    assert_eq!(
        agrees(&ball, &steps, &place, |e| matches!(e, Refusal::Slanting { .. })).unwrap(),
        1,
        "the block beside it is taken, the other left out"
    );
}

/// A ring and a ball in a wedge that ends at the axis: on its flat side the ball's arc goes over the axis, so it has a part on either side.
#[test]
fn an_arc_over_the_axis_is_judged_against_a_ring() {
    let side = |degrees| Shape::Side { degrees };
    let ball = Shape::Ball { z: 2.0, r: 2.0 };
    for steps in [
        [(Shape::Ring { z: 4.0, wide: 2.0, r: 1.0 }, Join::Union), (ball, Join::Cut), (side(270.0), Join::Union)],
        [(Shape::Ring { z: 1.0, wide: 3.0, r: 2.0 }, Join::Cut), (ball, Join::Union), (side(90.0), Join::Union)],
    ] {
        assert_eq!(agrees(&side(270.0), &steps, &Transform::IDENTITY, |_| false).unwrap(), 3);
    }
}
