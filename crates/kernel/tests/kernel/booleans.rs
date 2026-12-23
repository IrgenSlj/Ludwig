//! Two bodies made one, against answers known without geometry: cells on a grid, volumes that must add up, sweeps.

use crate::rig::{self, circle, cuboid, moved, points, prism, rect, round_prism, star, straight, with};
use ludwig_kernel::{Body, Draft, Fault, Join, Joined, Operand, Part, Refusal, Source, join, sweep};
use ludwig_math::area::Span;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point3, Vec3};
use proptest::prelude::*;
use std::f64::consts::PI;

const N: usize = 4;
type Cells = [bool; N * N * N];

fn cell(x: usize, y: usize, z: usize) -> usize {
    x + N * (y + N * z)
}

/// Whether a cell is solid; those outside the grid are not.
fn solid(c: &Cells, [x, y, z]: [usize; 3]) -> bool {
    // Counted from 1, so 0 is outside.
    let within = |i: usize| (1..=N).contains(&i);
    within(x) && within(y) && within(z) && c[cell(x - 1, y - 1, z - 1)]
}

/// Whether the cells are a solid: none meet in an edge or a corner alone, nor does what is empty.
fn sound(c: &Cells) -> bool {
    let corners = (0..=N).flat_map(|x| (0..=N).flat_map(move |y| (0..=N).map(move |z| [x, y, z])));
    corners.into_iter().all(|[x, y, z]| {
        let eight: Vec<bool> = (0..8).map(|i| solid(c, [x + (i & 1), y + (i >> 1 & 1), z + (i >> 2)])).collect();
        [true, false].into_iter().all(|kind| {
            let all: Vec<usize> = (0..8).filter(|i| eight[*i] == kind).collect();
            let mut seen: Vec<usize> = all.first().copied().into_iter().collect();
            let mut i = 0;
            while i < seen.len() {
                for next in [seen[i] ^ 1, seen[i] ^ 2, seen[i] ^ 4] {
                    if eight[next] == kind && !seen.contains(&next) {
                        seen.push(next);
                    }
                }
                i += 1;
            }
            seen.len() == all.len()
        })
    })
}

/// Of each direction, where a box starts and ends.
type Block = [(usize, usize); 3];

fn block([x, y, z]: Block) -> Draft {
    let mm = |i: usize| 100.0 * i as f64;
    prism(&rect(mm(x.0), mm(y.0), mm(x.1), mm(y.1)), &[], mm(z.0), mm(z.1 - z.0))
}

fn fill([x, y, z]: Block) -> Cells {
    let within = |(a, b): (usize, usize), i: usize| (a..b).contains(&i);
    std::array::from_fn(|i| within(x, i % N) && within(y, i / N % N) && within(z, i / (N * N)))
}

fn blocks() -> impl Strategy<Value = Block> {
    let side = || (0..N, 1..=N).prop_map(|(a, long)| (a, (a + long).min(N)));
    [side(), side(), side()]
}

fn how() -> impl Strategy<Value = Join> {
    prop_oneof![Just(Join::Union), Just(Join::Cut), Just(Join::Common)]
}

fn combine(a: bool, b: bool, how: Join) -> bool {
    match how {
        Join::Union => a || b,
        Join::Cut => a && !b,
        Join::Common => a && b,
    }
}

fn turn(axis: (f64, f64, f64), degrees: f64, far: f64) -> Transform {
    let axis = Dir3::new(Vec3::new(axis.0, axis.1, axis.2)).unwrap();
    Transform::rotation(Point3::new(70.0, -30.0, 5.0), axis, degrees).then(&Transform::translation(Vec3::new(
        far,
        -far,
        0.5 * far,
    )))
}

fn cells_agree(first: Block, steps: &[(Block, Join)], place: &Transform) -> Result<usize, TestCaseError> {
    let (mut body, mut cells) = (Body::new(moved(block(first), place)).unwrap(), fill(first));
    let mut made = 0;
    for (b, how) in steps {
        let next = fill(*b);
        let want: Cells = std::array::from_fn(|i| combine(cells[i], next[i], *how));
        let count = want.iter().filter(|c| **c).count();
        match join(&body, &Body::new(moved(block(*b), place)).unwrap(), *how) {
            Ok(Joined { body: b, sources }) => {
                prop_assert!(sound(&want), "made of cells that are no solid");
                prop_assert_eq!(sources.len(), b.counts().faces);
                let volume = b.measures().volume / 1e6;
                prop_assert!((volume - count as f64).abs() < 1e-6, "{volume} for {count}");
                (body, cells, made) = (b, want, made + 1);
            }
            Err(Refusal::Nothing) => prop_assert_eq!(count, 0),
            // One face through a corner twice is a limit of the body's own.
            Err(Refusal::Unsound { fault: Fault::Twice { .. }, .. }) => {}
            Err(e) => prop_assert!(!sound(&want), "{e}"),
        }
    }
    Ok(made)
}

/// One of about two million random cases of `blocks_a_hair_off_the_grid_are_never_wrong` stopped here (2026-12-23).
#[test]
fn a_block_a_hair_off_a_step_a_hair_wide() {
    let far = -221_698.987_419_964_4;
    let at = |b: Block, off: [f64; 3]| {
        let off = Vec3::new(off[0], off[1], off[2]) * 1e-6;
        Body::new(moved(block(b), &Transform::translation(off + Vec3::new(far, -far, 0.5 * far)))).unwrap()
    };
    let steps = [
        ([(3, 4), (1, 3), (0, 4)], Join::Cut, [-2.679_660_548_165_403_4, 0.0, 0.0], 3.0),
        ([(1, 4), (2, 4), (3, 4)], Join::Union, [0.0; 3], 7.0),
        (
            [(2, 4), (2, 3), (2, 3)],
            Join::Union,
            [2.553_054_383_670_21, -1.441_559_000_019_156_7, -1.674_449_689_594_026_2],
            9.0,
        ),
    ];
    let mut body = at([(0, 4), (2, 3), (3, 4)], [0.0; 3]);
    for (b, how, off, cells) in steps {
        match join(&body, &at(b, off), how) {
            Ok(j) => {
                let volume = j.body.measures().volume / 1e6;
                assert!((volume - cells).abs() < 1e-5, "{volume} for {cells}");
                body = j.body;
            }
            // Only the last: its edge crosses two that lie nearer than their tolerances.
            Err(e) => assert!(cells == 9.0 && matches!(e, Refusal::Unclear { .. }), "{cells}: {e}"),
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    /// Blocks on a grid, one after another: every result has the volume of its cells, and is refused only when they
    /// make no solid.
    #[test]
    fn blocks_on_a_grid_make_what_their_cells_do(
        first in blocks(), steps in prop::collection::vec((blocks(), how()), 1..7),
    ) {
        cells_agree(first, &steps, &Transform::translation(Vec3::new(0.0, 0.0, 0.0)))?;
    }

    /// The same turned anywhere and moved up to 8.5 km out, where every corner is a rounding off its place.
    #[test]
    fn and_the_same_turned_and_far_out(
        first in blocks(), steps in prop::collection::vec((blocks(), how()), 1..7),
        axis in (-1.0..1.0f64, -1.0..1.0f64, 0.1..1.0f64), degrees in -180.0..180.0f64, far in -8.5e6..8.5e6f64,
    ) {
        cells_agree(first, &steps, &turn(axis, degrees, far))?;
    }

    /// Every block a few millionths of a mm off its place: what is made still has the volume of its cells, and what is
    /// not is refused by name.
    #[test]
    fn blocks_a_hair_off_the_grid_are_never_wrong(
        first in blocks(), steps in prop::collection::vec((blocks(), how(), prop::array::uniform3(-3.0..3.0f64)), 1..5),
        axis in (-1.0..1.0f64, -1.0..1.0f64, 0.1..1.0f64), degrees in -180.0..180.0f64, far in -8.5e6..8.5e6f64,
    ) {
        let place = turn(axis, degrees, far);
        let (mut body, mut cells) = (Body::new(moved(block(first), &place)).unwrap(), fill(first));
        for (b, how, off) in &steps {
            let off = Transform::translation(Vec3::new(off[0], off[1], off[2]) * 1e-6).then(&place);
            let next = fill(*b);
            let want: Cells = std::array::from_fn(|i| combine(cells[i], next[i], *how));
            let count = want.iter().filter(|c| **c).count() as f64;
            match join(&body, &Body::new(moved(block(*b), &off)).unwrap(), *how) {
                Ok(j) => {
                    let volume = j.body.measures().volume / 1e6;
                    prop_assert!((volume - count).abs() < 1e-5, "{volume} for {count}");
                    (body, cells) = (j.body, want);
                }
                Err(Refusal::Nothing) => prop_assert_eq!(count, 0.0),
                Err(_) => {}
            }
        }
    }

    /// Slanting bodies have no such cells, but what is in both is counted twice in the two.
    #[test]
    fn slanting_bodies_add_up(
        one in prop::collection::vec(200.0..900.0f64, 3..9), two in prop::collection::vec(200.0..900.0f64, 3..9),
        heights in (50.0..900.0f64, 50.0..900.0f64), axis in (-1.0..1.0f64, -1.0..1.0f64, 0.1..1.0f64),
        degrees in -180.0..180.0f64, by in -300.0..300.0f64,
    ) {
        let a = Body::new(prism(&star(&one), &[], 0.0, heights.0)).unwrap();
        let b = Body::new(moved(prism(&star(&two), &[], 0.0, heights.1), &turn(axis, degrees, by))).unwrap();
        let volume = |how, x: &Body, y: &Body| match join(x, y, how) {
            Ok(j) => Ok(j.body.measures().volume),
            Err(Refusal::Nothing) => Ok(0.0),
            // A sliver thinner than the tolerances, a few times in 100,000.
            Err(Refusal::Unsound { fault: Fault::Meet { .. }, .. }) => Err(TestCaseError::reject("a sliver")),
            Err(e) => Err(TestCaseError::fail(format!("{how:?}: {e}"))),
        };
        let (va, vb) = (a.measures().volume, b.measures().volume);
        let both = volume(Join::Common, &a, &b)?;
        let near = |x: f64, y: f64| (x - y).abs() < 1e-6 * (va + vb);
        prop_assert!(near(volume(Join::Union, &a, &b)? + both, va + vb));
        prop_assert!(near(volume(Join::Cut, &a, &b)? + both, va));
        prop_assert!(near(volume(Join::Cut, &b, &a)? + both, vb));
        prop_assert!(near(volume(Join::Union, &b, &a)? + both, va + vb));
    }
}

/// A frame cut from a box is the frame swept with its opening: the same volume, and round every face, by its name, the
/// same edges the same way.
#[test]
fn a_frame_cut_from_a_box_is_the_swept_one() {
    let ring = |r: &rig::Ring| points(r).into_iter().map(|p| (p, Span::Line)).collect::<Vec<_>>();
    let made = |rings: &[Vec<_>], z, depth| {
        sweep(rings, &Frame::new(Point3::new(0.0, 0.0, z), Dir3::Z, Some(Dir3::X)), depth, Tol::RESOLUTION).unwrap()
    };
    // Each edge once for each of its faces, from where that face runs.
    let edges = |b: &Body, name: &dyn Fn(usize) -> Source| {
        let xyz = |v: usize| b.vertex(v).map(|v| [v.at.x, v.at.y, v.at.z]).unwrap();
        let mut all: Vec<_> = b
            .joints()
            .flat_map(|j| {
                let [p, q] = j.ends.map(xyz);
                [(name(j.faces[0]), p, q), (name(j.faces[1]), q, p)]
            })
            .collect();
        sort_by(&mut all, |a, b| a.partial_cmp(b).unwrap());
        all
    };
    let outline = ring(&rect(0.0, 0.0, 1200.0, 1450.0));
    for (left, right, want) in [(110.0, 1090.0, 52_524_000.0), (100.0, 1100.0, 50_400_000.0)] {
        let opening = ring(&rect(left, 200.0, right, 1380.0));
        let swept = made(&[outline.clone(), opening.clone()], 0.0, 90.0);
        let whole = made(std::slice::from_ref(&outline), 0.0, 90.0);
        // Flush with both sides, reaching past them, and flush with one.
        for (z, depth) in [(0.0, 90.0), (-10.0, 110.0), (0.0, 110.0)] {
            let tool = made(std::slice::from_ref(&opening), z, depth);
            let Joined { body, sources } = join(&whole.body, &tool.body, Join::Cut).unwrap();
            let name = |f: usize| match (sources[f], tool.sources.get(sources[f].1)) {
                ((Operand::First, f), _) => whole.sources[f],
                (_, Some(Source::Side { span, .. })) => Source::Side { ring: 1, span: *span },
                other => panic!("an end of the opening is left: {other:?}"),
            };
            assert_eq!((body.counts(), body.genus()), (swept.body.counts(), 1));
            assert_eq!(edges(&body, &name), edges(&swept.body, &|f| swept.sources[f]));
            assert!((body.measures().volume - want).abs() < 1e-3, "{}", body.measures().volume);
        }
    }
}

/// A block against another's side, and one through it, moved by millionths of a mm: near enough is touching, and what
/// lies between is refused by name.
#[test]
fn a_hair_off_is_touching_or_refused_by_name() {
    let base = Body::new(cuboid()).unwrap();
    for hair in [0.0, 0.3, 0.9, 1.1, 1.9, 2.1, 5.0, 1000.0] {
        for sign in [1.0, -1.0] {
            let off = sign * hair * 1e-6;
            // On top, over a corner; and flush with one side of the base.
            let top = Body::new(prism(&rect(1.0, 1.0, 6.0, 5.0), &[], 2.0 + off, 3.0)).unwrap();
            let side = Body::new(prism(&rect(1.0, off, 3.0, 2.0), &[], 1.0, 5.0)).unwrap();
            for (n, tool, apart, whole) in [(0, &top, 84.0, 84.0), (1, &side, 24.0 + 16.0, 40.0)] {
                match join(&base, tool, Join::Union) {
                    Ok(j) => {
                        let v = j.body.measures().volume;
                        assert!((v - apart).abs().min((v - whole).abs()) < 0.1, "{n} at {off:e}: {v}");
                        if n == 0 {
                            assert_eq!(j.body.counts().shells, if off > 2e-6 { 2 } else { 1 }, "{off:e}");
                        }
                    }
                    Err(e) => assert!(hair > 0.0 && hair < 1000.0, "{n} at {off:e}: {e}"),
                }
            }
        }
    }
}

/// Bodies that touch in an edge or a corner alone are no solid together, and one inside another leaves a cavity.
#[test]
fn touching_and_enclosed_bodies() {
    let base = Body::new(cuboid()).unwrap();
    let edge = Body::new(prism(&rect(4.0, 3.0, 5.0, 5.0), &[], 0.0, 2.0)).unwrap();
    let corner = Body::new(prism(&rect(4.0, 3.0, 5.0, 5.0), &[], 2.0, 2.0)).unwrap();
    for (tool, near) in [(&edge, false), (&corner, true)] {
        let Err(Refusal::Unsound { at, .. }) = join(&base, tool, Join::Union) else { panic!("no solid") };
        assert!(at.x == 4.0 && at.y == 3.0 && (!near || at.z == 2.0), "{at:?}");
        assert_eq!(join(&base, tool, Join::Common), Err(Refusal::Nothing));
        assert_eq!(join(&base, tool, Join::Cut).unwrap().body, base);
    }
    let room = Body::new(prism(&rect(1.0, 1.0, 3.0, 2.0), &[], 0.5, 1.0)).unwrap();
    let hollow = join(&base, &room, Join::Cut).unwrap().body;
    assert_eq!((hollow.counts().shells, hollow.measures().volume), (2, 22.0));
    assert_eq!(join(&base, &room, Join::Union).unwrap().body, base);
    assert_eq!(join(&base, &room, Join::Common).unwrap().body, room);
    assert_eq!(join(&base, &base, Join::Cut), Err(Refusal::Nothing));
    assert_eq!(join(&base, &base, Join::Union).unwrap().body, base);
}

/// A round column stands on a slab, a round pocket is sunk in one, and a pin fills its hole: round faces, cut nowhere.
#[test]
fn round_parts_join_on_flat_faces() {
    let around = |r: f64, z, height| Body::new(round_prism(&circle(50.0, 30.0, r), &[], z, height)).unwrap();
    let slab = |holes: &[rig::Ring]| Body::new(prism(&rect(0.0, 0.0, 100.0, 60.0), holes, 0.0, 8.0)).unwrap();
    let near =
        |b: &Body, want: f64| assert!((b.measures().volume - want).abs() < 1e-6, "{} for {want}", b.measures().volume);
    let whole = 100.0 * 60.0 * 8.0;
    let stands = join(&slab(&[]), &around(10.0, 8.0, 50.0), Join::Union).unwrap().body;
    near(&stands, whole + 5000.0 * PI);
    assert_eq!((stands.counts().faces, stands.counts().holes, stands.genus()), (9, 1, 0));
    let pocket = join(&slab(&[]), &around(10.0, 3.0, 5.0), Join::Cut).unwrap().body;
    near(&pocket, whole - 500.0 * PI);
    assert_eq!((pocket.counts().faces, pocket.genus()), (9, 0));
    near(&join(&slab(&[]), &around(10.0, 3.0, 5.0), Join::Common).unwrap().body, 500.0 * PI);
    // Over a square hole that holds the column's middle: there the column has no slab under it.
    let covered = join(&slab(&[rect(46.0, 26.0, 54.0, 34.0)]), &around(10.0, 8.0, 50.0), Join::Union).unwrap().body;
    near(&covered, whole - 64.0 * 8.0 + 5000.0 * PI);
    assert_eq!(covered.genus(), 0);
    // Half a round pillar at the end of a taller wall as thick as it: its arcs end half way up the wall's edges.
    let half = vec![((5.0, 0.0), rig::arc(0.0, 0.0, true)), ((-5.0, 0.0), Span::Line)];
    let half = Body::new(round_prism(&half, &[], 5.0, 5.0)).unwrap();
    let wall = Body::new(prism(&rect(-5.0, -40.0, 5.0, 0.0), &[], 0.0, 20.0)).unwrap();
    near(&join(&wall, &half, Join::Union).unwrap().body, 8000.0 + 62.5 * PI);
    near(&join(&half, &wall, Join::Union).unwrap().body, 8000.0 + 62.5 * PI);
}

/// Cuts that leave the ends of an arc.
#[test]
fn a_cut_from_the_ends_of_an_arc() {
    // The part of a circle of radius 5 above a chord of 8.
    let area = 25.0 * (0.8f64).asin() - 12.0;
    let cap = vec![((4.0, 0.0), rig::arc(0.0, -3.0, true)), ((-4.0, 0.0), Span::Line)];
    let cap = Body::new(round_prism(&cap, &[], 0.0, 3.0)).unwrap();
    let roof = Body::new(prism(&vec![(-4.0, 0.0), (4.0, 0.0), (0.0, 1.0)], &[], 0.0, 3.0)).unwrap();
    let volume = |how| join(&cap, &roof, how).unwrap().body.measures().volume / 3.0;
    let got = [Join::Cut, Join::Common, Join::Union].map(volume);
    assert!(got.iter().zip([area - 4.0, 4.0, area]).all(|(g, w)| (g - w).abs() < 1e-9), "{got:?}");
    // The same arc on a wide block: from its end the cuts go both ways round the line it would run on in.
    let line = |x, y| ((x, y), Span::Line);
    let bump = vec![
        line(10.0, 0.0),
        ((4.0, 0.0), rig::arc(0.0, -3.0, true)),
        line(-4.0, 0.0),
        line(-10.0, 0.0),
        line(-10.0, -5.0),
        line(10.0, -5.0),
    ];
    let bump = Body::new(round_prism(&bump, &[], 0.0, 3.0)).unwrap();
    let wedge = Body::new(prism(&vec![(4.0, 0.0), (-1.0, -2.0), (6.0, -3.0)], &[], 0.0, 3.0)).unwrap();
    for (how, want) in [(Join::Common, 9.5), (Join::Union, 100.0 + area)] {
        let made = join(&bump, &wedge, how).unwrap().body;
        assert!((made.measures().volume / 3.0 - want).abs() < 1e-9, "{how:?}: {}", made.measures().volume / 3.0);
    }
}

/// A body that only touches another in a face, a line or a point takes nothing from it, and leaves no mark on it.
#[test]
fn a_cut_by_what_only_touches_changes_nothing() {
    let base = Body::new(cuboid()).unwrap();
    let on = |outline: rig::Ring, z| Body::new(prism(&outline, &[], z, 1.0)).unwrap();
    // On a face, across an edge, and with a corner in the middle of one.
    let mut tools =
        vec![on(rect(1.0, 1.0, 2.0, 2.0), 2.0), on(rect(3.0, 1.0, 5.0, 2.0), 2.0), on(rect(4.0, 1.0, 5.0, 2.0), 1.5)];
    // A ridge along the side, and one that points at it.
    tools.push(on(vec![(4.0, 1.5), (5.0, 1.0), (5.0, 2.0)], 0.5));
    let point = &[(4.0, 1.5, 1.0), (5.0, 1.0, 0.5), (5.0, 2.0, 0.5), (5.0, 1.5, 1.5)];
    tools.push(Body::new(rig::faces(point, &[&[0, 2, 1], &[0, 3, 2], &[0, 1, 3], &[1, 2, 3]])).unwrap());
    for (n, tool) in tools.iter().enumerate() {
        for i in 0..60 {
            let t = f64::from(i);
            let place = turn(((t * 1.7).sin(), (t * 2.3).cos(), 0.4), t * 13.7, t * 1e5);
            let [a, b] = [&base, tool].map(|b| b.placed(&place).unwrap());
            let left = join(&a, &b, Join::Cut).unwrap().body;
            assert_eq!(left.counts(), base.counts(), "tool {n}, turn {i}");
            assert_eq!(join(&a, &b, Join::Common), Err(Refusal::Nothing), "tool {n}, turn {i}");
        }
    }
}

/// A frame on a plate, standing and sunk: its inner side is a hole in its own footprint, not in the plate around it.
#[test]
fn a_ring_on_a_plate() {
    let plate = Body::new(prism(&rect(0.0, 0.0, 100.0, 100.0), &[], 0.0, 10.0)).unwrap();
    let ring = |z| Body::new(prism(&rect(20.0, 20.0, 80.0, 80.0), &[rect(30.0, 30.0, 70.0, 70.0)], z, 5.0)).unwrap();
    let raised = join(&plate, &ring(10.0), Join::Union).unwrap();
    let sunk = join(&plate, &ring(5.0), Join::Cut).unwrap();
    for (made, volume) in [(raised, 110_000.0), (sunk, 90_000.0)] {
        assert!((made.body.measures().volume - volume).abs() < 1e-6);
        // The plate's top in two, round the ring and within it.
        let tops: Vec<f64> = (0..made.sources.len())
            .filter(|f| made.sources.iter().filter(|s| **s == made.sources[*f]).count() == 2)
            .map(|f| made.body.face_area(f).unwrap())
            .collect();
        assert_eq!(tops.len(), 2, "{:?}", made.sources);
        assert!((tops[0] + tops[1] - 8000.0).abs() < 1e-6 && (tops[0] - tops[1]).abs() > 1.0);
    }
}

fn loose(mut d: Draft, tol: f64) -> Body {
    d.vertices.iter_mut().for_each(|v| v.tol = Tol::new(tol).unwrap());
    Body::new(d).unwrap()
}

/// With wide tolerances: corners a little apart are one, and one between two parts that do not join is unclear.
#[test]
fn loose_corners_join_and_unclear_ones_are_named() {
    let base = loose(cuboid(), 0.01);
    for off in [0.0, 0.004, -0.004, 0.011, -0.011] {
        let beside = loose(prism(&rect(4.0 + off, off, 6.0, 3.0 - off), &[], off, 2.0), 0.01);
        let made = join(&base, &beside, Join::Union).unwrap().body;
        assert!((made.counts().shells, made.counts().vertices) == (1, 12), "{off}: {:?}", made.counts());
        assert!((made.measures().volume - 36.0).abs() < 0.5);
    }
    // A sheet not much thicker than the tolerances together, and a block with a corner half way up it.
    let sheet = loose(prism(&rect(0.0, 0.0, 4.0, 3.0), &[], 0.0, 0.025), 0.01);
    for (x, y, large) in [(1.0, 1.0, 2), (4.0, 1.0, 1), (4.0, 3.0, 0)] {
        let block = loose(prism(&rect(x, y, 7.0, 5.0), &[], 0.0125, 3.0), 0.01);
        for (a, b, s) in [(&sheet, &block, 0), (&block, &sheet, 1)] {
            let made = join(a, b, Join::Union);
            let Err(Refusal::Unclear { parts }) = &made else { panic!("{x} {y}: {made:?}") };
            let size = |p: Part| match p {
                Part::Vertex(_) => 0,
                Part::Edge(_) | Part::Arc(_) => 1,
                Part::Face(_) => 2,
            };
            assert_eq!((size(parts[s].1), size(parts[1 - s].1)), (large, 0), "{parts:?}");
        }
    }
}

/// A corner of the result is as loose as the loosest part it lies on.
#[test]
fn a_shared_corner_is_as_loose_as_its_loosest_part() {
    let (tight, slack) = (|d| loose(d, 1e-6), |d| loose(d, 0.01));
    let (base, beside, on) =
        (cuboid(), prism(&rect(4.0, 0.0, 6.0, 3.0), &[], 0.0, 2.0), prism(&rect(1.0, 1.0, 2.0, 2.0), &[], 2.0, 1.0));
    // Corner on corner at x = 4, and corner on face at z = 2.
    let shared = |b: Body, at: fn(Point3) -> bool| {
        let all = (0..b.counts().vertices).filter_map(|v| b.vertex(v)).filter(|v| at(v.at));
        all.map(|v| v.tol.mm()).fold((f64::INFINITY, 0, 0.0), |(l, n, h), t| (l.min(t), n + 1, t.max(h)))
    };
    let made = |a: &Body, b: &Body| join(a, b, Join::Union).unwrap().body;
    for (a, b) in [(tight(base.clone()), slack(beside.clone())), (slack(base.clone()), tight(beside))] {
        assert_eq!(shared(made(&a, &b), |p| p.x == 4.0), (0.01, 4, 0.01));
    }
    for (a, b) in [(tight(base.clone()), slack(on.clone())), (slack(base), tight(on))] {
        assert_eq!(shared(made(&a, &b), |p| p.z == 2.0 && p.x > 0.0 && p.x < 4.0), (0.01, 4, 0.01));
    }
}

/// A small tile a hair out of level lies on a wide floor: the floor's far corners are off the tile's plane, not the
/// tile's off the floor.
#[test]
fn a_small_tile_out_of_level_lies_on_a_wide_floor() {
    let floor = Body::new(prism(&rect(-5000.0, -5000.0, 5000.0, 5000.0), &[], -100.0, 100.0)).unwrap();
    let tilt = Transform::rotation(Point3::ORIGIN, Dir3::X, 1e-7f64.to_degrees());
    let tile = Body::new(moved(prism(&rect(-5.0, -5.0, 5.0, 5.0), &[], 0.0, 10.0), &tilt)).unwrap();
    for (a, b) in [(&floor, &tile), (&tile, &floor)] {
        let made = join(a, b, Join::Union).unwrap().body;
        assert_eq!((made.counts().shells, made.counts().faces), (1, 11));
    }
}

/// A round face and one that slants to it, or a pin across another, would meet in a curve no edge can follow: refused,
/// and the parts named.
#[test]
fn what_slants_to_a_round_face_is_refused_by_name() {
    let body = |d: Draft| Body::new(d).unwrap();
    let turned = |axis, degrees| Transform::rotation(Point3::new(0.0, 0.0, 10.0), axis, degrees);
    let pin = body(moved(round_prism(&circle(0.0, 0.0, 5.0), &[], 0.0, 20.0), &turned(Dir3::Z, 40.0)));
    // Its axis level, beside the pin's and overlapping it by 1, with the borders of its halves above and below.
    let across = |from: f64, long: f64| {
        let lying =
            Transform::rotation(Point3::ORIGIN, Dir3::X, 90.0).then(&Transform::translation(Vec3::new(7.0, 0.0, 10.0)));
        let spin = Transform::rotation(Point3::ORIGIN, Dir3::Z, 90.0);
        moved(round_prism(&circle(0.0, 0.0, 3.0), &[], from, long), &spin.then(&lying))
    };
    let tools = [
        ("a pin through its side", across(-20.0, 40.0), "Face Face"),
        ("one that ends in it", across(0.0, 40.0), "Face Face"),
    ];
    for (what, tool, parts) in tools {
        let tool = body(tool);
        for how in [Join::Union, Join::Cut, Join::Common] {
            for (a, b) in [(&pin, &tool), (&tool, &pin)] {
                let Err(Refusal::Slanting { parts: got }) = join(a, b, how) else { panic!("{what}, {how:?}") };
                let mut names = got.map(|(_, p)| format!("{p:?}").split('(').next().unwrap().to_owned());
                sort_by(&mut names, Ord::cmp);
                assert_eq!(names.join(" "), parts, "{what}, {how:?}");
            }
        }
    }
    // Slanting, but clear of the round side: a wedge into its flat end.
    let wedge = body(moved(prism(&rect(-1.0, -1.0, 1.0, 1.0), &[], 18.0, 20.0), &turned(Dir3::X, 5.0)));
    let made = join(&pin, &wedge, Join::Cut).unwrap().body;
    let (common, before) = (join(&pin, &wedge, Join::Common).unwrap().body.measures().volume, pin.measures().volume);
    assert!(common > 5.0 && (made.measures().volume + common - before).abs() < 1e-6);
}

/// Round faces elsewhere stay as they are.
#[test]
fn a_flat_cut_leaves_round_faces_alone() {
    let plate = Body::new(round_prism(&straight(&rect(0.0, 0.0, 100.0, 60.0)), &[circle(20.0, 30.0, 10.0)], 0.0, 8.0));
    let plate = plate.unwrap();
    let notch = Body::new(prism(&rect(60.0, 20.0, 120.0, 40.0), &[], -1.0, 10.0)).unwrap();
    let cut = join(&plate, &notch, Join::Cut).unwrap().body;
    assert!((plate.measures().volume - cut.measures().volume - 40.0 * 20.0 * 8.0).abs() < 1e-6);
    assert_eq!(cut.genus(), 1);
    // A lug drilled through, joined on.
    let lug = Body::new(round_prism(&straight(&rect(100.0, 0.0, 130.0, 60.0)), &[circle(115.0, 30.0, 5.0)], 0.0, 8.0));
    let both = join(&plate, &lug.unwrap(), Join::Union).unwrap().body;
    assert_eq!((both.counts().shells, both.genus()), (1, 2));
}

/// A piece in the plane of a bent face, in line with its corners: rounding must not say it lies inside. Found by the
/// blocks above, in 20,000 of them.
#[test]
fn a_piece_in_line_with_a_bent_face_keeps_its_side() {
    let steps = [
        ([(1, 4), (2, 3), (0, 4)], Join::Union),
        ([(0, 1), (3, 4), (0, 1)], Join::Union),
        ([(2, 4), (1, 2), (2, 3)], Join::Union),
    ];
    let still = Transform::translation(Vec3::new(0.0, 0.0, 0.0));
    // The second touches in an edge alone, and is refused.
    assert_eq!(cells_agree([(2, 4), (0, 2), (2, 3)], &steps, &still).unwrap(), 2);
    let steps = [([(2, 3), (2, 3), (0, 1)], Join::Cut), ([(1, 4), (1, 3), (0, 1)], Join::Union)];
    let place =
        turn((0.3655303033959461, -0.11246499600057436, 0.39767658019612884), 48.985145127141216, 7846304.361054244);
    assert_eq!(cells_agree([(1, 4), (2, 4), (0, 2)], &steps, &place).unwrap(), 2);
}

/// Two faces share three corners in line and no edge: the middle one lies half way between the others, and is no crossing.
#[test]
fn faces_that_share_three_corners_in_line_do_not_cross() {
    let steps = [([(3, 4), (1, 2), (1, 2)], Join::Cut), ([(0, 4), (1, 2), (1, 4)], Join::Union)];
    let still = Transform::translation(Vec3::new(0.0, 0.0, 0.0));
    assert_eq!(cells_agree([(3, 4), (0, 2), (0, 3)], &steps, &still).unwrap(), 2);
}

/// Two parts of one body, and a tool across both.
#[test]
fn a_tool_across_two_parts_cuts_both() {
    let two = Body::new(with(cuboid(), prism(&rect(6.0, 0.0, 10.0, 3.0), &[], 0.0, 2.0))).unwrap();
    let slot = Body::new(prism(&rect(-1.0, 1.0, 11.0, 2.0), &[], 1.0, 5.0)).unwrap();
    let cut = join(&two, &slot, Join::Cut).unwrap().body;
    assert_eq!((cut.counts().shells, cut.measures().volume), (2, 40.0));
    let bridged = join(&two, &slot, Join::Union).unwrap().body;
    assert_eq!(bridged.counts().shells, 1);
}
