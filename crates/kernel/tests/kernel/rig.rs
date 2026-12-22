//! Drafts to test with: prisms on any outline with holes, and the ways to list, turn and find their parts.

use ludwig_kernel::{Draft, DraftFace, Vertex};
use ludwig_math::area::polygon_area;
use ludwig_math::curve::Plane;
use ludwig_math::tol::Tol;
use ludwig_math::transform::Transform;
use ludwig_math::vec::{Dir3, Point2, Point3, Vec3};

pub type Ring = Vec<(f64, f64)>;

pub fn vertex(x: f64, y: f64, z: f64) -> Vertex {
    Vertex { at: Point3::new(x, y, z), tol: Tol::RESOLUTION }
}

pub fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Ring {
    vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
}

/// A ring round the origin: one radius a direction, so it never crosses itself.
pub fn star(radii: &[f64]) -> Ring {
    let turn = std::f64::consts::TAU / radii.len() as f64;
    radii.iter().enumerate().map(|(i, r)| (r * (i as f64 * turn).cos(), r * (i as f64 * turn).sin())).collect()
}

pub fn points(ring: &Ring) -> Vec<Point2> {
    ring.iter().map(|p| Point2::new(p.0, p.1)).collect()
}

/// The upright prism on an outline with holes, from `z0` up by `height`. Rings may run either way.
pub fn prism(outline: &Ring, holes: &[Ring], z0: f64, height: f64) -> Draft {
    let mut d = Draft::default();
    let (mut low, mut high) = (vec![], vec![]);
    for (k, ring) in std::iter::once(outline).chain(holes).enumerate() {
        let flat: Vec<Point2> = ring.iter().map(|p| Point2::new(p.0, p.1)).collect();
        // Solid on the left of every ring: the outline counter-clockwise, a hole clockwise.
        let ring: Ring =
            if (polygon_area(&flat) > 0.0) == (k == 0) { ring.clone() } else { ring.iter().rev().copied().collect() };
        let (n, o) = (ring.len(), d.vertices.len());
        d.vertices.extend(ring.iter().map(|p| vertex(p.0, p.1, z0)));
        d.vertices.extend(ring.iter().map(|p| vertex(p.0, p.1, z0 + height)));
        for i in 0..n {
            let j = (i + 1) % n;
            let along = Vec3::new(ring[j].0 - ring[i].0, ring[j].1 - ring[i].1, 0.0);
            let plane = Plane::new(d.vertices[o + i].at, Dir3::new(along.cross(Dir3::Z.vec())).unwrap());
            d.faces.push(DraftFace { plane, loops: vec![vec![o + i, o + j, o + n + j, o + n + i]] });
        }
        low.push((o..o + n).rev().collect());
        high.push((o + n..o + 2 * n).collect());
    }
    d.faces.push(DraftFace { plane: Plane::new(Point3::new(0.0, 0.0, z0), -Dir3::Z), loops: low });
    d.faces.push(DraftFace { plane: Plane::new(Point3::new(0.0, 0.0, z0 + height), Dir3::Z), loops: high });
    d
}

pub fn cuboid() -> Draft {
    prism(&rect(0.0, 0.0, 4.0, 3.0), &[], 0.0, 2.0)
}

/// The frame of `docs/KERNEL.md` "Flat frame", with its opening from `left` to `right`.
pub fn frame(left: f64, right: f64) -> Draft {
    prism(&rect(0.0, 0.0, 1200.0, 1450.0), &[rect(left, 200.0, right, 1380.0)], 0.0, 90.0)
}

/// Faces on the planes of their first three vertices.
pub fn faces(vertices: &[(f64, f64, f64)], loops: &[&[usize]]) -> Draft {
    let vertices: Vec<Vertex> = vertices.iter().map(|p| vertex(p.0, p.1, p.2)).collect();
    let faces = loops.iter().map(|l| {
        let [a, b, c] = [l[0], l[1], l[2]].map(|v| vertices[v].at);
        DraftFace { plane: Plane::through(a, b, c).unwrap(), loops: vec![l.to_vec()] }
    });
    Draft { faces: faces.collect(), vertices }
}

/// Both drafts as one, the second's vertices after the first's.
pub fn with(mut a: Draft, b: Draft) -> Draft {
    let n = a.vertices.len();
    a.vertices.extend(b.vertices);
    a.faces.extend(b.faces.into_iter().map(|f| {
        let loops = f.loops.into_iter().map(|l| l.into_iter().map(|v| v + n).collect()).collect();
        DraftFace { plane: f.plane, loops }
    }));
    a
}

/// The same faces seen from the other side: solid and void change places.
pub fn inside_out(mut d: Draft) -> Draft {
    for f in &mut d.faces {
        f.plane = f.plane.reversed();
        f.loops.iter_mut().for_each(|l| l.reverse());
    }
    d
}

pub fn moved(mut d: Draft, by: &Transform) -> Draft {
    for v in &mut d.vertices {
        v.at = by.apply_point(v.at);
    }
    for f in &mut d.faces {
        f.plane = Plane::new(by.apply_point(f.plane.origin()), by.apply_dir(f.plane.normal()));
    }
    d
}

/// The same body listed in another order: vertices, faces, and where each loop starts.
pub fn shuffled(d: &Draft, seed: u64) -> Draft {
    let mut state = seed;
    let mut below = |n: usize| {
        // splitmix64
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (state ^ (state >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % n as u64) as usize
    };
    let mut order = |n: usize| {
        let mut o: Vec<usize> = (0..n).collect();
        (1..n).rev().for_each(|i| o.swap(i, below(i + 1)));
        o
    };
    let (vs, fs) = (order(d.vertices.len()), order(d.faces.len()));
    let mut new = vec![0; vs.len()];
    vs.iter().enumerate().for_each(|(i, v)| new[*v] = i);
    let faces = fs.iter().map(|f| {
        let mut f = d.faces[*f].clone();
        for l in &mut f.loops {
            l.iter_mut().for_each(|v| *v = new.get(*v).copied().unwrap_or(*v));
            let start = below(l.len().max(1));
            l.rotate_left(start);
        }
        f
    });
    Draft { faces: faces.collect(), vertices: vs.iter().map(|v| d.vertices[*v]).collect() }
}

/// The vertex at a place.
pub fn at(d: &Draft, x: f64, y: f64, z: f64) -> usize {
    d.vertices.iter().position(|v| v.at.distance(Point3::new(x, y, z)) < 0.1).expect("a vertex there")
}

/// The edge between two places.
pub fn edge(d: &Draft, a: (f64, f64, f64), b: (f64, f64, f64)) -> [usize; 2] {
    let (a, b) = (at(d, a.0, a.1, a.2), at(d, b.0, b.1, b.2));
    [a.min(b), a.max(b)]
}

/// The face that looks along `(x, y, z)` from farthest out.
pub fn facing(d: &Draft, x: f64, y: f64, z: f64) -> usize {
    let n = Vec3::new(x, y, z);
    let looks = |f: &&usize| d.faces[**f].plane.normal().vec().dot(n) > 0.999;
    let out = |f: &usize| d.faces[*f].plane.origin().to_vec().dot(n);
    let all: Vec<usize> = (0..d.faces.len()).collect();
    *all.iter().filter(looks).max_by(|a, b| out(a).total_cmp(&out(b))).expect("a face that way")
}
