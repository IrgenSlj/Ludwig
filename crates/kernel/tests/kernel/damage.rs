//! Drafts that are no solids. Each damage is made and named by place, so it runs on a body listed in any order.

use crate::rig::{
    at, cuboid, edge, faces, facing, frame, inside_out, moved, origin, plane, prism, rect, shuffled, vertex, with,
};
use ludwig_kernel::{Body, Draft, DraftFace, Fault, Part, Surface, Vertex};
use ludwig_math::curve::Plane;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_math::transform::Transform;
use ludwig_math::vec::{Dir3, Point3, Vec3};
use proptest::prelude::*;

/// What `damage` makes of a draft must be refused for exactly the reasons it names, in every order of the draft.
fn refused(what: &str, sound: &Draft, damage: impl Fn(&mut Draft) -> Vec<Fault>) {
    for seed in 0..40 {
        let mut d = if seed == 0 { sound.clone() } else { shuffled(sound, seed) };
        Body::new(d.clone()).unwrap_or_else(|f| panic!("{what}: sound before the damage, seed {seed}: {f:?}"));
        let mut want = damage(&mut d);
        sort_by(&mut want, |a, b| format!("{a:?}").cmp(&format!("{b:?}")));
        let mut got = Body::new(d).expect_err(what);
        sort_by(&mut got, |a, b| format!("{a:?}").cmp(&format!("{b:?}")));
        assert_eq!(got, want, "{what}, seed {seed}");
    }
}

fn low(faces: [usize; 2]) -> [usize; 2] {
    [faces[0].min(faces[1]), faces[0].max(faces[1])]
}

/// The box's right-hand face, `x = 4`, and its four edges with the neighbour over each.
fn right(d: &Draft) -> (usize, [([usize; 2], usize); 4]) {
    let (a, b, c, e) = ((4.0, 0.0, 0.0), (4.0, 3.0, 0.0), (4.0, 3.0, 2.0), (4.0, 0.0, 2.0));
    let way = |x, y, z| facing(d, x, y, z);
    let edges = [
        (edge(d, a, b), way(0.0, 0.0, -1.0)),
        (edge(d, b, c), way(0.0, 1.0, 0.0)),
        (edge(d, c, e), way(0.0, 0.0, 1.0)),
        (edge(d, e, a), way(0.0, -1.0, 0.0)),
    ];
    (way(1.0, 0.0, 0.0), edges)
}

#[test]
fn a_face_turned_over_missing_or_doubled_is_named_at_each_edge() {
    let profiles = [cuboid(), prism(&rect(0.0, 0.0, 4.0, 3.0).into_iter().rev().collect(), &[], 0.0, 2.0)];
    for sound in &profiles {
        refused("reversed use", sound, |d| {
            let (face, edges) = right(d);
            d.faces[face].loops[0].reverse();
            edges.map(|(edge, other)| Fault::SameWay { edge, faces: low([face, other]) }).to_vec()
        });
        refused("missing twin", sound, |d| {
            let (face, edges) = right(d);
            d.faces.remove(face);
            edges.map(|(edge, other)| Fault::Open { edge, face: other - usize::from(other > face) }).to_vec()
        });
        refused("the same face twice", sound, |d| {
            let (face, edges) = right(d);
            d.faces.push(d.faces[face].clone());
            let n = d.faces.len() - 1;
            edges
                .map(|(edge, other)| {
                    let [a, b] = low([face, other]);
                    Fault::Crowded { edge, faces: vec![a, b, n] }
                })
                .to_vec()
        });
    }
}

#[test]
fn lists_that_make_no_sense_are_named() {
    assert_eq!(Body::new(Draft::default()), Err(vec![Fault::Empty]));
    refused("a loop of two, one of unknown vertices, one with a repeat, a face without any", &cuboid(), |d| {
        let n = d.faces.len();
        let plane = plane(&d.faces[0]);
        for loops in [vec![vec![0, 1]], vec![vec![0, 1, 99]], vec![vec![0, 1, 2, 1]], vec![]] {
            d.faces.push(DraftFace::flat(plane, loops));
        }
        let ring = |face| Fault::Loop { face, ring: 0 };
        vec![ring(n), ring(n + 1), Fault::Twice { face: n + 2, vertex: 1 }, ring(n + 3)]
    });
    refused("a vertex nobody uses, and one that is nowhere", &cuboid(), |d| {
        let v = at(d, 4.0, 3.0, 2.0);
        d.vertices[v].at = Point3::new(f64::NAN, 3.0, 2.0);
        d.vertices.push(vertex(2.0, 2.0, 1.0));
        vec![Fault::Outside { vertex: v }, Fault::Unused { vertex: d.vertices.len() - 1 }]
    });
}

#[test]
fn bodies_that_touch_in_a_point_or_an_edge_alone_are_pinched_or_crowded() {
    let corner = [(0.0, 0.0, 0.0), (6.0, 0.0, 0.0), (0.0, 5.0, 0.0), (0.0, 0.0, 4.0)];
    let mirrored = corner.map(|p| (-p.0, -p.1, -p.2));
    let out: [&[usize]; 4] = [&[0, 2, 1], &[0, 1, 3], &[0, 3, 2], &[1, 2, 3]];
    let back: [&[usize]; 4] = [&[0, 1, 2], &[0, 3, 1], &[0, 2, 3], &[1, 3, 2]];
    refused("pinched vertex", &with(faces(&corner, &out), prism(&rect(10.0, 0.0, 12.0, 1.0), &[], 0.0, 1.0)), |d| {
        // A second corner grows from the first one's tip.
        let tip = at(d, 0.0, 0.0, 0.0);
        let (n, more) = (d.vertices.len(), faces(&mirrored, &back));
        d.vertices.extend(&more.vertices[1..]);
        for f in more.faces {
            let loops = vec![f.loops[0].iter().map(|s| if s.from == 0 { tip } else { n + s.from - 1 }).collect()];
            d.faces.push(DraftFace::flat(plane(&f), loops));
        }
        vec![Fault::Pinched { vertex: tip, fans: 2 }]
    });
}

#[test]
fn a_vertex_off_its_plane_is_named_unless_its_tolerance_covers_it() {
    let lift = |d: &mut Draft, tol: f64| {
        let v = at(d, 4.0, 3.0, 2.0);
        d.vertices[v] = Vertex { at: Point3::new(4.0, 3.0, 2.0625), tol: Tol::new(tol).unwrap() };
        v
    };
    refused("off-plane corner", &cuboid(), |d| {
        let vertex = lift(d, 1e-6);
        vec![Fault::Off { part: Part::Vertex(vertex), face: facing(d, 0.0, 0.0, 1.0), by: 0.0625 }]
    });
    let mut loose = cuboid();
    lift(&mut loose, 0.07);
    assert!(Body::new(loose).is_ok());
    // A plane that is not a number holds nothing.
    refused("no plane", &cuboid(), |d| {
        let face = facing(d, 1.0, 0.0, 0.0);
        *origin(&mut d.faces[face]) = Point3::new(f64::NAN, 0.0, 0.0);
        let got = Body::new(d.clone()).unwrap_err();
        assert!(got.len() == 4 && got.iter().all(|f| matches!(f, Fault::Off { face: g, .. } if *g == face)));
        d.faces[face].surface = Surface::Plane(Plane::new(Point3::new(4.5, 0.0, 0.0), Dir3::X));
        let on = [(4.0, 0.0, 0.0), (4.0, 3.0, 0.0), (4.0, 3.0, 2.0), (4.0, 0.0, 2.0)];
        on.map(|p| Fault::Off { part: Part::Vertex(at(d, p.0, p.1, p.2)), face, by: 0.5 }).to_vec()
    });
}

fn meet(a: Part, b: Part) -> Fault {
    Fault::Meet { a, b }
}

fn edges(e: [usize; 2], g: [usize; 2]) -> Fault {
    let (a, b) = if e < g { (e, g) } else { (g, e) };
    meet(Part::Edge(a), Part::Edge(b))
}

#[test]
fn an_outline_that_crosses_itself_is_named_where_it_crosses() {
    // The last two corners change places, so the sides to the left and right cross in both caps.
    let crossed = [(0.0, 0.0), (10.0, 0.0), (0.0, 6.0), (10.0, 8.0)];
    for seed in 0..40 {
        for ring in [crossed.to_vec(), crossed.iter().rev().copied().collect()] {
            let d = shuffled(&prism(&ring, &[], 0.0, 5.0), seed);
            let crossing = |z| edges(edge(&d, (10.0, 0.0, z), (0.0, 6.0, z)), edge(&d, (10.0, 8.0, z), (0.0, 0.0, z)));
            let got = Body::new(d.clone()).unwrap_err();
            assert_eq!(got.len(), 2, "{got:?}");
            assert!(got.contains(&crossing(0.0)) && got.contains(&crossing(5.0)), "{got:?}");
        }
    }
}

#[test]
fn parts_that_run_into_each_other_are_named() {
    // A post through the box's top: its four uprights pierce it, and its foot stays inside.
    refused("a post through the top", &with(cuboid(), prism(&rect(10.0, 1.0, 11.0, 2.0), &[], 1.0, 2.5)), |d| {
        for v in d.vertices.iter_mut().filter(|v| v.at.x > 9.0) {
            v.at.x -= 9.0;
        }
        for f in d.faces.iter_mut().filter(|f| plane(f).origin().x > 9.0) {
            origin(f).x -= 9.0;
        }
        let top = facing(&cuboid_only(d), 0.0, 0.0, 1.0);
        let upright = |x, y| meet(Part::Edge(edge(d, (x, y, 1.0), (x, y, 3.5))), Part::Face(top));
        vec![upright(1.0, 1.0), upright(2.0, 1.0), upright(2.0, 2.0), upright(1.0, 2.0)]
    });
}

#[test]
fn parts_nearer_than_their_tolerances_are_named_by_the_smallest_that_meet() {
    // A tower standing on a box touches its top without crossing it: the four corners of its foot name it.
    let tower = with(prism(&rect(0.0, 0.0, 9.0, 9.0), &[], 0.0, 2.0), prism(&rect(3.0, 3.0, 5.0, 5.0), &[], 2.0, 7.0));
    for seed in 0..40 {
        let d = shuffled(&tower, seed);
        let top = (0..d.faces.len()).find(|f| {
            d.faces[*f].loops[0].contains(&at(&d, 9.0, 9.0, 2.0).into()) && plane(&d.faces[*f]).normal() == Dir3::Z
        });
        let mut feet = [(3.0, 3.0), (5.0, 3.0), (5.0, 5.0), (3.0, 5.0)].map(|(x, y)| at(&d, x, y, 2.0));
        sort_by(&mut feet, |a, b| a.cmp(b));
        assert_eq!(
            Body::new(d),
            Err(feet.map(|v| meet(Part::Vertex(v), Part::Face(top.unwrap()))).to_vec()),
            "seed {seed}"
        );
    }
    // An opening whose tip comes within the tolerance of the outer side, and an outline with two corners as close.
    let tip = prism(&rect(0.0, 0.0, 9.0, 9.0), &[vec![(1.5e-6, 4.0), (2.0, 3.0), (2.0, 5.0)]], 0.0, 1.0);
    let side = |z| edge(&tip, (0.0, 9.0, z), (0.0, 0.0, z));
    let touch = |z: f64| meet(Part::Vertex(at(&tip, 0.0, 4.0, z)), Part::Edge(side(z)));
    assert_eq!(Body::new(tip.clone()), Err(vec![touch(0.0), touch(1.0)]));
    let close = prism(&vec![(0.0, 0.0), (9.0, 0.0), (9.0, 1.5e-6), (0.0, 5.0)], &[], 0.0, 1.0);
    let pair = |v| meet(Part::Vertex(v), Part::Vertex(v + 1));
    assert_eq!(Body::new(close), Err(vec![pair(1), pair(5)]));
    // Just beyond both tolerances, the same outline is a solid.
    assert!(Body::new(prism(&vec![(0.0, 0.0), (9.0, 0.0), (9.0, 2.5e-6), (0.0, 5.0)], &[], 0.0, 1.0)).is_ok());
}

/// The draft with every face that does not belong to the 4 × 3 × 2 box pushed out of the way, for looking faces up.
fn cuboid_only(d: &Draft) -> Draft {
    let mut d = d.clone();
    for f in &mut d.faces {
        let of_box = f.loops[0].iter().all(|s| [0.0, 4.0].contains(&d.vertices[s.from].at.x));
        if !of_box {
            f.surface = Surface::Plane(Plane::new(Point3::new(0.0, 0.0, -1e3), plane(f).normal()));
        }
    }
    d
}

#[test]
fn faces_lying_on_each_other_or_crossing_between_their_corners_are_named() {
    let square = [(0.0, 0.0, 0.0), (4.0, 0.0, 0.0), (4.0, 4.0, 0.0), (0.0, 4.0, 0.0)];
    assert_eq!(Body::new(faces(&square[..3], &[&[0, 1, 2], &[0, 2, 1]])), Err(vec![Fault::Folded { faces: [0, 1] }]));
    let quilt = faces(&square, &[&[0, 3, 2, 1], &[0, 1, 2], &[0, 2, 3]]);
    assert_eq!(Body::new(quilt), Err(vec![meet(Part::Edge([0, 2]), Part::Face(0))]));
    // Two kites cross along the line between the two vertices they share, and four triangles close the skin.
    let v = [(0.0, 0.0, 0.0), (0.0, 0.0, 10.0), (5.0, 0.0, 5.0), (-5.0, 0.0, 5.0), (0.0, 5.0, 5.0), (0.0, -5.0, 5.0)];
    let kites: [&[usize]; 6] = [&[0, 2, 1, 3], &[0, 4, 1, 5], &[0, 3, 4], &[3, 1, 4], &[2, 0, 5], &[1, 2, 5]];
    assert_eq!(Body::new(faces(&v, &kites)), Err(vec![meet(Part::Face(0), Part::Face(1))]));
}

#[test]
fn loops_the_wrong_way_round_and_holes_outside_are_named() {
    let hole = rect(1.0, 1.0, 2.0, 2.0);
    let ring = |face| Fault::Astray { face, ring: 1 };
    // The opening stands beside the box instead of in it.
    refused(
        "a hole beside the outline",
        &prism(&rect(0.0, 0.0, 4.0, 3.0), std::slice::from_ref(&hole), 0.0, 2.0),
        |d| {
            for v in d.vertices.iter_mut().filter(|v| (0.5..2.5).contains(&v.at.x)) {
                v.at.x += 9.0;
            }
            for f in d.faces.iter_mut().filter(|f| (0.5..2.5).contains(&plane(f).origin().x)) {
                origin(f).x += 9.0;
            }
            vec![ring(facing(d, 0.0, 0.0, 1.0)), ring(facing(d, 0.0, 0.0, -1.0))]
        },
    );
    refused("planes that face inwards", &frame(110.0, 1090.0), |d| {
        let face = facing(d, 0.0, 0.0, 1.0);
        d.faces[face].surface = Surface::Plane(plane(&d.faces[face]).reversed());
        vec![Fault::Turned { face, ring: 0 }, Fault::Turned { face, ring: 1 }]
    });
}

#[test]
fn a_shell_with_its_solid_on_the_wrong_side_is_named_once() {
    let first = |shell: std::ops::Range<usize>| Err(vec![Fault::InsideOut { face: shell.start }]);
    assert_eq!(Body::new(inside_out(cuboid())), first(0..6));
    // A solid inside a solid, and a cavity in the open air.
    let small = prism(&rect(1.0, 1.0, 3.0, 2.0), &[], 0.5, 1.0);
    assert_eq!(Body::new(with(cuboid(), small.clone())), first(6..12));
    assert_eq!(Body::new(with(prism(&rect(9.0, 0.0, 12.0, 1.0), &[], 0.0, 1.0), inside_out(small))), first(6..12));
}

/// Each shell asked about each, over all faces every time, was most of the 15 s in which a union of many posts gave no answer (a
/// night's find). Among them one post has a cavity with a solid in it, and each of the three is still seen to lie as it does.
#[test]
fn a_thousand_shells_lie_beside_each_other_and_in_one_another() {
    let post = |k: u32, from: f64, to: f64| {
        let (x, y) = (f64::from(k % 40) * 20.0, f64::from(k / 40) * 20.0);
        prism(&rect(x + from, y + from, x + to, y + to), &[], from, to - from)
    };
    let mut posts = (0..1200).map(|k| post(k, 0.0, 9.0)).reduce(with).unwrap();
    posts = with(with(posts, inside_out(post(618, 1.0, 8.0))), post(618, 2.0, 7.0));
    let body = Body::new(posts.clone()).unwrap();
    assert_eq!((body.counts().shells, body.solids()), (1202, 1201));
    let face = posts.faces.len();
    assert_eq!(Body::new(with(posts, post(618, 3.0, 6.0))).unwrap_err(), [Fault::InsideOut { face }]);
}

#[test]
fn a_fault_reads_as_a_sentence() {
    let mut d = cuboid();
    d.faces.pop();
    let said: Vec<String> = Body::new(d).unwrap_err().iter().map(Fault::to_string).collect();
    assert_eq!(said[0], "edge 4-5 belongs to face 0 alone: the body is open");
}

/// How far apart two convex drafts are along the axes that can separate them (faces' normals, and edges across edges):
/// the widest gap, negative by the smallest overlap when none separates them.
fn gap(a: &Draft, b: &Draft) -> f64 {
    let normals = |d: &Draft| -> Vec<Vec3> { d.faces.iter().map(|f| plane(f).normal().vec()).collect() };
    let (na, nb) = (normals(a), normals(b));
    // A box's edges run along its normals.
    let across = na.iter().flat_map(|u| nb.iter().map(|v| u.cross(*v)));
    let axes = na.iter().chain(&nb).copied().chain(across).filter_map(Dir3::new);
    let reach = |d: &Draft, n: Vec3| {
        let along = d.vertices.iter().map(|v| v.at.to_vec().dot(n));
        along.fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)))
    };
    axes.map(|n| {
        let ((a0, a1), (b0, b1)) = (reach(a, n.vec()), reach(b, n.vec()));
        (b0 - a1).max(a0 - b1)
    })
    .fold(f64::MIN, f64::max)
}

proptest! {
    /// Two boxes anywhere: the check finds them apart, one in the other or running into each other, as separating axes
    /// and a look at the corners say.
    #[test]
    fn two_boxes_meet_exactly_when_no_axis_separates_them(
        size in (0.2..8.0f64, 0.2..8.0f64, 0.2..8.0f64), axis in (-1.0..1.0f64, -1.0..1.0f64, 0.1..1.0f64),
        degrees in prop_oneof![-180.0..180.0f64, Just(0.0), Just(90.0)], to in (-9.0..9.0f64, -9.0..9.0f64, -9.0..9.0f64),
        seed in any::<u64>(),
    ) {
        let fixed = prism(&rect(-4.0, -3.0, 4.0, 3.0), &[], -2.0, 4.0);
        let turn = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(axis.0, axis.1, axis.2)).unwrap(), degrees);
        let place = turn.then(&Transform::translation(Vec3::new(to.0, to.1, to.2)));
        let loose = moved(prism(&rect(0.0, 0.0, size.0, size.1), &[], 0.0, size.2), &place);
        let inside = |d: &Draft, o: &Draft| {
            d.vertices.iter().all(|v| o.faces.iter().all(|f| plane(f).signed_distance(v.at) < 0.0))
        };
        let nested = inside(&loose, &fixed) || inside(&fixed, &loose);
        let apart = gap(&fixed, &loose);
        prop_assume!(apart.abs() > 1e-5);
        let got = Body::new(shuffled(&with(fixed, loose), seed));
        match got {
            Ok(b) => prop_assert!(apart > 0.0 && b.counts().shells == 2),
            Err(f) if nested => prop_assert!(matches!(f[..], [Fault::InsideOut { .. }]), "{f:?}"),
            Err(f) => prop_assert!(apart < 0.0 && f.iter().all(|f| matches!(f, Fault::Meet { .. })), "{apart} {f:?}"),
        }
    }
}
