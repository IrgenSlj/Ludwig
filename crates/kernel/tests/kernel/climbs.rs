//! Outlines carried along a path that climbs: ramps with landings and round bends. The climb moves each upright slice as a
//! whole, so what they hold is known from the length of the path and the outline alone.

use crate::rig::{Round, arc, circle, rect, straight};
use crate::round_booleans::place;
use crate::seen_round::sees;
use crate::turns::{closed, ring};
use crate::winds::{about_z, close, ramp};
use crate::winds_cut::{agrees, chosen, cut, plane};
use ludwig_kernel::{Fineness, Source, Surface, Sweep, Uncarried, along, climb, seen};
use ludwig_math::area::Span;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point2, Point3, Vec3};
use proptest::prelude::*;
use std::f64::consts::{PI, TAU};

const T: Tol = Tol::RESOLUTION;

fn ground() -> Frame {
    Frame::new(Point3::ORIGIN, Dir3::Z, Some(Dir3::X))
}

fn climbed(rings: &[Round], path: &Round, end: Option<(f64, f64)>, heights: &[f64]) -> Result<Sweep, Uncarried> {
    let rings: Vec<_> = rings.iter().map(ring).collect();
    climb(&rings, &ring(path), end.map(|(x, y)| Point2::new(x, y)), heights, &ground(), T)
}

fn made(rings: &[Round], path: &Round, end: Option<(f64, f64)>, heights: &[f64]) -> Sweep {
    climbed(rings, path, end, heights).unwrap_or_else(|e| panic!("{e}"))
}

/// A slab 1.2 m wide and 200 mm thick, with the path along its middle.
fn slab() -> Round {
    straight(&rect(-600.0, -200.0, 600.0, 0.0))
}

/// Six metres along x, half round to the left with 1.5 m to its middle, and six metres back.
fn hairpin() -> (Round, Option<(f64, f64)>) {
    (
        vec![((0.0, 0.0), Span::Line), ((6000.0, 0.0), arc(6000.0, 1500.0, true)), ((6000.0, 3000.0), Span::Line)],
        Some((0.0, 3000.0)),
    )
}

/// A line along x, a bend of its middle's radius, and a line on from there.
fn bent(first: f64, radius: f64, turn: f64, last: f64, left: bool) -> (Round, Option<(f64, f64)>) {
    let s = if left { 1.0 } else { -1.0 };
    let from = (first + radius * turn.sin(), s * radius * (1.0 - turn.cos()));
    let to = (from.0 + last * turn.cos(), from.1 + s * last * turn.sin());
    (vec![((0.0, 0.0), Span::Line), ((first, 0.0), arc(first, s * radius, left)), (from, Span::Line)], Some(to))
}

/// How high each point lies, by what each piece climbs.
fn summed(ups: [f64; 3]) -> [f64; 4] {
    [0.0, ups[0], ups[0] + ups[1], ups[0] + ups[1] + ups[2]]
}

fn faces(s: &Sweep, is: impl Fn(&Surface) -> bool) -> usize {
    (0..s.sources.len()).filter_map(|f| s.body.face_surface(f)).filter(is).count()
}

#[test]
fn without_a_climb_it_is_the_flat_sweep_to_the_bit() {
    let (path, end) = hairpin();
    let end_at = end.map(|(x, y)| Point2::new(x, y));
    let flat = along(&[ring(&slab())], &ring(&path), end_at, &ground(), T).unwrap();
    assert_eq!(made(&[slab()], &path, end, &[0.0; 4]), flat);
    assert_eq!(climbed(&[slab()], &path, end, &[0.0; 3]).unwrap_err(), Uncarried::Heights { wants: 4 });
    assert!(matches!(climbed(&[slab()], &path, end, &[0.0, f64::NAN, 0.0, 0.0]).unwrap_err(), Uncarried::Unsound(_)));
}

#[test]
fn a_straight_ramp_leans_and_its_ends_and_sides_stand_upright() {
    let up = made(&[slab()], &straight(&vec![(0.0, 0.0)]), Some((6000.0, 0.0)), &[0.0, 480.0]);
    let (c, b) = (up.body.counts(), up.body.bounds());
    assert_eq!((c.vertices, c.edges, c.faces), (8, 12, 6));
    assert!(b.min.distance(Point3::new(0.0, -600.0, -200.0)) < 1e-9, "{b:?}");
    assert!(b.max.distance(Point3::new(6000.0, 600.0, 480.0)) < 1e-9, "{b:?}");
    close(up.body.measures().volume, 1200.0 * 200.0 * 6000.0, 1e-13);
    // The top is as long as the slope is, and not as its plan.
    let slope = 6000.0_f64.hypot(480.0);
    let ends_and_sides = 2.0 * 1200.0 * 200.0 + 2.0 * 200.0 * 6000.0;
    close(up.body.measures().area, 2.0 * 1200.0 * slope + ends_and_sides, 1e-13);
}

#[test]
fn one_arc_is_the_turn_with_the_same_rise() {
    // The outline of `ramp` lies 1,000 to 2,200 out of the axis; the path runs at 1,600, to the left.
    let way = vec![((1600.0, 0.0), arc(0.0, 0.0, true))];
    let region = straight(&rect(-600.0, 0.0, 600.0, 200.0));
    for (angle, rise) in [(PI / 2.0, 300.0), (PI / 2.0, -300.0), (0.9 * TAU, 4000.0)] {
        let end = (1600.0 * angle.cos(), 1600.0 * angle.sin());
        let carried = made(std::slice::from_ref(&region), &way, Some(end), &[0.0, rise]);
        let wound = about_z(&[ramp()], angle, rise / angle).unwrap();
        assert_eq!(carried.body.counts(), wound.body.counts());
        let [a, b] = [&carried, &wound].map(|s| s.body.measures());
        close(a.volume, b.volume, 1e-12);
        close(a.area, b.area, 1e-9);
        assert!(a.centroid.distance(b.centroid) < 1e-6, "{:?} for {:?}", a.centroid, b.centroid);
        let [a, b] = [&carried, &wound].map(|s| s.body.bounds());
        assert!(a.min.distance(b.min) < 1e-6 && a.max.distance(b.max) < 1e-6, "{a:?} for {b:?}");
    }
}

#[test]
fn a_ramp_goes_up_round_a_bend_and_on_and_lies_level_on_its_landing() {
    let (path, end) = hairpin();
    let long = 12_000.0 + 1500.0 * PI;
    // Up, level round the bend, up again; and up all the way at one slope.
    let even = |at: f64| 960.0 * at / long;
    for heights in [[0.0, 480.0, 480.0, 960.0], [0.0, even(6000.0), even(long - 6000.0), 960.0]] {
        let up = made(&[slab()], &path, end, &heights);
        close(up.body.measures().volume, 1200.0 * 200.0 * long, 1e-12);
        assert_eq!(up.body.counts().faces, 3 * 4 + 2);
        let mut all = up.sources.clone();
        sort_by(&mut all, Ord::cmp);
        all.dedup();
        assert_eq!(all.len(), up.sources.len(), "two faces with one source");
        let rising = faces(&up, |s| matches!(s, Surface::Rising(_)));
        assert_eq!(rising, if heights[1] == heights[2] { 0 } else { 2 });
        // Round a landing the top is flat.
        assert_eq!(faces(&up, |s| matches!(s, Surface::Turned(_))), 0);
        let b = up.body.bounds();
        assert!((b.min.z + 200.0).abs() < 1e-9 && (b.max.z - 960.0).abs() < 1e-9, "{b:?}");
        assert!(closed(&up.body.draw(Fineness { bow: 1.0, turn: 0.3 }).unwrap()) > 0.0);
    }
}

#[test]
fn a_bend_to_the_right_climbs_as_its_mirror_image_does() {
    let (path, end) = hairpin();
    let turned: Round = path
        .iter()
        .map(|((x, y), s)| {
            let s = match *s {
                Span::Arc { center, ccw } => arc(center.x, -center.y, !ccw),
                s => s,
            };
            ((*x, -y), s)
        })
        .collect();
    let region = |a: f64, b: f64| straight(&rect(a, -200.0, b, 0.0));
    let heights = [0.0, 400.0, 700.0, 1100.0];
    let left = made(&[region(-300.0, 900.0)], &path, end, &heights);
    let right = made(&[region(-900.0, 300.0)], &turned, end.map(|(x, y)| (x, -y)), &heights);
    let [a, b] = [&left, &right].map(|s| s.body.measures());
    close(a.volume, b.volume, 1e-12);
    close(a.area, b.area, 1e-12);
    let mirrored = Point3::new(b.centroid.x, -b.centroid.y, b.centroid.z);
    assert!(a.centroid.distance(mirrored) < 1e-6);
}

#[test]
fn a_bend_past_half_round_is_two_pieces_and_the_others_keep_their_names() {
    // On a line, three quarters round to the left, and on where it would cross the line, over it.
    let (path, _) = bent(4000.0, 2000.0, 1.5 * PI, 0.0, true);
    let end = Some((2000.0, -4000.0));
    let up = made(&[slab()], &path, end, &[0.0, 0.0, 1500.0, 1500.0]);
    close(up.body.measures().volume, 1200.0 * 200.0 * (4000.0 + 3000.0 * PI + 6000.0), 1e-12);
    let side = |span| {
        let of = |s: &Source| {
            if let Source::Along { span: own, piece, .. } = s { (*own == span).then_some(*piece) } else { None }
        };
        up.sources.iter().filter_map(of).collect::<Vec<_>>()
    };
    let mut top = side(2);
    sort_by(&mut top, Ord::cmp);
    assert_eq!(top, [0, 1, 2, 3], "the bend is piece 1, and its first half comes after the last");
    let line = up.sources.iter().position(|s| *s == Source::Along { ring: 0, span: 2, piece: 2 }).unwrap();
    assert!(matches!(up.body.face_surface(line), Some(Surface::Plane(_))));
    assert!(
        matches!(climbed(&[slab()], &path, end, &[0.0; 4]).unwrap_err(), Uncarried::Unsound(_)),
        "level it meets itself"
    );
}

#[test]
fn a_closed_path_goes_up_and_comes_down_to_where_it_began() {
    let half = |x: f64| arc(x, 1500.0, true);
    let path: Round = vec![
        ((0.0, 0.0), Span::Line),
        ((6000.0, 0.0), half(6000.0)),
        ((6000.0, 3000.0), Span::Line),
        ((0.0, 3000.0), half(0.0)),
    ];
    let long = 12_000.0 + 3000.0 * PI;
    for heights in [[0.0, 480.0, 480.0, 0.0], [0.0, 300.0, 700.0, 200.0]] {
        let round = made(&[slab()], &path, None, &heights);
        let c = round.body.counts();
        assert_eq!((c.vertices, c.edges, c.faces), (16, 32, 16));
        assert_eq!(round.body.genus(), 1);
        close(round.body.measures().volume, 1200.0 * 200.0 * long, 1e-12);
    }
}

#[test]
fn it_goes_over_itself_as_long_as_one_turn_clears_the_next() {
    // Three turns in half circles, 3 m up each: a car park's ramp. Each half has its middle on the same axis.
    let half = |k: usize| ((if k.is_multiple_of(2) { 8000.0 } else { -8000.0 }, 0.0), arc(0.0, 0.0, true));
    let path: Round = (0..6).map(half).collect();
    let end = Some((8000.0, 0.0));
    let up = |rise: f64| climbed(&[slab()], &path, end, &(0..7).map(|k| rise * k as f64).collect::<Vec<_>>());
    let made = up(1500.0).unwrap();
    close(made.body.measures().volume, 1200.0 * 200.0 * 6.0 * PI * 8000.0, 1e-12);
    assert!(matches!(up(90.0).unwrap_err(), Uncarried::Unsound(_)), "180 a turn, and 200 thick");
}

#[test]
fn a_corner_lies_level_or_is_refused_by_name() {
    let path = straight(&vec![(0.0, 0.0), (4000.0, 0.0), (6000.0, 0.0), (6000.0, 2000.0)]);
    let end = Some((6000.0, 6000.0));
    // Up to a landing, round its corner, and up from its far end.
    let up = made(&[slab()], &path, end, &[0.0, 320.0, 320.0, 320.0, 640.0]);
    close(up.body.measures().volume, 1200.0 * 200.0 * 12_000.0, 1e-12);
    // It climbs up to the corner, or from it.
    for heights in [[0.0, 320.0, 400.0, 400.0, 640.0], [0.0, 320.0, 320.0, 400.0, 640.0]] {
        assert_eq!(climbed(&[slab()], &path, end, &heights).unwrap_err(), Uncarried::Climbs { corner: 2 });
    }
    let said = Uncarried::Climbs { corner: 2 }.to_string();
    assert!(said.contains("climbs") && said.contains("point 3"), "{said}");
}

#[test]
fn a_round_outline_climbs_round_an_arc_and_not_on_a_line() {
    let (path, end) = hairpin();
    let rail = circle(0.0, 900.0, 25.0);
    let level_then_up = made(std::slice::from_ref(&rail), &path, end, &[0.0, 0.0, 700.0, 700.0]);
    close(level_then_up.body.measures().volume, PI * 625.0 * (12_000.0 + 1500.0 * PI), 1e-9);
    let said = climbed(&[rail], &path, end, &[0.0, 0.0, 700.0, 900.0]).unwrap_err();
    assert_eq!(said, Uncarried::Oval { piece: 2 });
}

#[test]
fn lines_that_go_on_at_one_slope_are_one_piece() {
    let path = straight(&vec![(0.0, 0.0), (1000.0, 0.0), (3000.0, 0.0)]);
    let one = made(&[slab()], &path, Some((4000.0, 0.0)), &[0.0, 100.0, 300.0, 400.0]);
    assert_eq!(one.body.counts().faces, 6);
    let bent = made(&[slab()], &path, Some((4000.0, 0.0)), &[0.0, 100.0, 200.0, 300.0]);
    assert_eq!(bent.body.counts().faces, 14, "three slopes");
}

#[test]
fn a_level_cut_goes_on_from_piece_to_piece_in_one_outline() {
    let (path, end) = hairpin();
    let long = 12_000.0 + 1500.0 * PI;
    let slope = 0.08;
    let up = made(&[slab()], &path, end, &[0.0, 6000.0, long - 6000.0, long].map(|at| slope * at));
    // 200 thick at this slope it is cut along 2,500 of the path, as wide as it is: on a line, over the first seam, in the bend.
    for at in [2000.0, 5000.0, 7000.0, long - 5500.0] {
        let s = cut(&up.body, &plane((0.0, 0.0, slope * at), (0.0, 0.0, 1.0)));
        assert_eq!(s.loops.len(), 1, "at {at}");
        close(s.area, 1200.0 * 200.0 / slope, 1e-9);
    }
    // Upright across both lines, and through the middle of the bend.
    let s = cut(&up.body, &plane((3000.0, 0.0, 0.0), (1.0, 0.0, 0.0)));
    assert_eq!(s.loops.len(), 2);
    close(s.area, 2.0 * 1200.0 * 200.0, 1e-9);
    let s = cut(&up.body, &plane((0.0, 1500.0, 0.0), (0.0, 1.0, 0.0)));
    assert_eq!(s.loops.len(), 1);
    close(s.area, 1200.0 * 200.0, 1e-9);
}

/// The lines seen between two faces that the same side of the outline made.
fn seams(s: &Sweep, eye: &Frame) -> usize {
    let side = |f: usize| if let Source::Along { ring, span, .. } = s.sources[f] { Some((ring, span)) } else { None };
    let lines = seen(&[(&s.body, Transform::IDENTITY)], eye).unwrap();
    lines
        .iter()
        .filter(|l| l.faces[0] != l.faces[1] && side(l.faces[0]).is_some_and(|a| side(l.faces[1]) == Some(a)))
        .count()
}

#[test]
fn no_line_is_seen_where_one_piece_goes_on_in_the_next() {
    let (path, end) = hairpin();
    let long = 12_000.0 + 1500.0 * PI;
    let z = Dir3::new(Vec3::new(0.3, -1.0, 0.8)).unwrap();
    let eyes = [
        Frame::new(Point3::new(0.0, 0.0, 1e4), Dir3::Z, Some(Dir3::X)),
        Frame::new(Point3::ORIGIN + z * 2e4, z, Dir3::new(Vec3::new(1.0, 0.3, 0.0))),
    ];
    let even = made(&[slab()], &path, end, &[0.0, 6000.0, long - 6000.0, long].map(|at| 0.08 * at));
    let landing = made(&[slab()], &path, end, &[0.0, 480.0, 480.0, 960.0]);
    for eye in &eyes {
        assert_eq!(seams(&even, eye), 0);
        // Where a slope meets a landing there is a line to see, and its fellow underneath is hidden.
        assert!(seams(&landing, eye) >= 2);
    }
}

proptest! {
    #[test]
    fn any_ramp_holds_its_outline_times_its_length(
        first in 500.0..9000.0_f64, last in 500.0..9000.0_f64, radius in 1000.0..6000.0_f64, turn in 0.2..3.1_f64,
        left: bool, ups in prop::array::uniform3(-900.0..900.0_f64), sides in (-900.0..-50.0_f64, 50.0..900.0_f64),
    ) {
        let (path, end) = bent(first, radius, turn, last, left);
        let up = made(&[straight(&rect(sides.0, -200.0, sides.1, 0.0))], &path, end, &summed(ups));
        // To the right of the path is out of a bend to the left.
        let out = 0.5 * (sides.0 + sides.1) * if left { 1.0 } else { -1.0 };
        let want = (sides.1 - sides.0) * 200.0 * (first + last + (radius + out) * turn);
        close(up.body.measures().volume, want, 1e-10);
        let named = up.sources.iter().filter(|s| matches!(s, Source::Along { .. })).count();
        prop_assert_eq!(named, 12);
    }

    #[test]
    fn any_plane_cuts_out_of_a_ramp_what_lies_inside(
        lines in (500.0..5000.0_f64, 500.0..5000.0_f64), radius in 1000.0..4000.0_f64, turn in 0.2..3.1_f64, left: bool,
        ups in prop::array::uniform3(-900.0..900.0_f64), leans in -150.0..150.0_f64, any in chosen(),
    ) {
        let (path, end) = bent(lines.0, radius, turn, lines.1, left);
        // Almost upright, a plane is refused by name at any upright cylinder.
        prop_assume!(any.n.2.abs() > 1e-3);
        // Its top leans to one side, as that of a road in a bend does.
        let region = straight(&vec![(-600.0, -200.0), (600.0, -200.0), (600.0, leans), (-600.0, 0.0)]);
        agrees(&made(&[region], &path, end, &summed(ups)).body, Dir3::Z, any)?;
    }
}

proptest! {
    #![proptest_config(ProptestConfig { max_global_rejects: 20_000, ..ProptestConfig::with_cases(24) })]

    #[test]
    fn what_climbs_is_seen_where_rays_say(
        lines in (2.0..8.0_f64, 2.0..8.0_f64), radius in 2.5..6.0_f64, turn in 0.4..3.1_f64, left: bool,
        ups in prop::array::uniform3(-2.0..2.0_f64), way in 0.0..6.2_f64, up in prop_oneof![Just(0.0), Just(0.5 * PI), -1.4..1.4_f64],
        place in place(),
    ) {
        let (path, end) = bent(lines.0, radius, turn, lines.1, left);
        let body = made(&[straight(&rect(-1.0, -0.6, 1.5, 0.0))], &path, end, &summed(ups)).body;
        let z = Dir3::new(Vec3::new(up.cos() * way.cos(), up.cos() * way.sin(), up.sin())).unwrap();
        let own = Frame::new(Point3::ORIGIN + z * 40.0, z, Dir3::new(Vec3::new(-way.sin(), way.cos(), 0.0)));
        let there = Frame::new(place.apply_point(own.origin), place.apply_dir(own.z()), Some(place.apply_dir(own.x())));
        let told = || format!("{path:?} {end:?} {ups:?} way {way} up {up}");
        sees(&body, &place, &own, &there, Fineness { bow: 2e-3, turn: 0.1 }, &|_| false, &told)?;
    }
}
