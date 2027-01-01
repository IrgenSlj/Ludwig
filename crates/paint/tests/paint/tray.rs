//! The palette's slots: paints mix there as paints do, water thins them, and the brush takes what is under it.

use ludwig_paint::tray::{SIDE, Slot};

const LEMON: [u8; 3] = [0xf5, 0xdc, 0x2f];
const BLUE: [u8; 3] = [0x1c, 0x86, 0xb8];
const WATER: [u8; 3] = [255; 3];
const MIDDLE: [f32; 2] = [32.0, 32.0];

fn dab(slot: &mut Slot, colour: [u8; 3]) -> [u8; 3] {
    slot.press(MIDDLE, colour);
    for k in 0..40 {
        slot.stir([32.0 + [6.0, 0.0, -6.0, 0.0][k % 4], 32.0 + [0.0, 6.0, 0.0, -6.0][k % 4]]);
    }
    slot.stir(MIDDLE);
    slot.lift().unwrap()
}

/// Oil and acrylic: no water in it, so white lightens, and two dabs stay where they are.
#[test]
fn thick_paints_mix_to_green_and_white_makes_them_lighter() {
    for colour in [LEMON, BLUE, WATER, [0x20, 0x18, 0x10]] {
        let got = dab(&mut Slot::thick(), colour);
        assert!(near(got, colour), "{colour:?} came back as {got:?}");
    }
    let mut slot = Slot::thick();
    dab(&mut slot, LEMON);
    let green = dab(&mut slot, BLUE);
    assert!(green[1] > green[0] + 30 && green[1] > green[2] + 20, "{green:?}");
    let pale = dab(&mut slot, WATER);
    assert!(pale.iter().zip(green).all(|(a, b)| *a > b + 8), "{green:?} with white is {pale:?}");
    assert!(!slot.go(1), "it does not run");
    slot.empty();
    assert!(slot.lift().is_none() && !slot.go(1));
    assert!(near(dab(&mut slot, WATER), WATER), "an emptied slot is still one of thick paint");
}

fn near(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2)
}

#[test]
fn a_brush_takes_from_an_empty_slot_what_it_brought() {
    for colour in [LEMON, BLUE, [0x20, 0x18, 0x10]] {
        let mut slot = Slot::default();
        let got = dab(&mut slot, colour);
        assert!(near(got, colour), "{colour:?} came back as {got:?}");
    }
    assert_eq!(Slot::default().lift(), None);
}

#[test]
fn yellow_and_blue_make_green_and_water_thins_it() {
    let mut slot = Slot::default();
    dab(&mut slot, LEMON);
    let green = dab(&mut slot, BLUE);
    assert!(green[1] > green[0] + 40 && green[1] > green[2] + 30, "{green:?}");
    let thin = dab(&mut slot, WATER);
    assert!(thin.iter().zip(green).all(|(a, b)| *a > b), "{green:?} with water is {thin:?}");
    assert!(thin[1] > thin[0] && thin[1] > thin[2], "it is still green: {thin:?}");
}

#[test]
fn stirring_loses_nothing_and_all_stays_within_the_slot() {
    let mut slot = Slot::default();
    slot.press([14.0, 20.0], LEMON);
    slot.press([44.0, 40.0], BLUE);
    let before = slot.all();
    for k in 0..30 {
        slot.stir([[2.0, 60.0][k % 2], 2.0 + 2.0 * k as f32]);
    }
    while slot.go(8) {}
    slot.all().iter().zip(before).for_each(|(now, was)| assert!((now - was).abs() < 0.002 * was, "{now} of {was}"));
    let picture = slot.picture();
    assert_eq!(picture.len(), SIDE * SIDE * 4);
    assert!([0, SIDE - 1].iter().all(|x| picture[x * 4 + 3] == 0), "its corners are bare");
}

#[test]
fn two_dabs_side_by_side_run_together_by_themselves_and_then_lie_still() {
    let mut slot = Slot::default();
    slot.press([22.0, 32.0], LEMON);
    slot.lift();
    slot.press([42.0, 32.0], BLUE);
    slot.lift();
    let at = |slot: &Slot, x: usize| -> [u8; 3] { slot.picture()[(32 * SIDE + x) * 4..][..3].try_into().unwrap() };
    let apart = |slot: &Slot| at(slot, 20)[0].abs_diff(at(slot, 44)[0]);
    let before = apart(&slot);
    let mut steps = 0;
    while slot.go(1) {
        steps += 1;
        assert!(steps < 2000);
    }
    assert!(apart(&slot) < before - 20, "{before} and then {}", apart(&slot));
    let still = slot.picture();
    slot.go(50);
    assert!(slot.picture() == still);
}
