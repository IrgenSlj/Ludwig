//! What a body measures: exact formulas for flat and round faces, summed with their rounding kept apart.

use crate::ball::measured;
use crate::body::{Body, Face};
use crate::check::shells;
use crate::draft::{Meridian, Rising, Surface, Turned};
use crate::oval::Wave;
use crate::surface::{Flat, across, corners};
use crate::turned::{RADIAN, spoke};
use ludwig_math::area::loop_moments;
use ludwig_math::curve::Plane;
use ludwig_math::interval::Box3;
use ludwig_math::num::{Sum, cos, sin};
use ludwig_math::tol::{MAX_TOL, Tol};
use ludwig_math::vec::{Point2, Point3, Vec2, Vec3};
use std::f64::consts::FRAC_PI_2;

/// A body's volume in mm³, the area of all its faces in mm², and its centre of volume.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measures {
    pub volume: f64,
    pub area: f64,
    pub centroid: Point3,
}

/// What one face adds: its area, and the volume of the cone from a tip to it with that volume's moment about the tip,
/// positive when the face looks away from the tip.
pub(crate) struct Cone {
    pub area: f64,
    pub volume: f64,
    pub moment: Vec3,
}

impl Body {
    pub fn measures(&self) -> Measures {
        let o = self.vertices[0].at;
        let (mut volume, mut area, mut moment) = (Sum::default(), Sum::default(), [Sum::default(); 3]);
        for f in &self.faces {
            let c = cone(self, f, o);
            volume.add(c.volume);
            area.add(c.area);
            for (sum, x) in moment.iter_mut().zip([c.moment.x, c.moment.y, c.moment.z]) {
                sum.add(x);
            }
        }
        let volume = volume.value();
        let [x, y, z] = moment.map(|m| m.value() / volume);
        Measures { volume, area: area.value(), centroid: o + Vec3::new(x, y, z) }
    }

    /// The smallest box along the axes that holds the body.
    pub fn bounds(&self) -> Box3 {
        let edges = (0..self.coedges.len()).map(|c| self.course(c).bounds());
        let edges = edges.reduce(Box3::union).expect("a checked body has edges");
        let turned = self.faces.iter().filter(|f| f.surface.patch().is_some());
        turned.fold(edges, |all, f| all.union(self.face_box(f, &self.flat(f))))
    }

    /// What one face lies on, looking out of the solid.
    pub fn face_surface(&self, face: usize) -> Option<Surface> {
        self.faces.get(face).map(|f| f.surface)
    }

    /// The area of one face in mm², by its number in the draft; `None` when there is no such face.
    pub fn face_area(&self, face: usize) -> Option<f64> {
        self.faces.get(face).map(|f| cone(self, f, self.vertices[0].at).area)
    }
}

impl Body {
    /// How many separate solids it is: its shells that are no cavities.
    pub fn solids(&self) -> usize {
        shells(self).iter().filter(|own| volume(self, own) > 0.0).count()
    }
}

/// The volume that one shell, given by its faces, goes round: negative when its faces look inwards.
pub(crate) fn volume(body: &Body, shell: &[usize]) -> f64 {
    let o = body.vertices[0].at;
    let mut sum = Sum::default();
    for f in shell.iter().map(|n| &body.faces[*n]) {
        sum.add(cone(body, f, o).volume);
    }
    sum.value()
}

fn cone(body: &Body, f: &Face, tip: Point3) -> Cone {
    let flat = body.flat(f);
    match &f.surface {
        Surface::Plane(p) => of_plane(p, &flat, tip),
        Surface::Cylinder(c) => of_round(&c.turned(), &flat, [c.way() / c.radius, c.way()], tip),
        Surface::Turned(t) if t.ball().is_some() && body.trimmed(f, &flat) => measured(body, f, t, &flat, tip),
        Surface::Turned(t) => of_round(t, &flat, [1.0 / RADIAN, 1.0], tip),
        Surface::Rising(r) => of_rising(r, &flat[0], tip),
    }
}

/// A face's holes run the other way and take theirs away.
fn of_plane(p: &Plane, flat: &[Flat], tip: Point3) -> Cone {
    let loose = Tol::new(MAX_TOL).expect("the widest tolerance there is");
    let ring = |l: &Flat| loop_moments(&l.points, &l.spans, loose).expect("a checked loop has moments");
    let m = flat[1..].iter().fold(ring(&flat[0]), |m, l| m + ring(l));
    let volume = -p.signed_distance(tip) * m.area / 3.0;
    // A cone's centre lies a quarter of the way from its base's centre to its tip.
    let center = p.at_uv(m.centroid().expect("a checked face has an area"));
    Cone { area: m.area, volume, moment: (center - tip) * (0.75 * volume) }
}

/// Integrals over the unrolled face by its upright edges alone (Green's theorem): with `w` the angle and `s` the way along the
/// meridian, `∫∫ g(w) h(s) dw ds = ∮ G(w) h(s) ds` where `G' = g`. On a circle round the axis `ds` is nothing. The scale makes the
/// face's own coordinates `w` and `s`.
fn of_round(t: &Turned, flat: &[Flat], [wide, high]: [f64; 2], tip: Point3) -> Cone {
    let (a, b) = across(&flat[0]).expect("a loop has points");
    let mid = 0.5 * (a + b) * wide;
    let z = t.axis.z();
    // Out of the axis at the middle of the face, and a quarter turn on.
    let (out, on) = (spoke(&t.axis, mid), t.axis.y() * cos(mid) - t.axis.x() * sin(mid));
    // From the tip to the axis, level with the tip, and how high the axis' origin is above it.
    let to = t.axis.origin - tip;
    let lift = to.dot(z.vec());
    let to = to - z * lift;
    let (d, e) = (to.dot(out), to.dot(on));

    // The area; how far the face looks away from the tip; and that times the height, and times the way out and on.
    let mut sums = [Sum::default(); 5];
    // Up to an angle from the middle, of 1, cos, sin, cos², cos sin and sin².
    let up_to = |w: f64| {
        let (s, h, twice) = (sin(w), sin(0.5 * w), 0.5 * sin(2.0 * w));
        [w, s, 2.0 * h * h, 0.5 * (w + twice), 0.5 * s * s, 0.5 * (w - twice)]
    };
    let mut add = |[g, c1, s1, cc, cs, ss]: [f64; 6], r: Point2, n: Vec2, step: f64| {
        let high = r.y + lift;
        // Straight out of the axis the face looks this far away from the tip, and `n.x` of what is aside of it.
        let (a, r) = (n.x * r.x + n.y * high, r.x);
        let away = (a * g + n.x * (d * c1 + e * s1)) * r * step;
        sums[0].add(g * r * step);
        sums[1].add(away);
        sums[2].add(away * high);
        sums[3].add((a * c1 + n.x * (d * cc + e * cs)) * r * r * step);
        sums[4].add((a * s1 + n.x * (d * cs + e * ss)) * r * r * step);
    };
    for l in flat {
        for (i, p) in l.points.iter().enumerate() {
            let q = l.points[(i + 1) % l.points.len()];
            if let Some(Wave::Drawn(w)) = l.wave(i) {
                w.along(p.x, q.x, |s| {
                    let r = t.meridian.at(s.at.y * high);
                    add(up_to(s.at.x * wide - mid), r, t.meridian.front(r), s.by.y * high);
                });
            } else if let Some(wave) = l.wave(i) {
                let (parts, slope): (f64, &dyn Fn(f64) -> f64) = match wave {
                    // It rises as it goes round, evenly or by sines of up to three times the angle.
                    Wave::Slant(w) => {
                        (((q.x - p.x).abs() * wide.abs() / FRAC_PI_2 - 1e-9).ceil().max(1.0), &|x| w.slope(x))
                    }
                    Wave::Skew(w) => (w.parts(p.x, q.x), &|x| w.slope(x)),
                    Wave::Lap(_) | Wave::Drawn(_) => unreachable!("a ball's are told in `ball.rs`, the other above"),
                };
                gauss(&TWELVE, p.x, q.x, parts, |x, step| {
                    let r = t.meridian.at(wave.at(x) * high);
                    add(up_to(x * wide - mid), r, t.meridian.front(r), slope(x) * high * step);
                });
            } else if p.y != q.y {
                let sum = up_to(0.5 * (p.x + q.x) * wide - mid);
                along(&t.meridian, p.y * high, q.y * high, |r, n, step| add(sum, r, n, step));
            }
        }
    }
    let [area, away, up, outward, onward] = sums.map(Sum::value);
    Cone { area, volume: away / 3.0, moment: (to * away + z * up + out * outward + on * onward) * 0.25 }
}

/// A patch that rises, summed over its angles and along its meridian. For a step of both, the face goes round by `r`
/// and up by `climb`, and along the meridian; the two crossed are the way it looks, as long as the piece of it is
/// large. Where the half plane leans, some of the first goes along that plane.
fn of_rising(r: &Rising, flat: &Flat, tip: Point3) -> Cone {
    let (t, (low, high)) = (&r.of, corners(flat));
    let turn = (high.x - low.x) / RADIAN;
    let mut sums = [Sum::default(); 5];
    let mut strip = |q: Point2, n: Vec2, step: f64| {
        let (along, on) = r.pace(q);
        let leans = n.dot(along);
        let size = Vec2::new(on, leans).length() * step;
        gauss(&TWELVE, low.x / RADIAN, high.x / RADIAN, (turn / FRAC_PI_2 - 1e-9).ceil().max(1.0), |angle, wide| {
            let [out, up, ahead] = r.sides(angle);
            let p = r.wound(q, angle) - tip;
            let looks = (out * n.x + up * n.y) * on - ahead * leans;
            let away = p.dot(looks) * step * wide;
            let all = [size * wide, away, p.x * away, p.y * away, p.z * away];
            sums.iter_mut().zip(all).for_each(|(sum, x)| sum.add(x));
        });
    };
    // The size is a root, which bends the more the smaller it is: a part is no wider than half of it, and no part of an
    // arc than a quarter of a circle.
    let (bow, bend) = match &t.meridian {
        Meridian::Line(_) => (f64::INFINITY, 1.0),
        Meridian::Arc { circle, .. } => {
            let steep = r.pace(circle.center).0.length() / circle.radius + 2.0 * r.tilt.y().abs();
            (FRAC_PI_2 * circle.radius, Vec2::new(1.0, steep).length())
        }
    };
    let mut from = low.y;
    while from < high.y {
        let q = t.meridian.at(from);
        let (along, on) = r.pace(q);
        let size = Vec2::new(on, t.meridian.front(q).dot(along)).length();
        let to = (from + (0.5 * size / bend).min(bow)).min(high.y);
        gauss(&TWELVE, from, to, 1.0, |s, step| {
            let q = t.meridian.at(s);
            strip(q, t.meridian.front(q), step);
        });
        from = to;
    }
    let [area, away, x, y, z] = sums.map(Sum::value);
    Cone { area, volume: away / 3.0, moment: Vec3::new(x, y, z) * 0.25 }
}

/// Places on the stretch from −1 to 1, either side of its middle, and their weights (Gauss and Legendre). Two add up a
/// polynomial of degree 3 without error, which is all a line asks.
const TWO: [(f64, f64); 1] = [(0.577_350_269_189_625_8, 1.0)];
/// Twelve are off by less than rounding for sines of up to four times the angle over a quarter of a circle: by 10⁻¹⁸ at most.
pub(crate) const TWELVE: [(f64, f64); 6] = [
    (0.125_233_408_511_468_9, 0.249_147_045_813_402_8),
    (0.367_831_498_998_180_2, 0.233_492_536_538_354_8),
    (0.587_317_954_286_617_4, 0.203_167_426_723_065_9),
    (0.769_902_674_194_304_7, 0.160_078_328_543_346_2),
    (0.904_117_256_370_474_9, 0.106_939_325_995_318_4),
    (0.981_560_634_246_719_3, 0.047_175_336_386_511_8),
];

/// Calls `f` with places along a meridian, the way the face looks there, and the length each stands for.
fn along(m: &Meridian, from: f64, to: f64, mut f: impl FnMut(Point2, Vec2, f64)) {
    let (places, parts): (&[_], f64) = match m {
        Meridian::Line(_) => (&TWO, 1.0),
        Meridian::Arc { circle, .. } => {
            (&TWELVE, ((to - from).abs() / (FRAC_PI_2 * circle.radius) - 1e-9).ceil().max(1.0))
        }
    };
    gauss(places, from, to, parts, |s, step| {
        let q = m.at(s);
        f(q, m.front(q), step);
    });
}

/// Calls `f` with places from one end to the other, in so many parts, and what each stands for.
pub(crate) fn gauss(places: &[(f64, f64)], from: f64, to: f64, parts: f64, mut f: impl FnMut(f64, f64)) {
    let step = 0.5 * (to - from) / parts;
    for k in 0..parts as usize {
        let middle = from + step * (2 * k + 1) as f64;
        for (x, weight) in places {
            for s in [middle - x * step, middle + x * step] {
                f(s, weight * step);
            }
        }
    }
}
