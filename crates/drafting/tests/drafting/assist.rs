//! Assist (V297): ortho, the angle steps and what a place snaps to are the person's own settings, each with a key and a
//! word. They hold the hand; a place typed or called is where it was given.

use crate::rig::line::{ludwig, said, talk};
use crate::rig::{Rig, path};
use ludwig_book::json;
use ludwig_drafting::ENTRIES;
use ludwig_ops::modes::Mode;
use ludwig_plane::snap::Kind;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::{Command, Pane};
use ludwig_sketchbook::tool::Assist;
use ludwig_sketchbook::tool::catalogue::Catalogue;

/// The wall lies level 300 px long, the beam crosses it upright, an arc begins where the wall ends.
fn rig() -> Rig {
    Rig::new(Catalogue::with(&ENTRIES))
}

fn run(r: &mut Rig, id: &str) {
    r.cmd(&format!(r#"{{"do":"run","id":"{id}"}}"#));
}

fn assist(r: &mut Rig, what: &str) {
    r.cmd(&format!(r#"{{"do":"assist",{what}}}"#));
}

fn now(r: &Rig) -> Assist {
    r.pad.chrome().assist.now
}

/// A line in hand whose first place is so many px from the middle, on nothing.
fn line_from(r: &mut Rig, x: f64, y: f64) -> Point2 {
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    let at = r.at(x, y);
    r.tap(at)
}

/// Both ends of the line drawn last.
fn ends(r: &Rig) -> [Point2; 2] {
    let drawn = r.drawn();
    let line = path(drawn.last().expect("a line"));
    [line.start(), line.end()]
}

/// Where the rig's `pick` presses: 2 px beside the point.
fn beside(r: &Rig, p: Point2) -> Point2 {
    r.pad.viewport().to_sheet(r.pad.viewport().to_screen(p) + ludwig_sketchbook::Vec2::new(2.0, -1.5))
}

#[test]
fn at_first_all_is_as_it_was() {
    let first = now(&rig());
    assert_eq!((first.ortho, first.polar, first.step, first.osnap), (false, true, 15, true));
    assert_eq!((first.lines, first.instruments), (true, false), "an instrument turns freely");
    assert!(Kind::ALL.iter().all(|&k| first.kinds.has(k) == (k != Kind::Grid)));
}

/// V396: on a drawing of the model the lines show thin, until the switch; what lies on a page shows as it prints.
#[test]
fn a_drawing_shows_its_lines_thin_until_the_switch_and_a_page_never() {
    let thin = |r: &mut Rig| {
        let papers = r.pad.take_scene().layers.expect("the papers are sent again");
        assert!(papers.iter().all(|l| l.thin == papers[0].thin));
        papers[0].thin
    };
    let mut r = ludwig(Mode::Design);
    let (mut pane, sheet) = (Pane::default(), r.pad.active_sheet().0.clone());
    assert!(pane.show(&r.pad, &sheet));
    let mut beside = |r: &Rig| pane.take_scene(&r.pad).layers.expect("sent there too")[0].thin;
    assert!(!now(&r).weights && thin(&mut r) && beside(&r));
    run(&mut r, "line_weights");
    assert!(now(&r).weights && !thin(&mut r) && !beside(&r), "in another view as well");
    let kept: Assist = json::from_str(&json::to_string(&now(&r))).unwrap();
    assert!(kept.weights, "it is kept with the settings");
    run(&mut r, "line_weights");
    assert!(thin(&mut r));
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Page"}"#);
    assert!(!thin(&mut r), "a page is what is printed");
}

#[test]
fn a_kind_that_is_off_is_not_snapped_to() {
    for off in [false, true] {
        let mut r = rig();
        let end = r.at(-200.0, 0.0);
        if off {
            assist(&mut r, r#""kind":"end","on":false"#);
        }
        line_from(&mut r, -120.0, 100.0);
        r.pick(end);
        let [_, to] = ends(&r);
        if off {
            assert!(
                to != end
                    && to.distance(end)
                        < 3.0
                            * r.pad
                                .viewport()
                                .to_sheet(Point2::ORIGIN)
                                .distance(r.pad.viewport().to_sheet(Point2::new(1.0, 0.0)))
            );
            assert_eq!(to.y.to_bits(), end.y.to_bits(), "the wall is still near: the place is on it");
        } else {
            assert_eq!(to, end);
        }
    }
}

#[test]
fn without_snap_a_place_is_where_the_hand_says() {
    let mut r = rig();
    run(&mut r, "osnap");
    assert!(!now(&r).osnap && now(&r).kinds.has(Kind::End), "which kinds there are is kept");
    line_from(&mut r, -120.0, 100.0);
    let end = r.at(-200.0, 0.0);
    let pressed = beside(&r, end);
    r.pick(end);
    assert_eq!(ends(&r)[1], pressed);
}

/// What a dimension measures is chosen, not placed, by the point near the pointer.
#[test]
fn without_snap_a_dimension_still_takes_an_arc() {
    let mut r = rig();
    run(&mut r, "osnap");
    r.cmd(r#"{"do":"pick","tool":"dimension"}"#);
    let (c, d) = (r.at(100.0, 60.0), 60.0 * core::f64::consts::FRAC_1_SQRT_2);
    let on = r.at(100.0 + d, 60.0 - d);
    r.tap(on);
    let past = r.at(100.0 + 2.0 * d, 60.0 - 2.0 * d);
    r.tap(past);
    let drawn = r.drawn();
    let [item] = drawn.as_slice() else { panic!("one dimension, got {}: {c:?}", drawn.len()) };
    assert!(matches!(item.body, ludwig_book::model::Body::Dimension(_)));
}

#[test]
fn with_ortho_the_second_place_is_level_or_upright() {
    for (to, level) in [((60.0, 130.0), true), ((-20.0, 220.0), false)] {
        for (ortho, shift) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut r = rig();
            run(&mut r, "polar");
            if ortho {
                run(&mut r, "ortho");
            }
            let from = line_from(&mut r, 0.0, 80.0);
            r.mods.shift = shift;
            let at = r.at(to.0, to.1);
            let at = r.tap(at);
            let [start, end] = ends(&r);
            let held = match level {
                true => Point2::new(at.x, from.y),
                false => Point2::new(from.x, at.y),
            };
            assert_eq!(start, from);
            assert_eq!(end, if ortho != shift { held } else { at }, "ortho {ortho}, Shift {shift}: it turns it round");
        }
    }
}

#[test]
fn what_is_near_says_how_far_along_under_ortho() {
    let mut r = rig();
    run(&mut r, "ortho");
    let from = line_from(&mut r, -20.0, 60.0);
    let wall = r.at(100.0, 0.0);
    r.pick(wall);
    assert_eq!(ends(&r)[1], Point2::new(wall.x, from.y));
}

#[test]
fn a_chain_still_closes_on_its_start_under_ortho() {
    let mut r = rig();
    run(&mut r, "ortho");
    r.cmd(r#"{"do":"pick","tool":"polyline"}"#);
    let places = [(-10.0, 60.0), (90.0, 62.0), (91.0, 160.0)].map(|(x, y)| r.at(x, y));
    for at in places {
        r.tap(at);
    }
    r.pick(places[0]);
    let drawn = r.drawn();
    let [item] = drawn.as_slice() else { panic!("one closed path, got {}", drawn.len()) };
    assert!(path(item).closed());
}

#[test]
fn a_move_goes_level_under_ortho() {
    let mut r = rig();
    run(&mut r, "ortho");
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    let on = r.at(20.0, 0.0);
    r.pick(on);
    run(&mut r, "move");
    let (a, b) = (r.at(200.0, -100.0), r.at(260.0, -60.0));
    r.tap(a);
    r.tap(b);
    let wall = r.sheet().live().find(|i| i.meta.id == "wall").expect("the wall").clone();
    let (was, now) = (r.at(-200.0, 0.0), path(&wall).start());
    assert!(now.y == was.y && (now.x - was.x - (b.x - a.x)).abs() < 1e-9, "{was:?} to {now:?}");
}

#[test]
fn the_angle_steps_are_the_persons() {
    // 45 degrees is a step of 15 and of 45, and none of 30 or of nothing.
    for (step, lands) in [(15, true), (30, false), (45, true), (0, false)] {
        let mut r = rig();
        if step == 0 {
            run(&mut r, "polar");
        } else {
            assist(&mut r, &format!(r#""step":{step}"#));
        }
        let from = line_from(&mut r, 0.0, 80.0);
        let to = r.at(90.0, 170.0);
        r.pick(to);
        let by = ends(&r)[1] - from;
        assert_eq!((by.x - by.y).abs() < 1e-9, lands, "{step}: {by:?}");
    }
    let mut r = rig();
    assist(&mut r, r#""lines":false"#);
    let from = line_from(&mut r, 0.0, 80.0);
    let to = r.at(90.0, 170.0);
    r.pick(to);
    let by = ends(&r)[1] - from;
    assert!((by.x - by.y).abs() > 1e-3, "the steps are the instruments' alone: {by:?}");
}

/// A length typed goes along the step that the line lies on, whichever it is.
#[test]
fn a_length_goes_along_a_step_of_five_degrees() {
    let mut r = rig();
    assist(&mut r, r#""step":5"#);
    let from = line_from(&mut r, 0.0, 80.0);
    let dir = ludwig_math::angle::degree(20).vec();
    let to = r.at(0.0 + 100.0 * dir.x, 80.0 + 100.0 * dir.y);
    let screen = r.pad.viewport().to_screen(to);
    r.ev(ludwig_sketchbook::gesture::Phase::Move, screen);
    r.cmd(r#"{"do":"typed","text":"3000"}"#);
    let guide = ludwig_plane::guide::Guide { through: from, deg: 20 };
    assert_eq!(ends(&r)[1], guide.at(3000.0));
}

#[test]
fn a_place_that_was_given_is_never_moved() {
    let mut r = ludwig(Mode::Design);
    run(&mut r, "ortho");
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    for text in ["100,200", "431,517"] {
        said(&mut r, text);
    }
    assert_eq!(ends(&r), [Point2::new(100.0, 200.0), Point2::new(431.0, 517.0)], "typed");
    let refs = json::parse(r#"{"refs":[[0,0],[431,17]]}"#).unwrap();
    let made = r.pad.call("line", &refs, vec![]).unwrap();
    let (base, id) = (made.base, made.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
    assert_eq!(ends(&r), [Point2::new(0.0, 0.0), Point2::new(431.0, 17.0)], "a program's");
}

#[test]
fn each_has_its_key_in_every_mode() {
    for mode in Mode::ALL {
        let keys = ludwig(mode).pad.chrome().keys;
        for (chord, id) in [("f8", "ortho"), ("f10", "polar"), ("f3", "osnap"), ("primary+4", "assist")] {
            let of: Vec<&str> = keys.iter().filter(|k| k.chord == chord).map(|k| k.id).collect();
            assert_eq!(of, [id], "{chord} in {}", mode.name());
        }
    }
}

#[test]
fn each_is_a_word_in_the_line_too() {
    for mode in [Mode::Design, Mode::Solid] {
        let mut r = ludwig(mode);
        for (word, answer) in [
            ("ortho", "Ortho on"),
            ("ortho", "Ortho off"),
            ("ortho on", "Ortho on"),
            ("ortho on", "Ortho on"),
            ("polar 30", "Angle steps 30°"),
            ("polar off", "Angle steps off"),
            ("angle steps on", "Angle steps 30°"),
            ("osnap off", "Snap off"),
            ("snap", "Snap on"),
            ("polar 7", "The angle steps are 5, 10, 15, 30, 45 or 90."),
        ] {
            assert_eq!(said(&mut r, word), answer, "{word} in {}", mode.name());
        }
        let kept = now(&r);
        assert_eq!((kept.ortho, kept.polar, kept.step, kept.osnap), (true, true, 30, true));
    }
}

/// In the middle of a line the key holds the place that the pointer shows, at once, and the line goes on.
#[test]
fn the_key_works_in_the_middle_of_a_command() {
    let mut r = ludwig(Mode::Design);
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    said(&mut r, "100,200");
    let at = r.pad.viewport().to_screen(Point2::new(900.0, 460.0));
    r.ev(ludwig_sketchbook::gesture::Phase::Move, at);
    let before = talk(&r).wants;
    r.take_draft();
    run(&mut r, "ortho");
    assert_eq!(talk(&r).wants, before, "the line is still in hand");
    assert!(r.take_draft().is_some(), "and is shown anew");
    said(&mut r, "3000");
    assert_eq!(ends(&r), [Point2::new(100.0, 200.0), Point2::new(3100.0, 200.0)]);
}

#[test]
fn the_settings_are_there_the_next_time() {
    let mut r = rig();
    assert!(!json::to_string(&r.pad.chrome().prefs).contains("assist"), "what is as it was is not written");
    run(&mut r, "ortho");
    assist(&mut r, r#""step":45,"instruments":true"#);
    assist(&mut r, r#""kind":"middle","on":false"#);
    let kept = json::to_string(&r.pad.chrome().prefs);
    let mut next = rig();
    next.pad.command(Command::Prefs { prefs: Box::new(json::from_str(&kept).unwrap()) }).unwrap();
    assert_eq!(now(&next), now(&r));
    let now = now(&next);
    assert!(now.ortho && now.instruments && now.step == 45 && !now.kinds.has(Kind::Middle));
}

#[test]
fn a_step_that_is_none_is_refused() {
    let mut r = rig();
    for wrong in [r#""step":7"#, r#""step":0"#, r#""kind":"grid","on":true"#, r#""kind":"corner","on":true"#] {
        let cmd = json::from_str(&format!(r#"{{"do":"assist",{wrong}}}"#));
        assert!(cmd.map_or(true, |cmd: Command| r.pad.command(cmd).is_err()), "{wrong}");
    }
    assert_eq!(now(&r), now(&rig()));
}

#[test]
fn the_window_shows_the_signs_only_while_it_is_open() {
    let mut r = rig();
    assert!(r.pad.chrome().assist.signs.is_empty());
    run(&mut r, "assist");
    let shown = r.pad.chrome().assist;
    let names: Vec<&str> = shown.signs.iter().map(|s| s.name).collect();
    assert_eq!(
        names,
        ["End", "Intersection", "Middle", "Centre", "Quadrant", "Perpendicular", "Tangent", "Track", "Nearest"]
    );
    assert!(shown.signs.iter().all(|s| !s.lines.is_empty()));
    run(&mut r, "assist");
    assert!(r.pad.chrome().assist.signs.is_empty());
}

#[test]
fn a_solid_is_told_which_kinds_are_off() {
    let mut r = rig();
    let out = |r: &Rig| {
        let said = json::to_string(&r.pad.chrome().assist);
        let (_, rest) = said.split_once(r#""out":"#)?;
        rest.split(',').next()?.parse::<u32>().ok()
    };
    assert_eq!(out(&r), None);
    assist(&mut r, r#""kind":"middle","on":false"#);
    assert_eq!(out(&r), Some(0b0010));
    assist(&mut r, r#""kind":"nearest","on":false"#);
    assert_eq!(out(&r), Some(0b1010));
    run(&mut r, "osnap");
    assert_eq!(out(&r), Some(0b1111));
}
