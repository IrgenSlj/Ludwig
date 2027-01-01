//! A rubber takes paint away where it touches and leaves a faint trace, as on paper (A8).

use ludwig_paint::grain::Grain;
use ludwig_paint::run::{Mark, Run};
use ludwig_paint::stick::{Kind, Stick, Touch};

fn mark(kind: Kind, y: f64, press: f64) -> Mark {
    let way = (0..=20).map(|i| Touch { x: 5.0 + f64::from(i), y, press, ..Touch::default() }).collect();
    Mark { stick: Stick { kind, width: 4.0, colour: [200, 40, 30], worth: 1.0 }, ways: vec![way], spares: Vec::new() }
}

fn run(marks: &[Mark]) -> Run {
    let mut run = Run::new(Grain::FINE);
    run.show(0, marks);
    run
}

/// The pigment along the stroke's middle, all cells added up.
fn pigment(run: &Run) -> u64 {
    (40..56).flat_map(|y| (60..180).map(move |x| (x, y))).map(|(x, y)| u64::from(run.surface().much(x, y))).sum()
}

#[test]
fn it_takes_most_away_the_more_the_harder_and_leaves_a_trace() {
    for kind in Kind::ALL {
        let drawn = mark(kind, 6.0, 0.6);
        let rubbed =
            |press, times| pigment(&run(&[vec![drawn.clone()], vec![mark(Kind::Rubber, 6.0, press); times]].concat()));
        let (was, light, firm, long) = (rubbed(0.5, 0), rubbed(0.1, 1), rubbed(1.0, 1), rubbed(1.0, 30));
        assert!(was > light && light > firm && firm >= long, "{kind:?}: {was} {light} {firm} {long}");
        assert!(firm * 4 < was, "{kind:?}: one firm stroke takes most of it: {was} {firm}");
        assert!(long > 0 && long * 5 < was, "{kind:?}: a trace stays: {was} {long}");
    }
}

#[test]
fn it_never_adds_and_makes_nothing_on_bare_paper() {
    let drawn = mark(Kind::Chalk, 6.0, 0.6);
    let (was, now) = (run(std::slice::from_ref(&drawn)), run(&[drawn, mark(Kind::Rubber, 7.0, 0.8)]));
    let cells = || (0..120).flat_map(|y| (0..260).map(move |x| (x, y)));
    assert!(cells().all(|(x, y)| now.surface().much(x, y) <= was.surface().much(x, y)));
    assert!(now.surface().places().eq(was.surface().places()));
    assert_eq!(run(&[mark(Kind::Rubber, 6.0, 1.0)]).surface().places().count(), 0);
}

#[test]
fn one_step_back_brings_the_paint_back_and_new_paint_goes_over_the_trace() {
    let (drawn, rubs) = (mark(Kind::Pastel, 6.0, 0.6), mark(Kind::Rubber, 6.0, 1.0));
    let was = pigment(&run(std::slice::from_ref(&drawn)));
    let mut run = run(&[drawn.clone(), rubs]);
    let rubbed = pigment(&run);
    run.show(2, std::slice::from_ref(&drawn));
    assert!(pigment(&run) > rubbed * 3);
    run.show(1, &[]);
    assert_eq!(pigment(&run), was);
}

/// A rubber that is wider than all that was drawn takes it all in one dab, and the same bits come out everywhere.
#[test]
fn a_wide_one_reaches_all_of_it_and_the_bits_are_the_same_everywhere() {
    let drawn = mark(Kind::Charcoal, 6.0, 0.6);
    let wide = Stick { kind: Kind::Rubber, width: 900.0, colour: [0; 3], worth: 100.0 };
    let dab = Mark {
        stick: wide,
        ways: vec![vec![Touch { x: 15.0, y: 6.0, press: 1.0, ..Touch::default() }]],
        spares: Vec::new(),
    };
    assert!(pigment(&run(&[drawn.clone(), dab])) * 4 < pigment(&run(std::slice::from_ref(&drawn))));
    let run = run(&[drawn, mark(Kind::Rubber, 7.0, 0.5)]);
    let bits = run
        .surface()
        .places()
        .flat_map(|at| run.surface().picture(at))
        .fold(0xcbf2_9ce4_8422_2325, |h: u64, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    assert_eq!(bits, 0x847b_873f_8cf3_8376, "{bits:#018x}");
}
