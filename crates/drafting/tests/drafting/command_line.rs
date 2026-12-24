//! The command line (V150): typed names and short names run the table's commands, as their keys do.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_ops::modes::Mode;
use ludwig_ops::table::{pad as p, shared as s};
use ludwig_ops::{CommandSpec, Family};
use ludwig_sketchbook::pad::hosted;
use std::collections::BTreeMap;

/// The program that has the mode, in it, with the line open.
fn ludwig(mode: &str) -> Rig {
    let mut r = framed();
    let program = if ["sketch", "art"].contains(&mode) { "pad" } else { "ludwig" };
    r.cmd(&format!(r#"{{"do":"program","program":"{program}"}}"#));
    r.cmd(&format!(r#"{{"do":"mode","mode":"{mode}"}}"#));
    r.cmd(r#"{"do":"line","open":true}"#);
    r
}

fn typed(r: &mut Rig, text: &str) {
    r.cmd(&format!(r#"{{"do":"typed","text":"{text}"}}"#));
}

/// The line's last answer.
fn answer(r: &Rig) -> String {
    let line = r.pad.chrome().line.expect("the mode has a line");
    line.said.last().filter(|s| !s.typed).map(|s| s.text.clone()).unwrap_or_default()
}

fn plain(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

#[test]
fn a_command_starts_by_its_name_its_short_name_and_its_id_in_any_case() {
    for word in ["line", "Line", "L", "l", " line "] {
        let mut r = ludwig("design");
        r.cmd(r#"{"do":"cancel"}"#);
        typed(&mut r, word);
        assert_eq!(r.pad.chrome().current, "line", "{word:?}");
    }
    let mut r = ludwig("design");
    typed(&mut r, "titleblock");
    assert!(!answer(&r).starts_with("No command"), "a name of two words is typed as one: {}", answer(&r));
}

/// Every command a hand can start in a mode of Ludwig's starts by what is typed, and no word means two.
#[test]
fn every_command_of_a_mode_has_its_words_and_no_word_means_two() {
    for mode in [Mode::Design, Mode::Solid, Mode::Sketch, Mode::Art] {
        let r = ludwig(mode.id());
        let mut words: BTreeMap<String, &str> = BTreeMap::new();
        let mut twice = Vec::new();
        // The pad has no 3D to see a solid in, and a digit alone says which opacity.
        let seen = |c: &CommandSpec| c.family != Family::Solid || matches!(mode, Mode::Design | Mode::Solid);
        for c in hosted(r.pad.catalogue()).filter(|c| mode.profile().runs(c) && seen(c) && **c != p::OPACITY) {
            for word in [plain(c.id), plain(c.name), plain(c.alias)] {
                if !word.is_empty() && *words.entry(word.clone()).or_insert(c.id) != c.id {
                    twice.push(format!("{word}: {} and {}", words[&word], c.id));
                }
            }
        }
        assert_eq!(twice, Vec::<String>::new(), "{mode:?}");
        assert!(words.len() > 5, "{mode:?}");
        for word in words.keys() {
            let mut r = ludwig(mode.id());
            r.cmd(r#"{"do":"line","everywhere":true}"#);
            typed(&mut r, word);
            assert!(!answer(&r).starts_with("No command"), "{mode:?} {word}: {}", answer(&r));
        }
    }
}

#[test]
fn enter_on_an_empty_line_ends_the_command_and_then_starts_it_again() {
    let mut r = ludwig("design");
    typed(&mut r, "circle");
    for (now, said) in [("select", "Circle"), ("circle", "Circle"), ("select", "Circle")] {
        typed(&mut r, "");
        assert_eq!((r.pad.chrome().current, answer(&r).as_str()), (now, said));
    }
}

#[test]
fn a_wrong_word_changes_nothing_and_says_what_is_near() {
    let mut r = ludwig("design");
    typed(&mut r, "line");
    typed(&mut r, "circel");
    assert_eq!(r.pad.chrome().current, "line", "the tool stays in hand");
    assert!(answer(&r).starts_with("No command “circel”") && answer(&r).contains("Circle"), "{}", answer(&r));
    typed(&mut r, "rect");
    assert!(answer(&r).contains("Rectangle"), "{}", answer(&r));
    typed(&mut r, "qqqqqq");
    assert_eq!(answer(&r), "No command “qqqqqq”.");
}

#[test]
fn a_command_of_another_mode_is_named_with_its_mode() {
    let mut r = ludwig("3d");
    typed(&mut r, "circle");
    assert_eq!(answer(&r), "Circle works in 2D.");
}

/// The hand and the line take turns inside one command.
#[test]
fn a_line_started_by_word_is_drawn_by_hand_and_ended_by_the_line() {
    let mut r = ludwig("design");
    let before = r.drawn().len();
    typed(&mut r, "l");
    r.pick(r.at(200.0, 200.0));
    r.pick(r.at(320.0, 200.0));
    typed(&mut r, "");
    assert_eq!(r.drawn().len(), before + 1);
}

#[test]
fn while_the_line_is_open_the_keys_that_type_rest_and_chords_work() {
    let mut r = ludwig("design");
    let chords = |r: &Rig| r.pad.chrome().keys.iter().map(|k| k.chord.clone()).collect::<Vec<_>>();
    assert!(chords(&r).iter().all(|c| c.len() > 1 && !c.starts_with("shift+")), "{:?}", chords(&r));
    assert!(chords(&r).contains(&"primary+z".into()) && chords(&r).contains(&"delete".into()));
    r.cmd(r#"{"do":"line","open":false}"#);
    assert!(chords(&r).iter().any(|c| c.len() == 1));
}

#[test]
fn it_is_closed_at_first_and_out_of_sketch_and_art_until_it_is_asked_for() {
    let mut r = framed();
    r.cmd(r#"{"do":"program","program":"pad"}"#);
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    assert!(!r.pad.chrome().line.expect("2D has it").open);
    r.cmd(r#"{"do":"line","open":true}"#);
    r.cmd(r#"{"do":"mode","mode":"art"}"#);
    assert!(r.pad.chrome().line.is_none());
    assert!(r.pad.chrome().keys.iter().any(|k| k.chord.len() == 1), "so its keys work at once");
    r.cmd(r#"{"do":"line","everywhere":true}"#);
    assert!(r.pad.chrome().line.is_some_and(|l| l.open));
    // Kept for the next visit, and nothing is written for who never used it.
    let prefs = ludwig_book::json::to_string(&r.pad.chrome().prefs);
    let mut again = framed();
    assert!(!ludwig_book::json::to_string(&again.pad.chrome().prefs).contains("\"line\":{"));
    again.cmd(&format!(r#"{{"do":"prefs","prefs":{prefs}}}"#));
    assert!(again.pad.chrome().line.is_some_and(|l| l.open));
}

/// What only the page can do, such as saving, it is asked for once.
#[test]
fn the_page_is_asked_for_what_only_it_can_do() {
    let mut r = ludwig("design");
    typed(&mut r, "save");
    let first = r.pad.chrome().line.unwrap().ask.unwrap();
    assert_eq!(first.1, s::SAVE.id);
    typed(&mut r, "save");
    assert!(r.pad.chrome().line.unwrap().ask.unwrap().0 > first.0);
    let mut r = ludwig("3d");
    typed(&mut r, "zoom in");
    assert_eq!(r.pad.chrome().line.unwrap().ask.unwrap().1, s::ZOOM_IN.id, "3D's own zoom");
}
