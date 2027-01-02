//! A round bar through a cone at any slant: a flue through a round roof, a hole in a tapered column.

use crate::cones::cone;
use crate::rig::{circle, moved, round_prism};
use crate::round_cuts::{closed_but, cut};
use crate::seen_round::sees;
use ludwig_kernel::{Body, Fineness, Join, Refusal, Surface, gap, join};
use ludwig_math::curve::Plane;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point3, Vec3};
use proptest::prelude::*;
use std::f64::consts::PI;

/// A bar about z, its seams turned by `seam`, leaned by `lean` about x, both in degrees, and set to go through a point.
#[derive(Clone, Copy, Debug)]
struct Bar {
    r: f64,
    half: f64,
    seam: f64,
    lean: f64,
    at: [f64; 3],
}

impl Bar {
    fn by(&self) -> Transform {
        Transform::rotation(Point3::ORIGIN, Dir3::Z, self.seam)
            .then(&Transform::rotation(Point3::ORIGIN, Dir3::X, self.lean))
            .then(&Transform::translation(Vec3::new(self.at[0], self.at[1], self.at[2])))
    }

    fn body(&self) -> Body {
        let flat = round_prism(&circle(0.0, 0.0, self.r), &[], -self.half, 2.0 * self.half);
        Body::new(moved(flat, &self.by())).unwrap()
    }

    fn volume(&self) -> f64 {
        PI * self.r * self.r * 2.0 * self.half
    }

    /// How much of it lies within a cone that stands on the ground, by lines along the bar: `n` rings of them, twice as many to a ring.
    fn within(&self, [r, top, high]: [f64; 3], n: i32) -> f64 {
        let (by, m) = (self.by(), 2 * n);
        let line = |i: i32, k: i32| {
            let out = self.r * ((f64::from(i) + 0.5) / f64::from(n)).sqrt();
            let angle = (f64::from(k) + 0.5) * 2.0 * PI / f64::from(m);
            let [a, b] =
                [-1.0, 1.0].map(|s| by.apply_point(Point3::new(out * angle.cos(), out * angle.sin(), s * self.half)));
            chord([a, b], [r, top, high])
        };
        let sum: f64 = (0..n).flat_map(|i| (0..m).map(move |k| (i, k))).map(|(i, k)| line(i, k)).sum();
        sum * PI * self.r * self.r / f64::from(n * m)
    }
}

/// How much of a line lies within the cone: between its ends' planes, where the line is no farther from the axis than the side.
fn chord([a, b]: [Point3; 2], [r, top, high]: [f64; 3]) -> f64 {
    let (d, lean) = (b - a, (top - r) / high);
    let ends = [-a.z / d.z, (high - a.z) / d.z];
    let (low, up) = match d.z == 0.0 {
        true if a.z < 0.0 || a.z > high => return 0.0,
        true => (0.0, 1.0),
        false => (ends[0].min(ends[1]).max(0.0), ends[0].max(ends[1]).min(1.0)),
    };
    let wide = r + lean * a.z;
    let square = d.x * d.x + d.y * d.y - (lean * d.z).powi(2);
    let half = a.x * d.x + a.y * d.y - wide * lean * d.z;
    let under = half * half - square * (a.x * a.x + a.y * a.y - wide * wide);
    let roots = [-1.0, 1.0].map(|s| (-half + s * under.max(0.0).sqrt()) / square);
    let share = match square > 0.0 {
        true => up.min(roots[1]) - low.max(roots[0]),
        false if under <= 0.0 => up - low,
        false => (up.min(roots[1]) - low).max(0.0) + (up - low.max(roots[0])).max(0.0),
    };
    share.max(0.0).min((up - low).max(0.0)) * d.length()
}

fn made(a: &Body, b: &Body, how: Join) -> Body {
    join(a, b, how).unwrap_or_else(|e| panic!("{how:?}: {e}")).body
}

fn tight(b: &Body) -> f64 {
    (0..).map_while(|v| b.vertex(v)).map(|v| v.tol.mm()).fold(0.0, f64::max)
}

fn holds(b: &Body, volume: f64, name: &str) {
    let m = b.measures();
    assert!((m.volume - volume).abs() <= 1e-6 * m.area, "{name}: {} for {volume}, with a skin of {}", m.volume, m.area);
}

/// All four of a cone and a bar: each holds what the others leave, each is drawn closed, and no corner is loose.
fn all([r, top, high]: [f64; 3], bar: Bar, name: &str) -> [Body; 4] {
    let (a, b) = (cone(r, top, high), bar.body());
    let core = made(&a, &b, Join::Common);
    let (v, want) = (core.measures().volume, bar.within([r, top, high], 240));
    assert!((v / want - 1.0).abs() < 2e-4, "{name}: {v} for {want}");
    let of_cone = PI * high * (r * r + r * top + top * top) / 3.0;
    let [one, left, rest] = [made(&a, &b, Join::Union), made(&a, &b, Join::Cut), made(&b, &a, Join::Cut)];
    holds(&one, of_cone + bar.volume() - v, name);
    holds(&left, of_cone - v, name);
    holds(&rest, bar.volume() - v, name);
    holds(&made(&b, &a, Join::Common), v, name);
    for made in [&core, &one, &left, &rest] {
        assert!(tight(made) < 1e-5, "{name}: {}", tight(made));
        let bow = 2e-3 * bar.r.min(r);
        let (d, m) = (made.draw(Fineness { bow, turn: 0.2 }).expect("drawn"), made.measures());
        assert!((closed_but(&d, bow) - m.volume).abs() < 2.0 * bow * m.area, "{name}");
    }
    [core, one, left, rest]
}

/// What two circles have in common.
fn lens(r: f64, s: f64, off: f64) -> f64 {
    if off >= r + s {
        return 0.0;
    }
    if off <= (r - s).abs() {
        return PI * r.min(s) * r.min(s);
    }
    let part = |r: f64, s: f64| {
        let x = (off * off + r * r - s * s) / (2.0 * off);
        r * r * (x / r).acos() - x * (r * r - x * x).max(0.0).sqrt()
    };
    part(r, s) + part(s, r)
}

/// A flue up through a round roof: wholly within it, round its tip, or biting into its side. At each height two circles.
#[test]
fn a_flue_goes_up_through_a_round_roof() {
    let [r, top, high] = [300.0, 0.0, 500.0];
    for (s, off, seam) in
        [(40.0, 120.0, 0.0), (40.0, 120.0, 37.0), (40.0, 15.0, 10.0), (60.0, 270.0, 70.0), (200.0, 180.0, 5.0)]
    {
        for lean in [0.0, 180.0] {
            let bar = Bar { r: s, half: 800.0, seam, lean, at: [off * 0.6, off * 0.8, 0.0] };
            let name = format!("{s} wide, {off} off, seam {seam}, {lean}");
            let [core, ..] = all([r, top, high], bar, &name);
            let n = 400_000;
            let step = high / f64::from(n);
            let want: f64 = (0..n).map(|k| lens(r * (1.0 - (f64::from(k) + 0.5) / f64::from(n)), s, off) * step).sum();
            let got = core.measures().volume;
            assert!((got / want - 1.0).abs() < 1e-7, "{name}: {got} for {want}");
        }
    }
}

/// Holes through a tapered column: level and at a slant, through its axis and beside it, smaller and wider than it is, and in its side.
#[test]
fn a_bar_goes_through_a_cone_at_any_slant() {
    let column = [300.0, 180.0, 1500.0];
    for (s, lean, seam, at, parts) in [
        (80.0, 90.0, 0.0, [0.0, 0.0, 700.0], [1, 1, 1, 2]),
        (80.0, 90.0, 33.0, [90.0, 0.0, 700.0], [1, 1, 1, 2]),
        (80.0, 50.0, 33.0, [-60.0, 0.0, 800.0], [1, 1, 1, 2]),
        (80.0, 90.0, 20.0, [200.0, 0.0, 700.0], [1, 1, 1, 1]),
        (80.0, 120.0, 20.0, [-230.0, 0.0, 650.0], [1, 1, 1, 1]),
        (400.0, 90.0, 20.0, [50.0, 0.0, 750.0], [1, 1, 2, 1]),
        (80.0, 8.0, 20.0, [30.0, 150.0, 700.0], [1, 1, 1, 2]),
    ] {
        let bar = Bar { r: s, half: 2500.0, seam, lean, at };
        let name = format!("{s} wide at {lean}, seam {seam}, through {at:?}");
        let got = all(column, bar, &name).map(|b| b.solids());
        assert_eq!(got, parts, "{name}");
    }
}

/// The tip of a cone within a bar that lies across it, and beside one.
#[test]
fn a_bar_lies_across_a_tip() {
    for (at, lean) in [([0.0, 0.0, 480.0], 90.0), ([10.0, 0.0, 470.0], 60.0), ([30.0, 0.0, 380.0], 90.0)] {
        let bar = Bar { r: 60.0, half: 900.0, seam: 25.0, lean, at };
        all([300.0, 0.0, 500.0], bar, &format!("{at:?} at {lean}"));
    }
}

/// A bar that only touches the cone, or its tip, crosses it in a curve that meets itself.
#[test]
fn a_touch_is_refused_by_name() {
    let roof = cone(300.0, 0.0, 400.0);
    // The side leans 3 to 4: a level bar inside that touches both sides, and an upright one that touches the tip.
    for (r, lean, at) in [(120.0, 90.0, [0.0, 0.0, 200.0]), (50.0, 0.0, [50.0, 0.0, 200.0])] {
        let bar = Bar { r, half: 900.0, seam: 20.0, lean, at }.body();
        for how in [Join::Common, Join::Union, Join::Cut] {
            let got = join(&roof, &bar, how);
            assert!(matches!(got, Err(Refusal::Slanting { .. })), "{r}: {:?}", got.map(|j| j.body.counts()));
        }
    }
}

/// The faces moved out or in: the edge goes to where the two now meet. The upright one has the roof's seam through it, the other lies
/// clear of it: a corner that came to lie on the roof's other half would be refused.
#[test]
fn the_faces_of_a_flue_are_moved() {
    for (lean, at) in [(0.0, [90.0, 0.0, 400.0]), (-25.0, [90.0, 170.0, 450.0])] {
        let tee = |more: f64| {
            // The roof's side leans 3 to 4, so a layer on it makes it wider at the ground by 5 for 4, less 3 for 4 as that sinks.
            let roof = cone(300.0 + 2.0 * more, 0.0, (300.0 + 2.0 * more) * 4.0 / 3.0);
            let roof = roof.placed(&Transform::translation(Vec3::new(0.0, 0.0, -more))).unwrap();
            let bar = Bar { r: 40.0 + more, half: 300.0 + more, seam: 15.0, lean, at };
            made(&roof, &bar.body(), Join::Union)
        };
        let solid = tee(0.0);
        for by in [3.0, -4.0] {
            let want = tee(by).measures();
            let got = solid.with_faces_moved(&vec![by; solid.counts().faces]).unwrap();
            assert!((got.measures().volume - want.volume).abs() < 2e-6 * want.area, "{lean} {by}");
            assert!(tight(&got) < 1e-5);
        }
        assert!((0..solid.counts().faces).any(|f| matches!(solid.face_surface(f), Some(Surface::Turned(_)))));
    }
}

/// So many slices any way through a body add up to it, and beside it the gap is the one to the nearer of the two.
#[test]
fn it_is_cut_at_any_slant_and_measured_to() {
    let bar = Bar { r: 80.0, half: 600.0, seam: 33.0, lean: 70.0, at: [60.0, 0.0, 400.0] };
    let [core, one, ..] = all([300.0, 180.0, 800.0], bar, "sliced");
    let way = Dir3::new(Vec3::new(0.3, -0.5, 0.7)).unwrap();
    for body in [&core, &one] {
        let (n, far) = (1000, 1500.0);
        let step = 2.0 * far / f64::from(n);
        let slice = |k: i32| cut(body, &Plane::new(Point3::ORIGIN + way * ((f64::from(k) + 0.5) * step - far), way));
        let sum: f64 = (0..n).map(|k| slice(k).unwrap().area * step).sum();
        let volume = body.measures().volume;
        assert!((sum / volume - 1.0).abs() < 1e-3, "{sum} for {volume}");
    }
    let pin = Bar { r: 1.0, half: 1.0, seam: 0.0, lean: 0.0, at: [400.0, 0.0, 400.0] }.body();
    let side = Vec3::new(800.0, 0.0, 120.0);
    let want = Vec3::new(399.0 - 300.0, 0.0, 399.0).dot(side) / side.length();
    let got = gap(&one, &pin).unwrap().distance;
    assert!((got - want).abs() < 1e-6, "{got} for {want}");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    /// Any bar through any cone, wherever the two stand.
    #[test]
    fn any_bar_crosses_any_cone(
        top in 0.0f64..0.95, high in 0.3f64..6.0, share in 0.05f64..1.2, lean in 0.0f64..180.0, seam in 0.0f64..180.0,
        at in [-0.9f64..0.9, -0.9f64..0.9, 0.05f64..0.95],
        way in [-1.0f64..1.0, -1.0f64..1.0, 0.1f64..1.0], turn in 0.0f64..360.0, to in [-1e4f64..1e4, -1e4f64..1e4, -1e4f64..1e4],
    ) {
        let r = 200.0;
        let shape = [r, top * r, high * r];
        let bar = Bar { r: share * r, half: 20.0 * r, seam, lean, at: [at[0] * r, at[1] * r, at[2] * high * r] };
        let by = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(way[0], way[1], way[2])).unwrap(), turn)
            .then(&Transform::translation(Vec3::new(to[0], to[1], to[2])));
        let (a, b) = (cone(shape[0], shape[1], shape[2]).placed(&by).unwrap(), bar.body().placed(&by).unwrap());
        let core = match join(&a, &b, Join::Common) {
            Ok(made) => made.body.measures(),
            Err(Refusal::Nothing) => {
                prop_assert!(bar.within(shape, 160) < 1e-3);
                return Ok(());
            }
            Err(e) => return Err(TestCaseError::fail(format!("{e}"))),
        };
        let one = join(&a, &b, Join::Union).map_err(|e| TestCaseError::fail(format!("{e}")))?.body.measures();
        let sum = a.measures().volume + b.measures().volume;
        // A flat cone in a wide bar takes finer lines: with these few its volume is two in a thousand short.
        let far = |want: f64| (core.volume - want).abs() > 1e-3 * want + 1e-4 * r * r * r;
        let want = Some(bar.within(shape, 160)).filter(|&want| !far(want)).unwrap_or_else(|| bar.within(shape, 1280));
        prop_assert!(!far(want), "{} for {want}", core.volume);
        prop_assert!((one.volume - (sum - core.volume)).abs() <= 2e-6 * one.area + 1e-9 * sum, "{}", one.volume);
    }

    /// Seen from any side their lines are where rays through the triangles say.
    #[test]
    fn a_bar_in_a_cone_is_seen(
        top in 0.2f64..0.9, share in 0.1f64..0.6, off in 0.0f64..0.6, lean in 0.0f64..180.0, seam in 0.0f64..180.0,
        how in prop_oneof![Just(Join::Common), Just(Join::Union), Just(Join::Cut)],
        way in (0.0..6.2f64, -1.5..1.5f64), from in prop_oneof![Just(60.0), -3.0..3.0f64],
    ) {
        let bar = Bar { r: 4.0 * share, half: 16.0, seam, lean, at: [4.0 * off, 0.0, 3.0] };
        let now = match join(&cone(4.0, 4.0 * top, 7.0), &bar.body(), how) {
            Ok(made) => made.body,
            Err(e) => return Err(TestCaseError::fail(format!("{e}"))),
        };
        let z = Dir3::new(Vec3::new(way.1.cos() * way.0.cos(), way.1.cos() * way.0.sin(), way.1.sin())).unwrap();
        let own = Frame::new(Point3::new(0.1, 0.2, 3.3) + z * from, z, None);
        let told = || format!("{top} {share} {off} {lean} {seam} {how:?} way {way:?} from {from}");
        sees(&now, &Transform::IDENTITY, &own, &own, Fineness { bow: 2e-3, turn: 0.1 }, &|_| false, &told)?;
    }
}
