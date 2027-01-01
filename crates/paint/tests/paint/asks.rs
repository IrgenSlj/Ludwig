//! A page that asks in bytes gets the paint that the strokes have anywhere.

use ludwig_paint::ask::{Runs, stick, touch};
use ludwig_paint::grain::Grain;
use ludwig_paint::run::{Mark, Run};
use ludwig_paint::spare::Spare;
use ludwig_paint::stick::Kind;
use ludwig_paint::wash::{Dab, Wash, Washes, paint};
use ludwig_paint::water::Brush;

const WAY: [[f32; 3]; 3] = [[-30.5, 10.0, 0.4], [20.25, 40.0, 0.6], [90.0, 41.5, 0.8]];
const SPARE: [[f32; 2]; 3] = [[0.0, 0.0], [30.0, 0.0], [10.5, 60.0]];
const PAPER: u32 = 2;

fn question(run: u32, paper: u32, keep: u32, marks: u32) -> Vec<u8> {
    let mut words = vec![run, paper, keep, marks];
    for _ in 0..marks {
        words.extend([1, 24.0f32.to_bits(), 1.5f32.to_bits(), 0x00c8_5a28, 1, WAY.len() as u32]);
        words.extend(WAY.iter().flatten().map(|v| v.to_bits()));
        words.extend([1, SPARE.len() as u32]);
        words.extend(SPARE.iter().flatten().map(|v| v.to_bits()));
    }
    words.into_iter().flat_map(u32::to_le_bytes).collect()
}

fn tiles(answer: &[u8]) -> Vec<[i32; 3]> {
    let words: Vec<i32> = answer.chunks(4).map(|b| i32::from_le_bytes(b.try_into().unwrap())).collect();
    words.chunks(3).map(|t| t.try_into().unwrap()).collect()
}

#[test]
fn a_question_in_bytes_is_answered_with_the_strokes_own_paint() {
    let mut runs = Runs::default();
    let told = tiles(&runs.show(&question(7, PAPER, 0, 2)).unwrap());
    let mut own = Run::new(Grain::ALL[PAPER as usize]);
    let (ways, spares) = (vec![WAY.map(touch).to_vec()], vec![Spare::new(SPARE.to_vec())]);
    let mark = Mark { stick: stick(Kind::Pastel, 24.0, 1.5, [200, 90, 40]), ways, spares };
    let changed = own.show(0, &[mark.clone(), mark]);
    assert_eq!(told, changed.iter().map(|&(i, j)| [i, j, 1]).collect::<Vec<_>>());
    for &at in &changed {
        assert_eq!(runs.tile(7, at).unwrap(), own.surface().picture(at));
    }
    // One stroke less, then none: the tiles are told of as gone.
    assert!(!runs.show(&question(7, PAPER, 1, 0)).unwrap().is_empty());
    assert!(tiles(&runs.show(&question(7, PAPER, 0, 0)).unwrap()).iter().all(|t| t[2] == 0));
    runs.end(7);
    assert!(runs.tile(7, (0, 0)).is_none());
}

#[test]
fn another_paper_makes_it_anew() {
    let mut runs = Runs::default();
    runs.show(&question(1, 0, 0, 1)).unwrap();
    let smooth = runs.tile(1, (0, 0)).unwrap();
    runs.show(&question(1, PAPER, 0, 1)).unwrap();
    assert_ne!(runs.tile(1, (0, 0)).unwrap(), smooth);
}

#[test]
fn bytes_that_are_no_question_get_no_answer() {
    let mut runs = Runs::default();
    let whole = question(1, 0, 0, 1);
    for short in [0, 3, 16, whole.len() - 1] {
        assert!(runs.show(&whole[..short]).is_none(), "{short} bytes");
    }
    assert!(runs.show(&question(1, 99, 0, 1)).is_none(), "no such paper");
    assert!(runs.show(&question(1, 0, 5, 0)).is_none(), "keeps more than there is");
}

/// A question with washes along [`WAY`], a dab every 200 ms; each begins at the time in ms that it is told.
fn washes(run: u32, paper: u32, keep: u32, began: &[f64]) -> Vec<u8> {
    let mut words = vec![run, paper, keep, began.len() as u32];
    for began in began {
        let time = began.to_bits();
        words.extend([80.0f32.to_bits(), 0x00c8_5a28, time as u32, (time >> 32) as u32, 1, WAY.len() as u32]);
        for (i, [x, y, press]) in (0..).zip(WAY) {
            words.extend([x, y, press, 200.0 * i as f32].map(f32::to_bits));
        }
        words.extend([1, SPARE.len() as u32]);
        words.extend(SPARE.iter().flatten().map(|v| v.to_bits()));
    }
    words.into_iter().flat_map(u32::to_le_bytes).collect()
}

#[test]
fn washes_are_taken_and_flow_when_they_are_asked_to() {
    let mut runs = Runs::default();
    runs.wet(&washes(7, PAPER, 0, &[0.0, 1000.0])).unwrap();
    let far = runs.flow(7, 1700.0, 5).unwrap();
    assert_eq!(far, [2, 0, 0, 0, 1, 0, 0, 0], "five steps are not enough: no tiles, and it is wet");
    let near = runs.flow(7, 1700.0, 80).unwrap();
    assert!(near[0] == 1 && near.len() > 8, "nearly there: what changed since the beginning");
    let there = runs.flow(7, 1700.0, 30).unwrap();
    assert_eq!([there[0], there[4]], [0, 1], "there, and wet");
    while runs.flow(7, f64::INFINITY, 100).unwrap()[0] != 0 {}
    let mut own = Washes::new(Grain::ALL[PAPER as usize]);
    let dabs = (0..).zip(WAY).map(|(i, at)| Dab { touch: touch(at), after: 12 * i }).collect();
    // The water's cells are four of the paper's.
    let spares = vec![Spare::new(SPARE.map(|p| p.map(|v| v / 4.0)).to_vec())];
    let wash = Wash { brush: Brush { width: 10.0, paint: paint([200, 90, 40]) }, at: 0, ways: vec![dabs], spares };
    own.show(0, &[wash.clone(), Wash { at: 60, ..wash }]);
    assert!(own.go(u64::MAX, u32::MAX));
    let mut painted = 0;
    for (at, there) in own.changed() {
        assert_eq!(runs.tile(7, at).unwrap(), own.picture(at));
        painted += u32::from(there);
    }
    assert!(painted > 4);
    // None left: its tiles are told of as gone.
    runs.wet(&washes(7, PAPER, 0, &[])).unwrap();
    let gone = runs.flow(7, f64::INFINITY, 0).unwrap();
    assert!(gone[..8] == [0; 8] && gone.len() > 8 && tiles(&gone[8..]).iter().all(|t| t[2] == 0));
    runs.end(7);
    assert!(runs.flow(7, 0.0, 0).is_none() && runs.tile(7, (0, 0)).is_none());
}

#[test]
fn bytes_that_are_no_washes_are_not_taken() {
    let mut runs = Runs::default();
    let whole = washes(1, 0, 0, &[0.0]);
    for short in [0, 3, 16, whole.len() - 1] {
        assert!(runs.wet(&whole[..short]).is_none(), "{short} bytes");
    }
    assert!(runs.wet(&washes(1, 99, 0, &[0.0])).is_none(), "no such paper");
    assert!(runs.wet(&washes(1, 0, 5, &[])).is_none(), "keeps more than there is");
}
