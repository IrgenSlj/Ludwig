//! The command line (V150): typed names and short names run the table's commands, as their keys do.

use crate::rig::Rig;
use crate::rig::framed::framed;
use crate::rig::line::{answer, keyed, tools, typed};
use ludwig_book::json;
use ludwig_ops::modes::Mode;
use ludwig_ops::table::{self, pad as p, shared as s};
use ludwig_ops::{CommandSpec, Family};
use ludwig_sketchbook::pad::{Command, hosted};
use std::collections::{BTreeMap, BTreeSet};

/// The program that has the mode, in it, with the line open.
fn ludwig(mode: &str) -> Rig {
    let mut r = framed();
    let program = if ["sketch", "art"].contains(&mode) { "pad" } else { "ludwig" };
    r.cmd(&format!(r#"{{"do":"program","program":"{program}"}}"#));
    r.cmd(&format!(r#"{{"do":"in_view","space":{}}}"#, mode == "3d"));
    r.cmd(&format!(r#"{{"do":"mode","mode":"{mode}"}}"#));
    r.cmd(r#"{"do":"line","open":true}"#);
    r
}

/// All three modes, as the program has them.
fn one_program(mode: &str) -> Rig {
    let mut r = ludwig("design");
    r.cmd(&format!(r#"{{"do":"in_view","space":{}}}"#, mode == "3d"));
    r.cmd(&format!(r#"{{"do":"mode","mode":"{mode}"}}"#));
    r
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
    for mode in Mode::ALL {
        let r = ludwig(mode.id());
        let mut words: BTreeMap<String, &str> = BTreeMap::new();
        let mut twice = Vec::new();
        // Sketch has no solid and no building to see, and a digit alone says which opacity.
        let seen = |c: &CommandSpec| {
            !matches!(c.family, Family::Solid | Family::Building) || matches!(mode, Mode::Design | Mode::Solid)
        };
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

/// Nothing typed does the last command again, whatever kind it is (V191): what is done at once too, until a tool was taken.
#[test]
fn enter_on_an_empty_line_does_again_what_was_done_at_once() {
    let mut r = ludwig("design");
    typed(&mut r, "circle");
    typed(&mut r, "");
    typed(&mut r, "zoom in");
    let mut zoom = r.pad.chrome().zoom;
    for _ in 0..2 {
        typed(&mut r, "");
        let now = r.pad.chrome().zoom;
        assert!(now > zoom, "{now} after {zoom}");
        assert_eq!((r.pad.chrome().current, answer(&r).as_str()), ("select", "Zoom in"));
        zoom = now;
    }
    // With a tool in hand it ends the tool, and that is then the last command, taken by a key or by its name.
    r.cmd(r#"{"do":"pick","tool":"rectangle"}"#);
    for now in ["select", "rectangle"] {
        typed(&mut r, "");
        assert_eq!(r.pad.chrome().current, now);
    }
    assert_eq!(r.pad.chrome().zoom, zoom);
    // A wrong word is no command, and what the page runs is asked for again.
    typed(&mut r, "");
    typed(&mut r, "save");
    typed(&mut r, "qqqqqq");
    let asked = |r: &Rig| r.pad.chrome().line.ask.unwrap();
    let first = asked(&r);
    typed(&mut r, "");
    assert_eq!(asked(&r), (first.0 + 1, s::SAVE.id));
    let mut r = ludwig("3d");
    typed(&mut r, "zoom in");
    typed(&mut r, "");
    assert_eq!(asked(&r), (2, s::ZOOM_IN.id), "3D's own zoom");
}

/// The page keeps the long list, so each line has a number: how many there have been, and the latest of them.
#[test]
fn the_lines_said_are_counted() {
    let mut r = ludwig("design");
    let told = |r: &Rig| {
        let l = r.pad.chrome().line;
        (l.told, l.said.len())
    };
    assert_eq!(told(&r), (0, 0));
    typed(&mut r, "qqqqqq");
    assert_eq!(told(&r), (2, 2));
    for _ in 0..40 {
        typed(&mut r, "qqqqqq");
    }
    assert_eq!(told(&r), (82, 50));
}

#[test]
fn a_wrong_word_changes_nothing_and_says_what_is_near() {
    let mut r = ludwig("design");
    typed(&mut r, "line");
    typed(&mut r, "circel");
    assert_eq!(r.pad.chrome().current, "line", "the tool stays in hand");
    assert!(answer(&r).starts_with("No command “circel”") && answer(&r).contains("Circle"), "{}", answer(&r));
    typed(&mut r, "qqqqqq");
    assert_eq!(answer(&r), "No command “qqqqqq”.");
}

/// DS4: Enter takes the first command that the letters begin, which the line shows in black; what everyday words mean is only offered.
#[test]
fn enter_takes_the_first_that_the_letters_begin() {
    let mut r = ludwig("design");
    let taken = |r: &mut Rig, letters: &str| {
        offered(r, letters);
        let offers = r.pad.chrome().line.offers;
        offers.iter().filter(|o| o.taken).map(|o| o.name).collect::<Vec<_>>()
    };
    assert_eq!(taken(&mut r, "rect"), ["Rectangle"]);
    assert_eq!(taken(&mut r, "mo"), ["Move"], "not Move edge");
    assert_eq!(taken(&mut r, "circel"), [""; 0]);
    assert_eq!(taken(&mut r, "explode"), ["Take apart"], "a word that drawing hands know");
    typed(&mut r, "rect");
    assert_eq!(r.pad.chrome().current, "rectangle");
    // No number or place begins a name: X alone would be the construction line.
    typed(&mut r, "line");
    for text in ["@x", "12x"] {
        assert_eq!(taken(&mut r, text), [""; 0], "{text}");
        typed(&mut r, text);
        assert_eq!(r.pad.chrome().current, "line", "{text}");
    }
}

/// DS4: a word or a number that is not understood stays to be put right; at rest the empty line names what Enter starts again.
#[test]
fn what_was_not_understood_stays_and_enter_names_what_it_repeats() {
    let mut r = ludwig("design");
    let line = |r: &Rig| r.pad.chrome().line;
    typed(&mut r, "line");
    for text in ["3o00", "qqqqqq"] {
        typed(&mut r, text);
        assert_eq!(line(&r).wrong, text);
    }
    typed(&mut r, "0,0");
    assert_eq!(line(&r).wrong, "");
    r.cmd(r#"{"do":"cancel"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!(line(&r).takes, "Enter repeats Line");
    typed(&mut r, "");
    assert_eq!(r.pad.chrome().current, "line");
}

fn offered(r: &mut Rig, letters: &str) -> Vec<&'static str> {
    r.cmd(&format!(r#"{{"do":"typing","text":"{letters}"}}"#));
    r.pad.chrome().line.offers.iter().map(|o| o.name).collect()
}

/// While a word is typed the commands it may become are offered: those whose name begins so, then those that everyday
/// words mean, never more than fit.
#[test]
fn words_are_offered_while_typing() {
    let mut r = ludwig("design");
    assert_eq!(offered(&mut r, "rec")[0], "Rectangle");
    let l = offered(&mut r, "l");
    assert_eq!((l[0], l.len()), ("Line", 6), "a short name in full comes first: {l:?}");
    assert!(offered(&mut r, "spline").contains(&"Smooth curve"));
    assert!(offered(&mut r, "facade").contains(&"Elevation"));
    let twice = offered(&mut r, "floor plan");
    assert_eq!(twice.iter().filter(|n| **n == "Floor plan").count(), 1, "{twice:?}");
    for none in ["", " ", "3000", "@20,30", "1:50", "qqqq"] {
        assert_eq!(offered(&mut r, none), Vec::<&str>::new(), "{none}");
    }
    offered(&mut r, "rec");
    typed(&mut r, "rectangle");
    assert_eq!(r.pad.chrome().line.offers.len(), 0, "a word that ran is offered no more");
    let solid = offered(&mut ludwig("3d"), "sub");
    assert_eq!(solid, ["Subtract"]);
}

/// The options of the tool in hand come before the commands of the same letters, as they do when Enter is pressed.
#[test]
fn a_tools_own_word_is_offered_no_command() {
    let mut r = ludwig("design");
    typed(&mut r, "circle");
    assert_eq!(offered(&mut r, "dia"), Vec::<&str>::new());
    assert_eq!(offered(&mut r, "mirr"), ["Mirror"]);
}

#[test]
fn an_everyday_word_is_answered_with_what_it_may_mean() {
    let mut r = ludwig("design");
    typed(&mut r, "spline");
    assert!(answer(&r).contains("Smooth curve (SPL)"), "{}", answer(&r));
}

/// A word that drawing hands know a command by runs it, and the answer teaches our name and short name.
#[test]
fn the_word_that_a_hand_knows_a_command_by_runs_it() {
    for (word, name, now) in [
        ("explode", "Take apart (TA)", "take_apart"),
        ("pline", "Polyline (P)", "polyline"),
        // The short names they had before 2026-12-25.
        ("pl", "Polyline (P)", "polyline"),
        ("co", "Copy (C)", "copy"),
        ("edge", "Move edge (EDG)", "move_edge"),
        ("spline", "Smooth curve (SPL)", "smooth_curve"),
        ("insert", "Place block", "place_block"),
    ] {
        let mut r = ludwig("design");
        typed(&mut r, word);
        assert_eq!(r.pad.chrome().current, now, "{word}: {}", answer(&r));
        assert!(answer(&r).starts_with(name), "{word}: {}", answer(&r));
    }
    let mut r = ludwig("design");
    typed(&mut r, "erase");
    assert_eq!(answer(&r).split(':').next(), Some("Delete (E)"));
    typed(&mut r, "hide");
    assert_eq!(answer(&r).split(':').next(), Some("Hide"), "its own name before what is known for it: {}", answer(&r));
    r.cmd(r#"{"do":"cancel"}"#);
    typed(&mut r, "layoff");
    assert_eq!(answer(&r).split(':').next(), Some("Hide layer (LH)"), "{}", answer(&r));
}

/// D is Dimension and E deletes in every mode (V321): in 3D, D ran Delete solid, and E left the solids for the drawing. It is the one
/// Delete of lines and solids there too (V453).
#[test]
fn d_is_dimension_and_e_deletes_in_every_mode() {
    for mode in ["design", "3d", "sketch"] {
        for (word, name) in [
            ("d", "Dimension"),
            ("dim", "Dimension"),
            ("e", "Delete"),
            ("er", "Delete"),
            ("erase", "Delete"),
            ("del", "Delete"),
        ] {
            let mut r = ludwig(mode);
            offered(&mut r, word);
            let taken = r.pad.chrome().line.offers[0];
            assert_eq!((taken.name, taken.taken), (name, true), "{word} in {mode}");
            typed(&mut r, word);
            let stays = if mode == "3d" && name != "Delete" { "design" } else { mode };
            assert_eq!(r.pad.chrome().prefs.mode.as_deref(), Some(stays), "{word} in {mode}: {}", answer(&r));
        }
    }
}

/// What takes something away is never what a letter or two may become: its name or its short name is typed whole.
#[test]
fn a_few_letters_never_delete() {
    for mode in ["design", "3d", "sketch"] {
        for word in ["de", "dele", "ds"] {
            let mut r = ludwig(mode);
            offered(&mut r, word);
            let (offers, whole) = (r.pad.chrome().line.offers, word == "ds");
            assert!(
                offers.iter().all(|o| !o.taken || whole || !o.name.starts_with("Delete")),
                "{word} in {mode}: {offers:?}"
            );
        }
    }
}

/// Every other name of every command (V409): alone it runs the only one that it means, and of several it offers each. A command's own
/// name comes first, and one that begins with the word: `title` is Title block's before it is Text's.
#[test]
fn every_word_of_every_row_runs_its_command_or_offers_it() {
    let words: BTreeSet<&str> = table::all().flat_map(|c| c.words.split_whitespace()).collect();
    let begins = |c: &CommandSpec, word: &str| [c.id, c.name].iter().any(|n| plain(n).starts_with(&plain(word)));
    // A number is a place or a length.
    let words: Vec<&str> = words.into_iter().filter(|w| !w.starts_with(|c: char| c.is_ascii_digit())).collect();
    assert!(words.len() > 500, "{}", words.len());
    let mut lost = Vec::new();
    for mode in ["design", "3d", "sketch"] {
        for word in &words {
            let mut r = one_program(mode);
            typed(&mut r, word);
            // Orbit says nothing yet: it asks how far.
            let said = answer(&r) + &r.pad.chrome().line.asks.unwrap_or_default();
            // A name from another program comes first (V560).
            let has = |c: &CommandSpec| c.words.split(' ').any(|w| w == *word);
            let is = |c: &CommandSpec| table::known(word).is_some_and(|k| k.row == c);
            let rows = table::all().filter(|c| has(c) || is(c) || begins(c, word));
            let named: Vec<&str> = rows.map(|c| c.name).filter(|name| said.contains(name)).collect();
            // A variant too has a name of its own: Window hatch.
            if said.starts_with("No command") || (named.is_empty() && !plain(&said).starts_with(&plain(word))) {
                lost.push(format!("{word} in {mode}: {said}"));
            }
        }
    }
    assert_eq!(lost, Vec::<String>::new());
}

/// A mode is only its keys (V411): a word for a command of another mode brings them along and starts it.
#[test]
fn a_word_of_another_mode_starts_its_command_there() {
    for (mode, word, says, now) in [
        ("design", "scissors", "In Sketch now: Scissors", "sketch"),
        ("design", "snip", "In Sketch now: Scissors", "sketch"),
        ("sketch", "fillet", "In 2D now: Fillet", "design"),
        ("sketch", "soften", "In 2D now: Fillet (F)", "design"),
        ("3d", "flip", "Mirror (MI)", "3d"),
    ] {
        let mut r = one_program(mode);
        typed(&mut r, word);
        let stands = r.pad.chrome().prefs.mode;
        assert!(answer(&r).starts_with(says), "{word} in {mode}: {}", answer(&r));
        assert_eq!(stands.as_deref(), Some(now), "{word} in {mode}");
    }
}

#[test]
fn a_second_name_runs_the_one_command_that_has_it_and_asks_between_several() {
    for (mode, word, says) in [
        ("design", "distance", "Measure (ME)"),
        ("3d", "distance", "Measure (ME)"),
        ("design", "around", "Orbit (O) goes round the solids: open a 3D view for it."),
        ("design", "mirrored", "No command"),
        ("design", "flip", "Mirror (MI)"),
    ] {
        let mut r = ludwig(mode);
        typed(&mut r, word);
        assert!(answer(&r).starts_with(says), "{word} in {mode}: {}", answer(&r));
    }
    let mut r = ludwig("design");
    offered(&mut r, "outline");
    let offers = r.pad.chrome().line.offers;
    assert!(offers.iter().all(|o| !o.taken) && offers.iter().any(|o| o.name == "Boundary"), "{offers:?}");
    typed(&mut r, "outline");
    assert_eq!(
        (answer(&r).as_str(), r.pad.chrome().current),
        ("“outline” may mean: Polyline (P), Boundary (BO).", "select")
    );
    assert_eq!(r.pad.chrome().line.wrong, "outline", "it stays, to be gone on with");
}

#[test]
fn the_word_layer_says_what_can_be_done_with_layers() {
    let mut r = ludwig("design");
    typed(&mut r, "layer");
    for one in ["Layer alone (LI)", "Hide layer (LH)", "Lock layer (LK)", "Show all layers (LS)"] {
        assert!(answer(&r).contains(one), "{}", answer(&r));
    }
}

#[test]
fn a_drawing_command_typed_in_3d_starts_with_the_keys_of_2d() {
    for (word, says, tool) in [
        ("circle", "In 2D now: Circle", "circle"),
        ("L", "In 2D now: Line", "line"),
        ("rect", "In 2D now: Rectangle (REC)", "rectangle"),
    ] {
        let mut r = ludwig("3d");
        typed(&mut r, word);
        let now = r.pad.chrome();
        assert_eq!((answer(&r).as_str(), now.prefs.mode.as_deref(), now.current), (says, Some("design"), tool));
    }
    let mut r = ludwig("3d");
    let all = |r: &Rig| r.pad.book().sheets.iter().map(|s| s.live().count()).sum::<usize>();
    let before = all(&r);
    ["line", "0,0", "3000,0", ""].iter().for_each(|text| typed(&mut r, text));
    assert_eq!((all(&r), r.pad.chrome().in_space), (before + 1, true), "and is drawn by what is typed next, in 3D");
    let mut r = ludwig("3d");
    typed(&mut r, "circel");
    assert_eq!(
        (r.pad.chrome().prefs.mode.as_deref(), answer(&r).starts_with("No command")),
        (Some("3d"), true),
        "a slip goes nowhere"
    );
}

/// A drawing's tool that has nothing begun gives way to the keys of 3D, and is there again with those of 2D.
#[test]
fn in_3d_the_line_names_no_tool_of_the_drawing() {
    let mut r = ludwig("design");
    typed(&mut r, "line");
    r.in_3d();
    let now = r.pad.chrome();
    assert_eq!((now.line.command, now.talk.wants.as_ref()), (None, ""));
    r.in_2d();
    assert_eq!(r.pad.chrome().line.command, Some("Line"));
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

/// With the line shut a digit set the opacity while Extrude said "Type its depth", and Enter left it without a word (2026-12-27).
#[test]
fn a_number_typed_with_the_line_shut_is_for_the_command_that_waits() {
    let mut r = ludwig("design");
    r.cmd(r#"{"do":"line","open":false}"#);
    let digit = |r: &Rig| r.pad.chrome().keys.iter().any(|k| k.chord == "4");
    let line = |r: &Rig| r.pad.chrome().line;
    r.cmd(r#"{"do":"cancel"}"#);
    assert!(digit(&r) && !line(&r).lends, "at rest a digit is the opacity's");
    r.cmd(r#"{"do":"run","id":"rectangle"}"#);
    assert!(!digit(&r) && line(&r).lends && !line(&r).open);
    r.cmd(r#"{"do":"line","open":true,"lent":true}"#);
    assert!(line(&r).open && !line(&r).lends);
    let had = r.drawn().len();
    typed(&mut r, "0,0");
    typed(&mut r, "@4000,3000");
    assert_eq!(r.drawn().len(), had + 1, "{}", answer(&r));
    assert!(line(&r).open, "the next one is typed too");
    r.cmd(r#"{"do":"cancel"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    assert!(!line(&r).open, "it goes with the command");
    r.cmd(r#"{"do":"run","id":"rectangle"}"#);
    assert!(!line(&r).open, "and is not kept");
    // The pencil's digits stay the opacity's.
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    r.cmd(r#"{"do":"pick","tool":"pen"}"#);
    assert!(digit(&r) && !line(&r).lends);
}

/// Its key is there in every mode (V273). Sketch is drawn in by hand: there it is opened for itself.
#[test]
fn it_is_closed_at_first_and_sketch_opens_its_own() {
    let mut r = framed();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.in_2d();
    assert!(!r.pad.chrome().line.open);
    r.cmd(r#"{"do":"line","open":true}"#);
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    assert!(!r.pad.chrome().line.open);
    assert!(r.pad.chrome().keys.iter().any(|k| k.chord.len() == 1), "so its keys work at once");
    r.cmd(r#"{"do":"line","open":true}"#);
    assert!(r.pad.chrome().line.open);
    r.in_2d();
    r.cmd(r#"{"do":"line","open":false}"#);
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    // Kept for the next visit, and nothing is written for who never used it.
    let prefs = ludwig_book::json::to_string(&r.pad.chrome().prefs);
    let mut again = framed();
    assert!(!ludwig_book::json::to_string(&again.pad.chrome().prefs).contains("\"line\":{"));
    again.cmd(&format!(r#"{{"do":"prefs","prefs":{prefs}}}"#));
    assert!(again.pad.chrome().line.open, "in Sketch it is as it was left there");
}

/// What only the page can do, such as saving, it is asked for once.
#[test]
fn the_page_is_asked_for_what_only_it_can_do() {
    let mut r = ludwig("design");
    typed(&mut r, "save");
    let first = r.pad.chrome().line.ask.unwrap();
    assert_eq!(first.1, s::SAVE.id);
    typed(&mut r, "save");
    assert!(r.pad.chrome().line.ask.unwrap().0 > first.0);
    let mut r = ludwig("3d");
    typed(&mut r, "zoom in");
    assert_eq!(r.pad.chrome().line.ask.unwrap().1, s::ZOOM_IN.id, "3D's own zoom");
}

#[test]
fn a_drawing_tool_of_the_solid_rail_stays_in_the_view() {
    for id in [
        "extrude",
        "revolve",
        "sweep",
        "stair",
        "split",
        "group",
        "ungroup",
        "make_block",
        "place_block",
        "take_apart",
        "restore",
    ] {
        let mut r = ludwig("3d");
        let c = r.pad.chrome();
        assert_eq!(c.groups.iter().flat_map(|g| &g.entries).filter(|e| e.id == id).count(), 1, "{id}");
        r.cmd(&format!(r#"{{"do":"pick","tool":"{id}"}}"#));
        let stays = |r: &Rig| {
            let c = r.pad.chrome();
            assert_eq!((c.prefs.mode.as_deref(), c.in_space), (Some("3d"), true), "{id}");
        };
        stays(&r);
        let mut r = ludwig("3d");
        typed(&mut r, table::find(id).unwrap().name);
        stays(&r);
    }
}

/// `new figure` typed as it is said made a sheet: the space ran `new` (V393).
#[test]
fn a_space_goes_on_with_a_name_of_two_words_and_ends_a_whole_one() {
    let mut r = ludwig("design");
    for (text, goes_on) in
        [("new", true), ("title", true), ("move", false), ("box", false), ("l", false), ("500", false)]
    {
        r.cmd(&format!(r#"{{"do":"typing","text":"{text}"}}"#));
        assert_eq!(r.pad.chrome().line.goes_on, goes_on, "{text:?}");
    }
    let sheets = r.pad.chrome().sheets.len();
    typed(&mut r, "new drawing");
    assert_eq!(r.pad.chrome().sheets.len(), sheets + 1);
    assert!(answer(&r).starts_with("New drawing"), "{}", answer(&r));
}

/// A first word that is a command itself has run by the space: the second one makes it the longer one.
#[test]
fn the_second_word_of_a_name_takes_the_longer_command() {
    let mut r = ludwig("design");
    typed(&mut r, "move");
    typed(&mut r, "edge");
    assert_eq!(r.pad.chrome().current, "move_edge", "{}", answer(&r));
}

/// Every command typed key by key with its spaces is the one of that name, whatever keys are there: `level mark` ran Level, which
/// a hand has no use for, and `delete solid` Delete (V440).
#[test]
fn every_name_with_a_space_in_it_is_typed_as_it_is_said() {
    let mut wrong = Vec::new();
    let mut tried = 0;
    for mode in ["design", "3d"] {
        for (_, e) in tools().into_iter().filter(|(_, e)| e.name.contains(' ')) {
            tried += 1;
            let [spaced, joined] = [true, false].map(|spaces| {
                let mut r = ludwig(mode);
                if spaces {
                    keyed(&mut r, e.name)
                } else {
                    typed(&mut r, &e.name.replace(' ', ""))
                }
                (r.pad.chrome().current, r.pad.chrome().tool)
            });
            // Here its words are commands themselves: Circle, then the Hatch of Design, which 3D has too, and not Sketch's Circle hatch.
            let is_one = |w: &str| tools().iter().any(|(m, e)| m.id() != "sketch" && e.name.eq_ignore_ascii_case(w));
            let two = e.name.split(' ').all(is_one);
            // Delete takes lines and solids alike, and its space has run it.
            let two = two || e.name == "Delete solid";
            if spaced != joined && !two {
                wrong.push(format!("{mode} `{}`: {spaced:?}, not {joined:?}", e.name));
            }
        }
    }
    assert!(tried > 40, "{tried}");
    assert!(wrong.is_empty(), "{} of {tried}\n{}", wrong.len(), wrong.join("\n"));
}

/// V322: what was typed lately stands before the others that begin so, also after a visit; what Enter takes stays as it was.
#[test]
fn the_offers_learn_from_what_is_typed() {
    let mut r = ludwig("design");
    let first = offered(&mut r, "c");
    let (enter, late) = (first[0], "Chamfer");
    assert_ne!(first[1], late);
    typed(&mut r, late);
    r.cmd(r#"{"do":"cancel"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    let now = offered(&mut r, "c");
    assert_eq!((now[0], now[1]), (enter, late), "{first:?} became {now:?}");
    let kept = json::to_string(&r.pad.chrome().prefs);
    let mut next = ludwig("design");
    next.pad.command(Command::Prefs { prefs: Box::new(json::from_str(&kept).unwrap()) }).unwrap();
    next.cmd(r#"{"do":"mode","mode":"design"}"#);
    assert_eq!(offered(&mut next, "c")[1], late, "the next visit knows it");
}

/// A number asked for by its name says the value that an empty Enter keeps (2.2).
#[test]
fn a_question_says_the_value_it_keeps() {
    let mut r = ludwig("design");
    typed(&mut r, "fillet");
    typed(&mut r, "radius 250");
    typed(&mut r, "radius");
    assert_eq!(r.pad.chrome().line.takes, "Radius 250: Enter keeps it");
    typed(&mut r, "");
    assert_eq!(answer(&r), "Radius 250");
}
