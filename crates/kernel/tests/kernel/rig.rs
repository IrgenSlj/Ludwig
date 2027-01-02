//! Drafts to test with: prisms on any outline with holes, and the ways to list, turn and find their parts.

use ludwig_kernel::{Bend, Cylinder, Draft, DraftArc, DraftFace, Step, Surface, Vertex};
use ludwig_math::area::{Span, loop_area};
use ludwig_math::curve::Plane;
use ludwig_math::tol::Tol;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point2, Point3, Vec3};

pub type Ring = Vec<(f64, f64)>;

/// A ring of lines and arcs: each corner, and how the ring goes on to the next.
pub type Round = Vec<((f64, f64), Span)>;

pub fn arc(x: f64, y: f64, ccw: bool) -> Span {
    Span::Arc { center: Point2::new(x, y), ccw }
}

/// A circle in two halves.
pub fn circle(x: f64, y: f64, r: f64) -> Round {
    vec![((x + r, y), arc(x, y, true)), ((x - r, y), arc(x, y, true))]
}

pub fn straight(ring: &Ring) -> Round {
    ring.iter().map(|p| (*p, Span::Line)).collect()
}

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
    round_prism(&straight(outline), &holes.iter().map(straight).collect::<Vec<_>>(), z0, height)
}

/// The same ring the other way round.
fn turned(ring: &Round) -> Round {
    let n = ring.len();
    let back = |i: usize| match ring[(2 * n - 2 - i) % n].1 {
        Span::Line => Span::Line,
        Span::Arc { center, ccw } => Span::Arc { center, ccw: !ccw },
        Span::Free { .. } => unreachable!("these outlines are lines and arcs"),
    };
    (0..n).map(|i| (ring[n - 1 - i].0, back(i))).collect()
}

/// [`prism`] on rings of lines and arcs.
pub fn round_prism(outline: &Round, holes: &[Round], z0: f64, height: f64) -> Draft {
    let mut d = Draft::default();
    let (mut low, mut high) = (vec![], vec![]);
    for (k, ring) in std::iter::once(outline).chain(holes).enumerate() {
        let flat: Vec<Point2> = ring.iter().map(|p| Point2::new(p.0.0, p.0.1)).collect();
        let spans: Vec<Span> = ring.iter().map(|p| p.1).collect();
        // Solid on the left of every ring: the outline counter-clockwise, a hole clockwise.
        let left = (loop_area(&flat, &spans, Tol::RESOLUTION).unwrap() > 0.0) == (k == 0);
        let ring = if left { ring.clone() } else { turned(ring) };
        let (n, o) = (ring.len(), d.vertices.len());
        d.vertices.extend(ring.iter().map(|p| vertex(p.0.0, p.0.1, z0)));
        d.vertices.extend(ring.iter().map(|p| vertex(p.0.0, p.0.1, z0 + height)));
        let mut arcs = vec![];
        for i in 0..n {
            let j = (i + 1) % n;
            let surface = match ring[i].1 {
                Span::Line => {
                    let along = Vec3::new(ring[j].0.0 - ring[i].0.0, ring[j].0.1 - ring[i].0.1, 0.0);
                    arcs.push(None);
                    Surface::Plane(Plane::new(d.vertices[o + i].at, Dir3::new(along.cross(Dir3::Z.vec())).unwrap()))
                }
                Span::Free { .. } => unreachable!("these outlines are lines and arcs"),
                Span::Arc { center: c, ccw } => {
                    arcs.push(Some(d.arcs.len()));
                    let axis = if ccw { Dir3::Z } else { -Dir3::Z };
                    let center = |z| Point3::new(c.x, c.y, z);
                    d.arcs.push(DraftArc { center: center(z0), axis, ends: [o + i, o + j], bend: Bend::Circle });
                    d.arcs.push(DraftArc {
                        center: center(z0 + height),
                        axis,
                        ends: [o + n + i, o + n + j],
                        bend: Bend::Circle,
                    });
                    let axis = Frame::new(center(z0), Dir3::Z, None);
                    Surface::Cylinder(Cylinder { axis, radius: c.distance(points(&vec![ring[i].0])[0]), hollow: !ccw })
                }
            };
            let steps = [(o + i, arcs[i]), (o + j, None), (o + n + j, arcs[i].map(|a| a + 1)), (o + n + i, None)];
            d.faces.push(DraftFace { surface, loops: vec![steps.map(|(from, arc)| Step { from, arc }).to_vec()] });
        }
        low.push((0..n).rev().map(|i| Step { from: o + i, arc: arcs[(i + n - 1) % n] }).collect());
        high.push((0..n).map(|i| Step { from: o + n + i, arc: arcs[i].map(|a| a + 1) }).collect());
    }
    let cap = |z, normal| Surface::Plane(Plane::new(Point3::new(0.0, 0.0, z), normal));
    d.faces.push(DraftFace { surface: cap(z0, -Dir3::Z), loops: low });
    d.faces.push(DraftFace { surface: cap(z0 + height, Dir3::Z), loops: high });
    d
}

/// The plane of a flat face.
pub fn plane(f: &DraftFace) -> Plane {
    f.surface.plane().expect("a flat face")
}

/// Where a face's surface has its origin.
pub fn origin(f: &mut DraftFace) -> &mut Point3 {
    match &mut f.surface {
        Surface::Plane(p) => &mut p.frame.origin,
        Surface::Cylinder(c) => &mut c.axis.origin,
        Surface::Turned(t) => &mut t.axis.origin,
        Surface::Rising(r) => &mut r.of.axis.origin,
    }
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
        DraftFace::flat(Plane::through(a, b, c).unwrap(), vec![l.to_vec()])
    });
    Draft { faces: faces.collect(), vertices, arcs: vec![] }
}

/// Both drafts as one, the second's vertices after the first's.
pub fn with(mut a: Draft, b: Draft) -> Draft {
    let (n, m) = (a.vertices.len(), a.arcs.len());
    a.vertices.extend(b.vertices);
    a.arcs.extend(b.arcs.into_iter().map(|c| DraftArc { ends: c.ends.map(|v| v + n), ..c }));
    let more = |s: Step| Step { from: s.from + n, arc: s.arc.map(|a| a + m) };
    a.faces.extend(b.faces.into_iter().map(|f| {
        let loops = f.loops.into_iter().map(|l| l.into_iter().map(more).collect()).collect();
        DraftFace { surface: f.surface, loops }
    }));
    a
}

/// The same faces seen from the other side: solid and void change places.
pub fn inside_out(mut d: Draft) -> Draft {
    for f in &mut d.faces {
        match &mut f.surface {
            Surface::Plane(p) => *p = p.reversed(),
            Surface::Cylinder(c) => c.hollow = !c.hollow,
            Surface::Turned(_) | Surface::Rising(_) => unreachable!("no draft here is turned"),
        }
        for l in &mut f.loops {
            let n = l.len();
            *l = (0..n).map(|i| Step { from: l[n - 1 - i].from, arc: l[(2 * n - 2 - i) % n].arc }).collect();
        }
    }
    d
}

pub fn moved(mut d: Draft, by: &Transform) -> Draft {
    for v in &mut d.vertices {
        v.at = by.apply_point(v.at);
    }
    for a in &mut d.arcs {
        (a.center, a.axis) = (by.apply_point(a.center), by.apply_dir(a.axis));
    }
    for f in &mut d.faces {
        let at = |f: Frame| Frame::new(by.apply_point(f.origin), by.apply_dir(f.z()), None);
        match &mut f.surface {
            Surface::Plane(p) => p.frame = at(p.frame),
            Surface::Cylinder(c) => c.axis = at(c.axis),
            Surface::Turned(t) => t.axis = at(t.axis),
            // Its frame says where it starts, so it would have to turn along.
            Surface::Rising(_) => unreachable!("no draft here rises"),
        }
    }
    d
}

/// The same body listed in another order: vertices, arcs and which way each runs, faces, and where each loop starts.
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
    let (vs, fs, cs) = (order(d.vertices.len()), order(d.faces.len()), order(d.arcs.len()));
    let places = |o: &[usize]| {
        let mut new = vec![0; o.len()];
        o.iter().enumerate().for_each(|(i, v)| new[*v] = i);
        new
    };
    let (new, bent) = (places(&vs), places(&cs));
    let arcs = cs.iter().map(|a| {
        let a = d.arcs[*a].clone();
        let [from, to] = a.ends.map(|v| new[v]);
        if below(2) == 0 {
            DraftArc { ends: [from, to], ..a }
        } else {
            DraftArc { ends: [to, from], axis: -a.axis, ..a }
        }
    });
    let arcs = arcs.collect();
    let faces = fs.iter().map(|f| {
        let mut f = d.faces[*f].clone();
        for l in &mut f.loops {
            for s in l.iter_mut() {
                s.from = new.get(s.from).copied().unwrap_or(s.from);
                s.arc = s.arc.map(|a| bent[a]);
            }
            let start = below(l.len().max(1));
            l.rotate_left(start);
        }
        f
    });
    Draft { faces: faces.collect(), vertices: vs.iter().map(|v| d.vertices[*v]).collect(), arcs }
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
    let looks = |f: &&usize| matches!(d.faces[**f].surface, Surface::Plane(p) if p.normal().vec().dot(n) > 0.999);
    let out = |f: &usize| plane(&d.faces[*f]).origin().to_vec().dot(n);
    let all: Vec<usize> = (0..d.faces.len()).collect();
    *all.iter().filter(looks).max_by(|a, b| out(a).total_cmp(&out(b))).expect("a face that way")
}
