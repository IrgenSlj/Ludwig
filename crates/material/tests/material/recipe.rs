use ludwig_material::recipe::{Concrete, Found, POURED, Spot};
use std::fmt::Write as _;

const BOARDS: Concrete = Concrete { boards: 120.0, ..POURED };
const NORTH: [f32; 3] = [0.0, 1.0, 0.0];

fn wall(at: [f32; 3], px: f32) -> Spot {
    Spot { at, high: at[2], normal: NORTH, px }
}

fn grey(found: Found) -> f32 {
    found.shade.iter().sum::<f32>() / 3.0
}

/// The points of a wall 6 m long and 3 m high, one every 37 mm.
fn over_a_wall() -> impl Iterator<Item = [f32; 3]> {
    (0..162_u16).flat_map(|x| (0..81_u16).map(move |z| [f32::from(x) * 37.0, 0.0, f32::from(z) * 37.0]))
}

/// The mean of what a wall shows, and how far it strays from that.
fn mean_and_stray(of: impl Fn([f32; 3]) -> f32) -> (f32, f32) {
    let all: Vec<f32> = over_a_wall().map(of).collect();
    let mean = all.iter().sum::<f32>() / all.len() as f32;
    (mean, (all.iter().map(|x| (x - mean) * (x - mean)).sum::<f32>() / all.len() as f32).sqrt())
}

#[test]
fn a_wall_keeps_the_colour_of_its_material_in_the_mean() {
    for (name, recipe) in [("poured", POURED), ("boards", BOARDS)] {
        for px in [0.5, 5.0, 50.0] {
            let (face, _) = mean_and_stray(|at| grey(recipe.face(&wall(at, px))));
            let (cut, _) = mean_and_stray(|at| grey(recipe.inside(at, px)));
            assert!((face - 1.0).abs() < 0.04, "{name}, its face by px of {px} mm: {face}");
            assert!((cut - 1.0).abs() < 0.04, "{name}, its cut by px of {px} mm: {cut}");
        }
    }
}

#[test]
fn from_far_off_what_is_small_is_told_no_more() {
    for (name, recipe) in [("poured", POURED), ("boards", BOARDS)] {
        let stray = |px| mean_and_stray(|at| grey(recipe.inside(at, px))).1;
        assert!(stray(0.5) > 2.0 * stray(40.0), "{name}: {} and {}", stray(0.5), stray(40.0));
        // No stone and no hole is left there, only the clouds.
        let bare = Concrete { pores: 0.0, stones: 0.0, ..recipe };
        for at in over_a_wall() {
            assert_eq!(recipe.face(&wall(at, 40.0)), bare.face(&wall(at, 40.0)));
            assert_eq!(recipe.inside(at, 40.0), bare.inside(at, 40.0));
        }
    }
}

#[test]
fn boards_leave_a_line_at_each_joint_of_an_upright_face_and_none_on_a_floor() {
    let deep = |high: f32| BOARDS.face(&wall([700.0, 0.0, high], 0.5)).deep;
    let holes = Concrete { pores: 0.0, ..BOARDS };
    for row in 0..25_u8 {
        let joint = f32::from(row) * 120.0;
        assert!(deep(joint) >= 1.0, "at {joint} mm");
    }
    let between = holes.face(&wall([700.0, 0.0, 60.0], 0.5));
    assert!(between.deep < 1.0);
    let floor = Spot { normal: [0.0, 0.0, 1.0], ..wall([700.0, 0.0, 120.0], 0.5) };
    assert_eq!(BOARDS.face(&floor), POURED.face(&floor));
}

#[test]
fn nothing_repeats_along_a_wall() {
    let strip = |from: f32| -> Vec<f32> {
        (0..200_u8).map(|i| grey(POURED.face(&wall([from + f32::from(i) * 11.0, 0.0, 900.0], 1.0)))).collect()
    };
    let first = strip(0.0);
    for step in 1..400_u16 {
        let other = strip(f32::from(step) * 23.0);
        let apart = first.iter().zip(&other).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        assert!(apart > 0.02, "{} mm along it is the same again: {apart}", f32::from(step) * 23.0);
    }
}

/// What the page's text of the recipe is held to (`tools/pad-check/matter.mjs`). `BLESS=1` writes it anew.
#[test]
fn the_points_that_the_page_is_held_to() {
    let mut text =
        String::from("# boards clouds pores stones | x y z high nx ny nz px | face: r g b deep | inside: r g b deep\n");
    let mut n = 7_u32;
    let mut next = |most: f32| {
        n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (n >> 16) as f32 / 65_536.0 * most
    };
    let normals = [NORTH, [1.0, 0.0, 0.0], [0.6, -0.8, 0.0], [0.0, 0.0, 1.0]];
    for i in 0..400_usize {
        let recipe = if i % 2 == 0 { POURED } else { BOARDS };
        let at = [next(20_000.0) - 10_000.0, next(20_000.0) - 10_000.0, next(8_000.0) - 2_000.0];
        let px = [0.2, 1.0, 4.0, 15.0, 60.0][i % 5];
        let spot = Spot { at, high: at[2] + 500.0, normal: normals[i / 7 % 4], px };
        let (face, cut) = (recipe.face(&spot), recipe.inside(at, px));
        let Concrete { boards, clouds, pores, stones } = recipe;
        let words = |all: &[f32]| all.iter().map(f32::to_string).collect::<Vec<_>>().join(" ");
        let whole = |f: Found| words(&[f.shade[0], f.shade[1], f.shade[2], f.deep]);
        let (x, y, z) = (at[0], at[1], at[2]);
        let [nx, ny, nz] = spot.normal;
        let place = words(&[x, y, z, spot.high, nx, ny, nz, px]);
        let made = words(&[boards, clouds, pores, stones]);
        writeln!(text, "{made} | {place} | {} | {}", whole(face), whole(cut)).expect("to a string");
    }
    if std::env::var_os("BLESS").is_some() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/matter/concrete.txt");
        return std::fs::write(path, &text).expect("the folder is there");
    }
    // Built in, as the run on wasm opens no file: so the two are the same to the bit.
    let kept = include_str!("../../../../fixtures/matter/concrete.txt");
    assert!(kept == text, "another recipe: BLESS=1 writes it, then matter.mjs");
}
