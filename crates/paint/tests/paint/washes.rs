//! Washes of one sheet: played live or again they come to the same, and their picture is the colour that was asked for.

use ludwig_paint::grain::Grain;
use ludwig_paint::spare::Spare;
use ludwig_paint::stick::Touch;
use ludwig_paint::surface::SIDE;
use ludwig_paint::wash::{Dab, Wash, Washes, paint};
use ludwig_paint::water::Brush;
use std::collections::BTreeMap;

const BLUE: [u8; 3] = [94, 168, 226];

/// A stroke along x from 10 to 50 mm at this height, a dab in every second step.
fn wash(at: u64, y: f64, colour: [u8; 3]) -> Wash {
    let dab =
        |i: u32| Dab { touch: Touch { x: 10.0 + 2.0 * f64::from(i), y, press: 0.5, ..Touch::default() }, after: 2 * i };
    Wash {
        brush: Brush { width: 12.0, paint: paint(colour) },
        at,
        ways: vec![(0..21).map(dab).collect()],
        spares: Vec::new(),
    }
}

/// Its first dabs.
fn begun(wash: &Wash, dabs: usize) -> Wash {
    Wash { ways: vec![wash.ways[0][..dabs].to_vec()], ..wash.clone() }
}

/// What a page has in the end that takes each tile when it is told of it.
#[derive(Default, PartialEq)]
struct Page(BTreeMap<(i32, i32), Vec<u8>>);

impl Page {
    fn take(&mut self, washes: &mut Washes) {
        for (at, there) in washes.changed() {
            if there {
                self.0.insert(at, washes.picture(at))
            } else {
                self.0.remove(&at)
            };
        }
    }
}

fn played(all: &[Wash]) -> Page {
    let (mut washes, mut page) = (Washes::new(Grain::ROUGH), Page::default());
    washes.show(0, all);
    assert!(washes.go(u64::MAX, u32::MAX) && !washes.wet());
    page.take(&mut washes);
    page
}

#[test]
fn drawn_live_with_dabs_that_come_late_it_is_what_is_played_again() {
    let all = [wash(0, 20.0, BLUE), wash(70, 28.0, [230, 150, 90]), wash(3000, 24.0, BLUE)];
    let (mut washes, mut page) = (Washes::new(Grain::ROUGH), Page::default());
    for (i, wash) in all.iter().enumerate() {
        for dabs in 1..=21 {
            washes.show(i, &[begun(wash, dabs)]);
            // Time has gone on further than the next dab, every now and then.
            let now = wash.at + 2 * dabs as u64 + if dabs % 7 == 0 { 9 } else { 1 };
            while !washes.go(now, 3) {}
            page.take(&mut washes);
        }
    }
    while !washes.go(u64::MAX, 50) {
        page.take(&mut washes);
    }
    page.take(&mut washes);
    assert!(page == played(&all));
}

#[test]
fn a_wash_taken_back_was_never_there_and_one_further_back_may_change() {
    let all = [wash(0, 20.0, BLUE), wash(60, 28.0, BLUE), wash(5000, 24.0, BLUE)];
    let (mut washes, mut page) = (Washes::new(Grain::ROUGH), Page::default());
    let changed = [all[0].clone(), wash(60, 40.0, BLUE), all[2].clone()];
    let ways: [(usize, &[Wash], &[Wash]); 5] =
        [(0, &all, &all), (2, &[], &all[..2]), (1, &[], &all[..1]), (1, &changed[1..], &changed), (0, &[], &[])];
    for (keep, new, left) in ways {
        washes.show(keep, new);
        assert!(washes.go(u64::MAX, u32::MAX));
        page.take(&mut washes);
        assert_eq!(washes.washes(), left);
        assert!(page == played(left), "{} washes", left.len());
    }
    assert!(page.0.is_empty());
}

#[test]
fn a_wash_has_its_colour_in_the_middle_a_dark_rim_and_a_clear_sheet_around_it() {
    let page = played(&[wash(0, 20.0, BLUE)]);
    // The mean light on white over a square of half a millimetre, at a place in mm.
    let light = |x: f64, y: f64| {
        let (i, j) = ((x * 8.0) as usize, (y * 8.0) as usize);
        let mut sum = [0.0; 3];
        for (i, j) in (j..j + 16).flat_map(|j| (i..i + 16).map(move |i| (i, j))) {
            let at = ((i / SIDE) as i32, (j / SIDE) as i32);
            let cell = (j % SIDE * SIDE + i % SIDE) * 4;
            let px =
                page.0.get(&at).map_or([0; 4], |t| [t[cell], t[cell + 1], t[cell + 2], t[cell + 3]]).map(f64::from);
            (0..3).for_each(|k| sum[k] += (255.0 - px[3] + px[3] * px[k] / 255.0) / 256.0);
        }
        sum
    };
    let middle = light(30.0, 19.0);
    (0..3).for_each(|k| assert!((middle[k] - f64::from(BLUE[k])).abs() < 24.0, "{middle:?}"));
    let rim = light(30.0, 13.9);
    assert!(rim[0] < middle[0] - 10.0, "rim {rim:?}, middle {middle:?}");
    assert_eq!(light(30.0, 10.0), [255.0; 3]);
}

#[test]
fn where_tape_lay_the_paper_stays_dry() {
    // A tape of 10 mm across the stroke, in cells of half a millimetre.
    let tape = Spare::new(vec![[50.0, 0.0], [70.0, 0.0], [70.0, 80.0], [50.0, 80.0]]);
    let mut washes = Washes::new(Grain::ROUGH);
    washes.show(0, &[Wash { spares: vec![tape], ..wash(0, 20.0, BLUE) }]);
    assert!(washes.go(u64::MAX, u32::MAX));
    let tile = |i| washes.picture((i, 2)).chunks_exact(4).filter(|px| px[3] > 0).count();
    // The tile from 24 to 32 mm lies beneath, but for a millimetre; those on both sides are painted.
    assert!(tile(3) < SIDE * SIDE / 4 && tile(2) > SIDE * SIDE / 2 && tile(5) > SIDE * SIDE / 2);
}

/// Copies carry the times of what they were made from, so the clock goes back at them.
#[test]
fn copies_are_as_dry_and_as_wet_together_as_what_they_were_made_from() {
    let set = [wash(700, 20.0, BLUE), wash(770, 28.0, [230, 150, 90]), wash(5000, 24.0, BLUE)];
    // The paper repeats after 64 mm, so there a copy comes to the same picture.
    let copy = |wash: &Wash| {
        let mut wash = wash.clone();
        wash.ways[0].iter_mut().for_each(|dab| dab.touch.y += 64.0);
        wash
    };
    let all: Vec<Wash> = set.iter().cloned().chain(set.iter().map(copy)).collect();
    let page = played(&all);
    let alone = played(&set);
    for ((i, j), tile) in &alone.0 {
        assert!(page.0.get(&(*i, *j)) == Some(tile), "the first ones at {i}, {j}");
        assert!(page.0.get(&(*i, j + 8)) == Some(tile), "their copies at {i}, {j}");
    }
    // One drawn live after them shows at once, whatever their clock says.
    let mut washes = Washes::new(Grain::ROUGH);
    washes.show(0, &all);
    assert!(washes.go(u64::MAX, u32::MAX));
    washes.changed();
    washes.show(all.len(), &[wash(9000, 50.0, BLUE)]);
    assert!(washes.go(9000, u32::MAX));
    assert!(washes.wet() && washes.changed().iter().any(|(at, there)| *there && *at == (1, 6)));
}

/// The sheet mixes as the palette does, wet in wet and over a dry one. Clear water leaves nothing, and carries the paint on that it runs into.
#[test]
fn yellow_and_blue_are_green_on_the_sheet_and_water_carries_them_on() {
    let [lemon, blue, water] = [[0xf5, 0xdc, 0x2f], [0x1c, 0x86, 0xb8], [255; 3]];
    // What a tile, 8 mm along and up, looks like on white paper from so many of its rows on.
    let seen = |all: &[Wash], at: (i32, i32), from: usize| {
        let page = played(all);
        let Some(tile) = page.0.get(&at) else { return [255.0; 3] };
        let over = |px: &[u8]| [0, 1, 2].map(|k| 255.0 - f64::from(px[3]) / 255.0 * (255.0 - f64::from(px[k])));
        let cells = tile[from * SIDE * 4..].chunks_exact(4).map(over);
        cells.fold([0.0; 3], |sum, px| [0, 1, 2].map(|k| sum[k] + px[k] / ((SIDE - from) * SIDE) as f64))
    };
    for after in [60, 5000] {
        let [red, green, blue] = seen(&[wash(0, 20.0, lemon), wash(after, 20.0, blue)], (3, 2), 0);
        assert!(green > red + 30.0 && green > blue + 15.0, "after {after}: {red} {green} {blue}");
    }
    assert!(seen(&[wash(0, 20.0, water)], (3, 2), 0) == [255.0; 3]);
    // From 27 mm up, past the edge of the blue at 26.
    let [alone, carried] =
        [&[wash(0, 20.0, blue)][..], &[wash(0, 20.0, blue), wash(60, 30.0, water)]].map(|all| seen(all, (3, 3), 24));
    assert!(alone[0] > 254.9 && carried[0] < 250.0, "{alone:?} and with water beside it {carried:?}");
}
