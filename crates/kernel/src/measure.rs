//! What a body measures: exact formulas for flat and cylindrical faces, summed with their rounding kept apart.

use crate::body::{Body, Face};
use crate::draft::{Cylinder, Surface};
use crate::surface::{Flat, across};
use ludwig_math::area::loop_moments;
use ludwig_math::curve::Plane;
use ludwig_math::interval::Box3;
use ludwig_math::num::{Sum, cos, sin};
use ludwig_math::tol::{MAX_TOL, Tol};
use ludwig_math::vec::{Point3, Vec3};

/// A body's volume in mm³, the area of all its faces in mm², and its centre of volume.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measures {
    pub volume: f64,
    pub area: f64,
    pub centroid: Point3,
}

/// What one face adds: its area, and the volume of the cone from a tip to it with that volume's moment about the tip,
/// positive when the face looks away from the tip.
struct Cone {
    area: f64,
    volume: f64,
    moment: Vec3,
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
        edges.reduce(Box3::union).expect("a checked body has edges")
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
        (0..self.shells).filter(|s| volume(self, *s) > 0.0).count()
    }
}

/// The volume one shell goes round: negative when its faces look inwards.
pub(crate) fn volume(body: &Body, shell: usize) -> f64 {
    let o = body.vertices[0].at;
    let mut sum = Sum::default();
    for f in body.faces.iter().filter(|f| f.shell == shell) {
        sum.add(cone(body, f, o).volume);
    }
    sum.value()
}

fn cone(body: &Body, f: &Face, tip: Point3) -> Cone {
    let flat = body.flat(f);
    match &f.surface {
        Surface::Plane(p) => of_plane(p, &flat, tip),
        Surface::Cylinder(c) => of_cylinder(c, &flat, tip),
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

/// Integrals over the unrolled face by its upright edges alone (Green's theorem): with `x` the way round and `y` the
/// height, `∫∫ g(x) yᵏ dx dy = ∮ G(x) yᵏ dy` where `G' = g`. On a level arc `dy` is nothing.
fn of_cylinder(c: &Cylinder, flat: &[Flat], tip: Point3) -> Cone {
    let (a, b) = across(&flat[0]).expect("a checked loop has points");
    let (mid, r, way) = (0.5 * (a + b), c.radius, c.way());
    let (sm, cm) = (sin(way * mid / r), cos(way * mid / r));
    let (x, y, z) = (c.axis.x(), c.axis.y(), c.axis.z());
    // Out of the axis at the middle of the face, and a quarter turn on.
    let (out, on) = (x * cm + y * sm, y * cm - x * sm);
    // From the tip to the axis, level with the tip, and how high the axis' origin is above it.
    let to = c.axis.origin - tip;
    let lift = to.dot(z.vec());
    let to = to - z * lift;
    let (d, e) = (to.dot(out), to.dot(on));

    // Of 1, cos, sin, cos², cos sin and sin² of the angle from the middle; of the first three times the height too.
    let mut flats = [Sum::default(); 6];
    let mut highs = [Sum::default(); 3];
    for l in flat {
        for (i, p) in l.points.iter().enumerate() {
            let q = l.points[(i + 1) % l.points.len()];
            let (rise, height) = (q.y - p.y, 0.5 * (p.y + q.y) + lift);
            let w = way * (0.5 * (p.x + q.x) - mid) / r;
            let (s, h) = (sin(w), sin(0.5 * w));
            let twice = 0.5 * sin(2.0 * w);
            let g = [w, s, 2.0 * h * h, 0.5 * (w + twice), 0.5 * s * s, 0.5 * (w - twice)].map(|g| g * way * r * rise);
            flats.iter_mut().zip(g).for_each(|(sum, g)| sum.add(g));
            highs.iter_mut().zip(g).for_each(|(sum, g)| sum.add(g * height));
        }
    }
    let [area, c1, s1, cc, cs, ss] = flats.map(Sum::value);
    let [area_h, c1_h, s1_h] = highs.map(Sum::value);
    let through = d * c1 + e * s1 + r * area;
    let moment = to * through
        + z * (d * c1_h + e * s1_h + r * area_h)
        + out * (r * (d * cc + e * cs + r * c1))
        + on * (r * (d * cs + e * ss + r * s1));
    Cone { area, volume: way * through / 3.0, moment: moment * (0.25 * way) }
}
