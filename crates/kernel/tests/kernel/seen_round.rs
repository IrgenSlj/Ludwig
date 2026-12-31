//! What is seen of round bodies, against rays through their triangles.

use crate::round_booleans::{Upright, free, how, place, whole};
use ludwig_kernel::{Body, CutArc, CutLoop, Fineness, Join, Seen, Unseen, join, seen};
use ludwig_math::area::Span;
use ludwig_math::curve::Plane;
use ludwig_math::free::{Free, Way};
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point2, Point3, Vec2, Vec3};
use proptest::prelude::*;

/// How far beside a line the rays go, and how finely round faces are drawn for them.
const ASIDE: f64 = 0.02;
const FINE: Fineness = Fineness { bow: 1e-5, turn: 0.1 };

/// What a ray meets first behind the plane of the view: how far off, which way it looks, and which face it is.
/// The solid itself where the plane cuts it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Top {
    Nothing,
    Cut,
    Face { depth: f64, normal: Vec3, face: usize },
}

/// The triangles of a body in the view's coordinates that a ray can meet, by the rows of the view they lie in: a ray asks
/// only those of its own row.
struct Rays {
    rows: Vec<Vec<Triangle>>,
    low: f64,
}

/// How high a row is.
const ROW: f64 = 0.05;

#[derive(Clone, Copy)]
struct Triangle {
    face: usize,
    at: [Point3; 3],
    /// Twice its area as it is seen; below zero from behind.
    whole: f64,
    /// Its reach across the row.
    across: [f64; 2],
}

fn flat(p: Point3) -> Point2 {
    Point2::new(p.x, p.y)
}

impl Rays {
    fn new(b: &Body, to: &Transform, fine: Fineness) -> Option<Rays> {
        let d = b.draw(fine)?;
        let reach = |of: [f64; 3]| [of[0].min(of[1]).min(of[2]) - 1e-9, of[0].max(of[1]).max(of[2]) + 1e-9];
        let mut all = Vec::new();
        for (face, f) in d.faces.iter().enumerate() {
            let points: Vec<Point3> = f.points.iter().map(|p| to.apply_point(*p)).collect();
            for t in &f.triangles {
                let at = t.map(|k| points[k]);
                let [a, b, c] = at.map(flat);
                let whole = (b - a).cross(c - a);
                if whole.abs() >= 1e-12 && at.iter().any(|p| p.z < 0.0) {
                    all.push((Triangle { face, at, whole, across: reach([a.x, b.x, c.x]) }, reach([a.y, b.y, c.y])));
                }
            }
        }
        let low = all.iter().fold(0.0, |m: f64, (_, [y, _])| m.min(*y));
        let mut rows = Vec::new();
        for (t, [from, to]) in all {
            let [from, to] = [from, to].map(|y| ((y - low) / ROW) as usize);
            rows.resize_with(rows.len().max(to + 1), Vec::new);
            rows[from..=to].iter_mut().for_each(|r| r.push(t));
        }
        Some(Rays { rows, low })
    }

    fn top(&self, q: Point2) -> Top {
        let mut best = Top::Nothing;
        let mut most = f64::NEG_INFINITY;
        let row = (q.y >= self.low).then(|| self.rows.get(((q.y - self.low) / ROW) as usize)).flatten();
        for &Triangle { face, at, whole, across } in row.into_iter().flatten() {
            if q.x < across[0] || q.x > across[1] {
                continue;
            }
            let [a, b, c] = at;
            let share = [(b, c), (c, a), (a, b)].map(|(p, r)| (flat(p) - q).cross(flat(r) - q) / whole);
            if share.iter().any(|s| *s < 0.0) {
                continue;
            }
            let depth = share[0] * a.z + share[1] * b.z + share[2] * c.z;
            if depth < 0.0 && depth > most {
                most = depth;
                let n = (b - a).cross(c - a);
                best = if whole < 0.0 { Top::Cut } else { Top::Face { depth, normal: n * (1.0 / n.length()), face } };
            }
        }
        best
    }
}

/// Whether there must be a line between two places this near to each other.
fn parted(a: Top, b: Top) -> bool {
    match (a, b) {
        (Top::Face { depth: d, normal: n, face: f }, Top::Face { depth: e, normal: m, face: g }) => {
            // Steep faces change their depth fast; only plain jumps and plain bends count.
            let steep = n.z.min(m.z) < 0.25;
            // One face bends, but never breaks.
            !steep && ((d - e).abs() > 0.4 || f != g && n.dot(m) < 0.8)
        }
        (Top::Face { .. }, Top::Nothing) | (Top::Nothing, Top::Face { .. }) => true,
        _ => false,
    }
}

fn along(l: &Seen, t: f64) -> (Point2, Vec2) {
    match l.span {
        Span::Line => (l.ends[0].lerp(l.ends[1], t), (l.ends[1] - l.ends[0]).perp()),
        Span::Free { way } => {
            let f = Free::through(l.ends[0], way, l.ends[1]);
            (f.at(t), f.tangent(t).vec().perp())
        }
        Span::Arc { center: c, ccw } => {
            let (a, b) = (l.ends[0] - c, l.ends[1] - c);
            let turn = a.cross(b).atan2(a.dot(b));
            let turn = if (turn > 0.0) == ccw { turn } else { turn - turn.signum() * std::f64::consts::TAU };
            let (s, k) = (turn * t).sin_cos();
            let v = Vec2::new(a.x * k - a.y * s, a.x * s + a.y * k);
            (c + v, v)
        }
    }
}

fn off(l: &Seen, q: Point2) -> f64 {
    (0..=400).map(|i| along(l, f64::from(i) / 400.0).0).collect::<Vec<_>>().windows(2).fold(f64::MAX, |m, w| {
        let d = w[1] - w[0];
        let t = ((q - w[0]).dot(d) / d.length_squared()).clamp(0.0, 1.0);
        m.min(q.distance(w[0].lerp(w[1], t)))
    })
}

fn agrees(
    first: &Upright,
    steps: &[(Upright, Join)],
    at: &Transform,
    (way, up): (f64, f64),
    from: f64,
) -> Result<(), TestCaseError> {
    let mut now = Body::new(first.draft()).unwrap();
    for (u, how) in steps {
        if let Ok(j) = join(&now, &Body::new(u.draft()).unwrap(), *how) {
            now = j.body;
        }
    }
    // Level all round, looking up or down on it, or from above.
    let z = Vec3::new(way.cos() * up.cos(), way.sin() * up.cos(), up.sin());
    let z = if way < 0.0 { Dir3::Z } else { Dir3::new(z).unwrap() };
    let x = if way < 0.0 { Dir3::X } else { Dir3::new(Vec3::new(-way.sin(), way.cos(), 0.0)).unwrap() };
    let own = Frame::new(Point3::new(4.0, 4.0, 3.0) + z * from, z, Some(x));
    let eye = Frame::new(at.apply_point(own.origin), at.apply_dir(z), Some(at.apply_dir(x)));
    sees(&now, at, &own, &eye, FINE, &|_| false, &|| format!("{first:?} {steps:?} way {way} up {up} from {from}"))
}

/// The outline of the cut the plane of the view makes, as lines of the view: the section draws it, not the view.
fn section_lines(b: &Body, own: &Frame) -> Vec<Seen> {
    let cut = Plane::new(own.origin, -own.z());
    let flat = |p: Point3| own.to_uv(p);
    let of = |l: &CutLoop| {
        let line = |i: usize| Seen {
            body: 0,
            faces: [l.faces[i]; 2],
            ends: [flat(l.points[i]), flat(l.points[(i + 1) % l.points.len()])],
            span: match l.arcs[i] {
                None => Span::Line,
                Some(CutArc::Round(a)) => {
                    Span::Arc { center: flat(a.circle.frame.origin), ccw: a.circle.frame.z().dot(own.z()) > 0.0 }
                }
                Some(CutArc::Oval(a)) => {
                    let lay = |v: Vec3| Vec2::new(v.dot(own.x().vec()), v.dot(own.y().vec()));
                    Span::Free { way: a.way(flat(a.center), lay) }
                }
                Some(CutArc::Bent([a, b])) => Span::Free { way: Way::Cubic { a: flat(a), b: flat(b) } },
            },
            depth: Some(0.0),
            hidden: false,
        };
        (0..l.points.len()).map(line).collect::<Vec<_>>()
    };
    b.section(&cut).map_or(vec![], |s| s.loops.iter().flat_map(of).collect())
}

/// Whether the lines of a body are where rays through its triangles say, for a view in its own coordinates and in the world's.
/// Where it is `tight` a smooth face may bend within a ray's width.
pub fn sees(
    now: &Body,
    at: &Transform,
    own: &Frame,
    eye: &Frame,
    fine: Fineness,
    tight: &dyn Fn(Point2) -> bool,
    told: &dyn Fn() -> String,
) -> Result<(), TestCaseError> {
    let lines = match seen(&[(now, *at)], eye) {
        Ok(l) => l,
        // A cut along the side of a corner within its tolerance.
        Err(Unseen::Uncut { .. } | Unseen::Much) => return Err(TestCaseError::reject("not cut")),
    };
    let Some(rays) = Rays::new(now, &Transform::from_frame(own).inverse(), fine) else { return Ok(()) };
    for l in lines.iter().filter(|l| l.ends[0].distance(l.ends[1]) > 0.3) {
        let (m, w) = along(l, 0.4871);
        let w = w * (1.0 / w.length());
        let near = lines.iter().filter(|o| off(o, m) < 1.5 * ASIDE).count();
        if near != 1 {
            continue;
        }
        let [a, b] = [ASIDE, -ASIDE].map(|s| rays.top(m + w * s));
        // A slit narrower than the rays are apart is there all the same.
        let alike = |a: Top, b: Top| match (a, b) {
            (Top::Face { face: f, .. }, Top::Face { face: g, .. }) => f == g,
            (a, b) => a == b,
        };
        let nearer = |s: f64, far: Top| [0.01, 0.1, 0.3, 0.6].iter().all(|k| alike(rays.top(m + w * (s * k)), far));
        if !(nearer(ASIDE, a) && nearer(-ASIDE, b)) {
            continue;
        }
        // A face may go on round a line of its own: there the depth jumps, however steep it is beside it.
        let jumps = matches!((a, b), (Top::Face { depth: d, .. }, Top::Face { depth: e, .. }) if (d - e).abs() > 0.4);
        prop_assert!(
            l.hidden || !alike(a, b) || jumps || parted(a, b),
            "{:?} parts nothing: {:?} {:?} {}",
            l,
            a,
            b,
            told()
        );
        prop_assert!(!l.hidden || !parted(a, b), "{:?} is seen: {:?} {:?} {}", l, a, b, told());
    }
    let drawn = section_lines(now, own);
    for i in 0..400 {
        let t = f64::from(i);
        let q = Point2::new((t * 0.754_878).fract() * 14.0 - 7.0, (t * 0.569_84).fract() * 14.0 - 7.0);
        let w = Vec2::new((t * 1.3).cos(), (t * 1.3).sin()) * (2.0 * ASIDE);
        if !tight(q) && parted(rays.top(q + w), rays.top(q - w)) {
            let near = lines.iter().chain(&drawn).any(|l| !l.hidden && off(l, q) < 2.5 * ASIDE);
            // The outline of a cut is the section's to draw, and what is cut there may be thinner than the rays are apart.
            let cut = || (1..200).any(|i| rays.top((q + w).lerp(q - w, f64::from(i) / 200.0)) == Top::Cut);
            prop_assert!(near || cut(), "no line at {:?}: {:?} {:?} {}", q, rays.top(q + w), rays.top(q - w), told());
        }
    }
    Ok(())
}

fn way() -> impl Strategy<Value = (f64, f64)> {
    let round = prop_oneof![
        Just(-1.0),
        (0..8u8).prop_map(|n| f64::from(n) * std::f64::consts::FRAC_PI_4),
        0.0..std::f64::consts::TAU
    ];
    (round, prop_oneof![Just(0.0), -1.5..1.5f64])
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(40))]

    #[test]
    fn round_shapes_in_whole_numbers_seen(
        first in whole(), steps in prop::collection::vec((whole(), how()), 0..4), place in place(), way in way(),
        from in prop_oneof![Just(30.0), -4.0..4.0f64],
    ) {
        agrees(&first, &steps, &place, way, from)?;
    }

    #[test]
    fn round_shapes_anywhere_seen(
        first in free(), steps in prop::collection::vec((free(), how()), 0..4), place in place(), way in way(),
        from in prop_oneof![Just(30.0), -4.0..4.0f64],
    ) {
        agrees(&first, &steps, &place, way, from)?;
    }
}
