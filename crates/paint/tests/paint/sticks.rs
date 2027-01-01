//! What a stick leaves follows from the paper and the hand (A8): peaks first, hollows with force or a second pass, and the
//! same bits on every target.

use ludwig_paint::stick::{Kind, Stick, Touch};
use ludwig_paint::surface::{SIDE, Surface};
use std::rc::Rc;

/// A paper of hills, each as high as the next, with flat noise on them.
fn tooth(x: i32, y: i32) -> u8 {
    let hill = |v: i32| (v.rem_euclid(9) - 4).abs() * 24;
    (hill(x) + hill(y) + (x.wrapping_mul(31) ^ y.wrapping_mul(17)).rem_euclid(40)).min(255) as u8
}

const RED: [u8; 3] = [200, 40, 30];
const BLUE: [u8; 3] = [30, 60, 200];

fn stick(kind: Kind) -> Stick {
    Stick { kind, width: 4.0, colour: RED, worth: 1.0 }
}

fn way(press: f64) -> Vec<Touch> {
    (0..=20).map(|i| Touch { x: 5.0 + f64::from(i), y: 6.0, press, ..Touch::default() }).collect()
}

/// So much on a cell is seen.
const SEEN: u16 = 2_000;

/// Of the cells along the stroke's middle, how many show pigment, and how high their paper is on the mean.
fn marked(s: &Surface) -> (usize, f64) {
    let (mut n, mut high) = (0, 0.0);
    for y in 40..56 {
        for x in 60..180 {
            if s.much(x, y) > SEEN {
                n += 1;
                high += f64::from(tooth(x, y));
            }
        }
    }
    (n, high / n.max(1) as f64)
}

fn drawn(kind: Kind, press: f64, times: usize) -> Surface {
    let mut s = Surface::default();
    (0..times).for_each(|_| s.draw(&stick(kind), &way(press), &tooth));
    s
}

#[test]
fn a_light_hand_marks_the_peaks_and_a_firm_one_the_hollows_too() {
    for kind in Kind::ALL {
        let [light, firm] = [0.1, 1.0].map(|press| marked(&drawn(kind, press, 1)));
        assert!(light.0 > 0 && light.0 * 2 < firm.0 && light.1 > firm.1 + 10.0, "{kind:?}: {light:?} {firm:?}");
        assert_eq!(marked(&drawn(kind, 0.0, 1)).0, 0, "a hand that does not press leaves nothing");
    }
}

#[test]
fn a_second_pass_fills_more_and_no_cell_takes_without_end() {
    for kind in Kind::ALL {
        let [one, two, many] = [1, 2, 40].map(|times| drawn(kind, 0.4, times));
        assert!(marked(&one).0 < marked(&two).0 && marked(&two).0 < marked(&many).0, "{kind:?}");
        let most = |s: &Surface| (0..64).flat_map(|y| (0..256).map(move |x| (x, y))).map(|(x, y)| s.much(x, y)).max();
        assert_eq!(most(&many), most(&drawn(kind, 0.4, 41)), "{kind:?} is full");
    }
}

#[test]
fn the_new_colour_covers_as_its_kind_does() {
    let blue = |kind| {
        let mut s = drawn(kind, 1.0, 3);
        s.draw(&Stick { colour: BLUE, ..stick(kind) }, &way(1.0), &tooth);
        let picture = s.picture((1, 0));
        let of = |c: usize| picture.chunks(4).filter(|p| p[3] > 128).map(|p| u32::from(p[c])).sum::<u32>();
        f64::from(of(2)) / f64::from(of(0))
    };
    assert!(blue(Kind::Pastel) > blue(Kind::Charcoal) && blue(Kind::Charcoal) > 0.3, "pastel covers, charcoal mixes");
}

#[test]
fn a_stroke_in_parts_is_the_stroke() {
    let (whole, mut parts) = (drawn(Kind::Pastel, 0.6, 1), Surface::default());
    let way = way(0.6);
    let mut line = parts.set(&stick(Kind::Pastel), &Rc::default(), &way[0], &tooth);
    way[1..].iter().for_each(|t| parts.go(&mut line, t, &tooth));
    assert!(whole.places().eq(parts.places()));
    assert!(whole.places().all(|at| whole.picture(at) == parts.picture(at)));
}

#[test]
fn a_tile_is_made_only_where_the_stick_was_and_left_of_zero_too() {
    let mut s = Surface::default();
    let at = |x: f64| Touch { x, y: 4.0, press: 0.8, ..Touch::default() };
    s.draw(&stick(Kind::Chalk), &[at(-4.0)], &tooth);
    assert_eq!(s.places().collect::<Vec<_>>(), [(-1, 0)]);
    assert!((-40..-24).any(|x| s.much(x, 32) > 0), "at its place, 32 cells left of zero");
    assert_eq!(s.picture((5, 5)), vec![0; SIDE * SIDE * 4]);
    s.draw(&stick(Kind::Chalk), &[], &tooth);
    assert_eq!(s.places().count(), 1);
}

#[test]
fn the_bits_are_the_same_everywhere() {
    let bits = Kind::ALL.map(|kind| {
        let mut s = drawn(kind, 0.5, 2);
        s.draw(&Stick { colour: BLUE, width: 2.3, ..stick(kind) }, &way(0.8), &tooth);
        let all = s.places().collect::<Vec<_>>().into_iter().flat_map(|at| s.picture(at));
        all.fold(0xcbf2_9ce4_8422_2325, |h: u64, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
    });
    assert_eq!(bits, [0x1556_e0aa_be65_1e20, 0x97d0_beca_639f_1529, 0x1ae8_f77c_a76a_a480], "{bits:#x?}");
}
