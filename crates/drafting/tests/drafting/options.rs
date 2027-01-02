//! What the tool in hand says (V150, T2): what it wants, and what can be set of it by Tab, by a number and by a typed
//! word, all with one result. The command's own call is the measure: a field that no option stands for has its reason
//! written here.

use crate::rig::Rig;
use crate::rig::line::{answer, keyed, ludwig, ludwig_with, not_a_place, said, start, talk, tools, typed, ways};
use ludwig_book::json;
use ludwig_drafting::ARGUMENTS;
use ludwig_ops::modes::Mode;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::pad::Prefs;
use ludwig_sketchbook::tool::talk::{Setting, Talk, Unit, Val};
use std::collections::{BTreeMap, BTreeSet};

/// The hand gives these by picking or drawing, or by what is selected.
const PICKED: &[(&str, &[&str])] = &[
    ("line", &["refs"]),
    ("polyline", &["refs"]),
    ("construction_line", &["from", "to", "degrees"]),
    ("smooth_curve", &["refs", "closed"]),
    ("trim", &["pick"]),
    ("extend", &["pick"]),
    ("break", &["item", "at"]),
    ("equal_parts", &["item"]),
    ("combine", &["items"]),
    ("cut_paper", &["refs", "at"]),
    ("scissors", &["refs", "closed", "item"]),
    ("screen_print", &["refs", "at"]),
    // A second tap takes the beam off, or puts the light out.
    ("laser", &["item", "refs", "closed", "at", "off"]),
    ("neon", &["refs", "closed", "item", "off"]),
    ("leds", &["refs", "closed", "item", "off"]),
    ("typewriter", &["start"]),
    ("fillet", &["picks"]),
    ("chamfer", &["picks"]),
    ("offset", &["item", "at", "side"]),
    // A pick through a placed view is of the figure it shows.
    ("move_edge", &["view"]),
    ("dimension", &["view", "a", "b", "c", "line", "along"]),
    ("leader", &["view", "a", "at"]),
    ("level_mark", &["view", "a", "at"]),
    ("stretch", &["corners", "base", "target", "parts", "place", "positions"]),
    ("boundary", &["at"]),
    ("area", &["at"]),
    ("measure", &["refs", "positions", "items", "part", "place"]),
    ("move", &["place", "items", "base", "target"]),
    ("copy", &["place", "items", "base", "target"]),
    ("rotate", &["place", "items", "base", "degrees", "axis_points"]),
    ("mirror", &["items", "parts", "place", "base", "target"]),
    ("scale", &["items", "parts", "place", "base"]),
    ("align", &["items", "parts", "place", "points", "onto"]),
    ("array", &["items", "place"]),
    // The solid picked in 3D, where it stands.
    ("delete_solid", &["place"]),
    ("grid", &["grid", "corner", "grid_line", "stands", "remove"]),
    ("hatch", &["at"]),
    ("text", &["start", "item"]),
    ("place_view", &["middle", "within", "view"]),
    ("part_list", &["at"]),
    ("make_block", &["items", "base"]),
    ("place_block", &["at"]),
    ("recipe", &["at"]),
    ("keep_recipe", &["items", "parts", "base"]),
    ("take_apart", &["item", "grid"]),
    ("restore", &["items"]),
    ("named_value", &["across", "moves"]),
    ("section", &["from", "to"]),
    ("elevation", &["from", "to"]),
    ("extrude", &["outline"]),
    ("revolve", &["outline", "axis"]),
    ("types", &["base", "target", "level"]),
    ("bar", &["lines"]),
    ("work_plane", &["normal", "positions", "frame"]),
    ("move_drawing", &["normal", "positions", "frame"]),
    ("sweep", &["outline", "item"]),
    ("loft", &["outline"]),
    ("roof", &["outline"]),
    ("site", &["outline"]),
    ("panel", &["xyz"]),
    ("spiral", &["center", "from", "to", "radius"]),
    ("stair", &["from", "to"]),
    ("box", &["corners", "level"]),
    ("cylinder", &["center", "level"]),
    ("cone", &["center", "level"]),
    ("sphere", &["center", "level"]),
    ("ring", &["center", "level"]),
    ("helix", &["center", "level"]),
    ("union", &["part", "with"]),
    ("subtract", &["part", "with"]),
    ("intersect", &["part", "with"]),
    // The half where the part was picked keeps its name.
    ("split", &["part", "by_line", "refs", "keep"]),
    ("shell", &["part"]),
    ("rim", &["part"]),
    ("delete_solid", &["part"]),
    ("match", &["like", "items"]),
];

/// What the hand sets another way, and which.
const ELSEWHERE: &[(&str, &[&str], &str)] = &[
    ("grid", &["row"], "the way the pointer lies from the last crossing"),
    ("grid", &["held", "rename", "after"], "the properties window, each line in a row of its own"),
    ("grid", &["run_past", "run_clear", "in_order"], "its own window, under Look"),
    ("grid", &["binds"], "the properties window"),
    ("restore", &["grid"], "a deleted one has nothing left to pick"),
    ("trim", &["boundaries"], "it is cut at whatever crosses it"),
    ("extend", &["boundaries"], "it runs on to whatever it meets"),
    ("cut_paper", &["paper"], "the value key beside the tools"),
    ("screen_print", &["colour"], "the value key beside the tools"),
    ("grid", &["weight", "dash", "colour"], "the value keys beside the tools"),
    ("neon", &["glow"], "the value key beside the tools"),
    ("leds", &["glow"], "the value key beside the tools"),
    ("hatch", &["material"], "the value key beside the tools"),
    ("hatch", &["gap"], "a gap too small to see at the zoom of the screen is closed"),
    ("boundary", &["gap"], "a gap too small to see at the zoom of the screen is closed"),
    ("area", &["gap"], "a gap too small to see at the zoom of the screen is closed"),
    ("typewriter", &["text", "height", "middle"], "typed on the sheet; the size key; it stands where the click is"),
    ("text", &["text", "height", "middle"], "typed on the sheet; the size key; it stands where the click is"),
    ("dimension", &["text"], "typed on the sheet"),
    ("leader", &["text"], "typed on the sheet"),
    ("level_mark", &["text"], "typed on the sheet"),
    ("section", &["name"], "it is a sheet, renamed in the list of sheets"),
    ("elevation", &["name"], "it is a sheet, renamed in the list of sheets"),
    ("floor_plan", &["name"], "it is a sheet, renamed in the list of sheets"),
    ("make_block", &["name"], "it is a sheet, renamed in the list of sheets"),
    ("keep_recipe", &["name", "text", "varies", "rename", "remove"], "the list of recipes"),
    ("keep_recipe", &["steps"], "they are written from what is picked"),
    ("recipe", &["use", "take"], "the fields beside what it made, while that is picked"),
    ("place_view", &["titled"], "the list of layers, while the view is selected"),
    ("part_list", &["remove"], "the settings of its sheet"),
    ("extrude", &["name"], "the fields beside a part that is picked"),
    ("revolve", &["name"], "the fields beside a part that is picked"),
    ("revolve", &["pitch"], "Each turn, a third number once it has a rise"),
    ("split", &["name"], "the fields beside a part that is picked"),
    ("work_plane", &["name"], "it is a sheet, renamed in the list of sheets"),
    ("bar", &["name"], "the fields beside a part that is picked"),
    ("bar", &["holes"], "each closed line in the outline is one"),
    ("bar", &["up"], "the outline is drawn turned"),
    ("sweep", &["name"], "the fields beside a part that is picked"),
    ("sweep", &["holes"], "each closed line in the outline is one"),
    ("sweep", &["part"], "the one solid that the picked outline has"),
    ("sweep", &["origins", "shifts"], "Array lets a solid stand again"),
    ("sweep", &["at"], "Rise; aside, a path beside the first"),
    ("loft", &["name"], "the fields beside a part that is picked"),
    ("loft", &["holes"], "each closed line in the outline is one"),
    ("loft", &["part"], "the one solid that the picked outline has"),
    ("loft", &["origins", "shifts"], "Array lets a solid stand again"),
    ("roof", &["name"], "the fields beside a part that is picked"),
    ("site", &["name", "layer"], "the fields beside a part that is picked"),
    ("site", &["part"], "the one ground that the picked outline has"),
    ("roof", &["holes"], "each closed line in the outline is one"),
    ("roof", &["part"], "the one solid that the picked outline has"),
    ("roof", &["origins", "shifts"], "Array lets a solid stand again"),
    ("panel", &["name"], "the fields beside a part that is picked"),
    ("stair", &["name"], "the fields beside a part that is picked"),
    ("box", &["name"], "the fields beside a part that is picked"),
    ("cylinder", &["name", "part"], "the fields beside a part that is picked"),
    ("cone", &["name", "part"], "the fields beside a part that is picked"),
    ("sphere", &["name", "part"], "the fields beside a part that is picked"),
    ("ring", &["name", "part"], "the fields beside a part that is picked"),
    ("helix", &["name", "part"], "the fields beside a part that is picked"),
    ("move_drawing", &["level"], "a number typed in its way Z"),
    ("stair", &["levels"], "from the figure's own plane to the next level over it"),
    ("extrude", &["part"], "the one solid that the picked outline has"),
    ("revolve", &["part"], "the one solid that the picked outline has"),
    ("dimension", &["item"], "by hand a dimension is deleted and drawn anew; a press on its number is planned (LC1)"),
    ("hatch", &["item"], "Match look gives a hatch the material of another"),
    ("extrude", &["origins", "shifts"], "Array lets a solid stand again"),
    ("rectangle", &["item", "wide", "long"], "the fields beside a rectangle that is picked"),
    ("circle", &["item"], "the fields beside a circle that is picked"),
    ("polygon", &["item"], "its edges and corners are moved"),
    ("ellipse", &["item"], "Scale gives it another size"),
    ("polyline", &["item"], "its edges and corners are moved"),
    ("box", &["part", "wide", "long"], "the fields beside a part that is picked"),
    ("extrude", &["layer"], "the fields beside a part that is picked"),
    ("revolve", &["layer"], "the fields beside a part that is picked"),
    ("sweep", &["layer"], "the fields beside a part that is picked"),
    ("loft", &["layer"], "the fields beside a part that is picked"),
    ("roof", &["layer"], "the fields beside a part that is picked"),
    ("polyline", &["arc_ends"], "Arc draws it, and Combine joins it"),
    ("revolve", &["origins", "shifts"], "Array lets a solid stand again"),
    ("array", &["part"], "two more ways of it, where the outline of a solid is selected"),
    ("array", &["crossings"], "a fifth way of it, where the building has a grid too"),
    ("match", &["parts"], "the same in 3D, where a solid is picked"),
    ("move", &["rise"], "the way up between two places in 3D, or a third number of a place"),
    ("copy", &["rise"], "the way up between two places in 3D, or a third number of a place"),
    ("move", &["parts"], "a second way of it, where the outline of a solid is selected; or a solid picked in 3D"),
    ("copy", &["parts"], "a second way of it, where the outline of a solid is selected; or a solid picked in 3D"),
    ("rotate", &["parts"], "a second way of it, where the outline of a solid is selected; or a solid picked in 3D"),
    ("scale", &["alone"], "C, once one place of a solid is picked in 3D"),
    ("stretch", &["alone"], "C, once one place of a solid is picked in 3D"),
    ("delete_solid", &["parts"], "a solid a pick"),
    ("delete_solid", &["places"], "a place a pick"),
    ("laser", &["engraving"], "the size key"),
    ("union", &["apart"], "the same part picked again"),
    ("subtract", &["apart"], "the same part picked again"),
    ("intersect", &["apart"], "the same part picked again"),
    ("place_block", &["type", "values"], "the fields beside a copy that is picked"),
    ("place_block", &["size", "mirrored"], "Scale and Mirror change a copy as they do a line"),
    ("named_value", &["name", "least", "most", "rename", "remove"], "the settings of the block's sheet"),
    ("extrude", &["holes"], "each closed line in the outline is one"),
    ("revolve", &["holes"], "each closed line in the outline is one"),
    ("edit_paper", &["format", "landscape", "scale"], "the settings of the sheet"),
];

/// Tools of the free hand: the key says it all.
const PLAIN: [&str; 28] = [
    "free",
    "pan",
    "select",
    "pencil",
    "pen",
    "ink",
    "brush",
    "marker",
    "eraser",
    "circle_eraser",
    "window_eraser",
    "compass",
    "chalk",
    "pastel",
    "charcoal",
    "ink_wash",
    "coffee",
    "watercolour",
    "spray",
    "oil",
    "acrylic",
    "knife",
    "hair",
    "bristle",
    "tape",
    "stencil",
    "circle_hatch",
    "window_hatch",
];

#[test]
fn every_command_in_hand_says_what_it_wants() {
    let silent: Vec<&str> = tools()
        .into_iter()
        .filter(|(mode, e)| {
            let mut r = ludwig(*mode);
            start(&mut r, e.id);
            assert_eq!(r.pad.chrome().tool, e.id, "{mode:?}");
            talk(&r).wants.is_empty()
        })
        .map(|(_, e)| e.id)
        .collect();
    assert_eq!(silent, PLAIN);
}

#[test]
fn each_field_of_a_call_is_an_option_of_the_hand_or_has_its_reason() {
    let names = |fields: &[(&'static str, &str)]| fields.iter().map(|(name, _)| *name).collect::<Vec<_>>();
    let rows: BTreeMap<&str, Vec<&str>> = ARGUMENTS.rows.iter().map(|r| (r.id, names(r.fields))).collect();
    let mut options: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (mode, e) in tools() {
        let mut r = ludwig(mode);
        start(&mut r, e.id);
        if e.id == "polyline" {
            for at in [(300.0, 100.0), (400.0, 100.0), (400.0, 200.0)] {
                r.pick(Point2::new(at.0, at.1));
            }
        }
        for _ in 0..ways(&talk(&r)) {
            let fields = talk(&r).settings.into_iter().flat_map(|s| s.fields.iter().copied());
            options.entry(e.cmd.id).or_default().extend(fields);
            r.cmd(r#"{"do":"cycle"}"#);
        }
    }
    let mut wrong = Vec::new();
    // A row with no tool, such as a layer's, has panels of its own.
    for (row, by_hand) in &options {
        let Some(fields) = rows.get(row) else {
            wrong.extend((!by_hand.is_empty()).then(|| format!("{row} has no call")));
            continue;
        };
        let elsewhere = ELSEWHERE.iter().map(|(row, fields, _)| (*row, *fields));
        let others = PICKED.iter().copied().chain(elsewhere);
        let others = others.filter(|(of, _)| of == row).flat_map(|(_, fields)| fields.iter().copied());
        let reached: Vec<&str> = by_hand.iter().copied().chain(others).collect();
        for field in fields.iter() {
            let ways = reached.iter().filter(|f| *f == field).count();
            if ways != 1 {
                wrong.push(format!("{row}.{field} is there {ways} times"));
            }
        }
        wrong.extend(reached.iter().filter(|f| !fields.contains(f)).map(|f| format!("{row} has no field {f}")));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn each_word_means_one_thing_and_its_letters_find_it() {
    for (mode, e) in tools() {
        let mut r = ludwig(mode);
        start(&mut r, e.id);
        for _ in 0..ways(&talk(&r)) {
            let talk = talk(&r);
            for (i, s) in talk.settings.iter().enumerate() {
                assert_eq!(talk.find(&s.name), Some((i, None)), "{} {}", e.id, s.name);
                assert_eq!(talk.find(&talk.short((i, None))), Some((i, None)), "{} {}", e.id, s.name);
                let names: Vec<String> = match &s.value {
                    Val::Way(_, ways) => ways.iter().map(|w| w.to_string()).collect(),
                    Val::Of(_, names) => names.clone(),
                    _ => vec![],
                };
                for (j, name) in names.iter().enumerate() {
                    assert_eq!(talk.find(name), Some((i, Some(j))), "{} {name}", e.id);
                    let short = talk.short((i, Some(j)));
                    assert_eq!(talk.find(&short), Some((i, Some(j))), "{} {name} {short}", e.id);
                    // One of ours takes at most a word or so to tell; the book's names are the person's.
                    assert!(matches!(s.value, Val::Of(..)) || short.len() < 7, "{} {name}: {short}", e.id);
                }
            }
            r.cmd(r#"{"do":"cycle"}"#);
        }
    }
}

#[test]
fn tab_and_a_typed_word_end_in_the_same_place() {
    for (mode, e) in tools() {
        let (mut tab, mut word) = (ludwig(mode), ludwig(mode));
        start(&mut tab, e.id);
        start(&mut word, e.id);
        let first = talk(&tab);
        for _ in 0..ways(&first) {
            tab.cmd(r#"{"do":"cycle"}"#);
            let to = talk(&tab);
            let name = to.settings.iter().find_map(|s| match &s.value {
                Val::Is(_) | Val::Now(_) => Some(s.name.to_string()),
                Val::Way(on, ways) => Some(ways[*on].to_owned()),
                Val::Of(on, names) => Some(names[*on].clone()),
                Val::Number(_) | Val::Does => None,
            });
            let Some(name) = name else { continue };
            typed(&mut word, &name);
            assert_eq!(talk(&word), to, "{} {name}: {}", e.id, answer(&word));
            assert_eq!(word.pad.chrome().tool, e.id, "{name} is the tool's before it is a command's");
        }
        assert_eq!(talk(&tab), first, "{}: once round is where it began", e.id);
    }
}

/// A number the setting is not at yet, and one it cannot be.
fn numbers(s: &Setting) -> Option<(f64, Option<f64>)> {
    let Val::Number(n) = &s.value else { return None };
    let other = if n.unit == Unit::Count {
        n.least.map_or(5.0, |l| 5_f64.max(l + 2.0))
    } else {
        n.least.map_or(0.0, |l| l.max(0.0)) + 37.5
    };
    Some((other, n.least.map(|l| l - 1.0)))
}

#[test]
fn a_number_is_set_by_its_field_by_its_name_and_by_its_letters() {
    for (mode, e) in tools() {
        let mut r = ludwig(mode);
        start(&mut r, e.id);
        for way in 0..ways(&talk(&r)) {
            let at = talk(&r);
            for (i, s) in at.settings.iter().enumerate() {
                let Some((other, wrong)) = numbers(s) else { continue };
                let now = |r: &Rig| match talk(r).settings[i].value {
                    Val::Number(n) => n.now,
                    _ => panic!("{} {way}", e.id),
                };
                typed(&mut r, &format!("{}{other}", at.short((i, None))));
                assert_eq!(now(&r), Some(other), "{} {}: {}", e.id, s.name, answer(&r));
                let to = if s.name == "Scale" { "1:" } else { "" };
                assert_eq!(answer(&r), format!("{} {to}{other}", s.name));
                if let Some(wrong) = wrong {
                    typed(&mut r, &format!("{}={wrong}", s.name));
                    assert_eq!(now(&r), Some(other), "{} {}: {}", e.id, s.name, answer(&r));
                    assert!(answer(&r).contains("from"), "{}", answer(&r));
                }
                // The name alone asks; an empty answer keeps what there is, a number sets it.
                typed(&mut r, &s.name);
                assert_eq!(r.pad.chrome().line.asks, Some(s.name.clone()), "{}", e.id);
                typed(&mut r, "");
                assert_eq!((r.pad.chrome().line.asks, now(&r)), (None, Some(other)), "{}", e.id);
                typed(&mut r, &s.name);
                let third = if other > 8.0 && (other.fract() == 0.0 || other > 100.0) { other + 2.0 } else { 8.0 };
                typed(&mut r, &third.to_string());
                assert_eq!((r.pad.chrome().line.asks, now(&r)), (None, Some(third)), "{}", e.id);
            }
            r.cmd(r#"{"do":"cycle"}"#);
        }
    }
}

/// What is kept of a tool's settings: not what the pointer says, nor one of the book's own things.
fn kept(talk: &Talk) -> Vec<(String, String)> {
    let of = |s: &Setting| match &s.value {
        Val::Is(on) => Some(on.to_string()),
        Val::Way(on, ways) => Some(ways[*on].to_owned()),
        Val::Number(n) if !n.pointer && !n.in_book => Some(format!("{:?}", n.now)),
        _ => None,
    };
    talk.settings.iter().filter_map(|s| Some((s.name.to_string(), of(s)?))).collect()
}

#[test]
fn a_tool_starts_as_it_was_last_set_and_so_it_does_after_a_reload() {
    for (mode, e) in tools() {
        let mut r = ludwig(mode);
        start(&mut r, e.id);
        let first = kept(&talk(&r));
        r.cmd(r#"{"do":"cycle"}"#);
        let at = talk(&r);
        for (i, s) in at.settings.iter().enumerate() {
            if let Some((other, _)) = numbers(s) {
                typed(&mut r, &format!("{}{other}", at.short((i, None))));
            }
        }
        let set = kept(&talk(&r));
        assert!(first.is_empty() || set != first, "{}", e.id);
        start(&mut r, "select");
        start(&mut r, e.id);
        assert_eq!(kept(&talk(&r)), set, "{}", e.id);
        let prefs = json::to_string(&r.pad.chrome().prefs);
        let mut again = ludwig(mode);
        again.cmd(&format!(r#"{{"do":"prefs","prefs":{prefs}}}"#));
        assert_eq!(json::from_str::<Prefs>(&prefs).unwrap().settings, again.pad.chrome().prefs.settings);
        start(&mut again, e.id);
        assert_eq!(kept(&talk(&again)), set, "{} after a reload", e.id);
    }
}

fn number(r: &Rig, name: &str) -> Option<f64> {
    talk(r)
        .settings
        .iter()
        .find(|s| s.name == name)
        .and_then(|s| if let Val::Number(n) = s.value { n.now } else { None })
}

/// The page reads the words again only when it is told that something changed.
#[test]
fn no_pick_changes_the_words_in_silence() {
    for (mode, e) in tools() {
        for way in 0..ways(&talk(&ludwig_with(mode, e.id))) {
            let mut r = ludwig_with(mode, e.id);
            r.cmd(r#"{"do":"select","sheet":"frame"}"#);
            r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
            (0..way).for_each(|_| r.cmd(r#"{"do":"cycle"}"#));
            let mut was = talk(&r);
            for at in [(0.0, 700.0), (1200.0, 700.0), (600.0, 100.0), (600.0, 1450.0), (1090.0, 800.0)] {
                let at = r.pad.viewport().to_screen(Point2::new(at.0, at.1));
                for phase in [Some(Phase::Move), Some(Phase::Down), Some(Phase::Up), None] {
                    r.t += 700.0;
                    let told = match phase {
                        Some(phase) => r.ev(phase, at),
                        None => r.pad.tick(r.t),
                    };
                    let now = talk(&r);
                    assert!(told.chrome || now == was, "{} way {way} {phase:?}: {was:?} became {now:?}", e.id);
                    was = now;
                }
            }
        }
    }
}

#[test]
fn a_line_in_progress_closes_by_its_letter_and_copy_starts_by_the_same_one_after() {
    let mut r = ludwig_with(Mode::Design, "polyline");
    assert_eq!(said(&mut r, "c"), "Copy", "nothing to close yet");
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!(r.pad.chrome().tool, "polyline", "the line that was in hand before comes back");
    r.pick(Point2::new(1000.0, 500.0));
    assert_eq!(said(&mut r, "c"), "Close: a line closes from three points on");
    r.pick(Point2::new(2000.0, 500.0));
    r.pick(Point2::new(2000.0, 1500.0));
    assert_eq!((said(&mut r, "c"), r.pad.chrome().tool), ("Close".into(), "polyline"));
    assert_eq!(r.drawn().len(), 2, "the copy of the block, and the line, closed");
    assert_eq!(said(&mut r, "rectangle"), "Rectangle", "a word the tool does not know is a command");
}

#[test]
fn a_number_goes_where_it_is_asked_for_and_a_scale_is_typed_as_it_is_written() {
    let mut r = ludwig_with(Mode::Design, "array");
    for (text, answers) in [
        ("5", "Columns 5"),
        ("rows", ""),
        ("4", "Rows 4"),
        ("rows", ""),
        ("", "Rows 4"),
        ("ro=2.5", "Rows: a whole number from 1 up."),
        ("ring", "Ring"),
        ("8", "Places 8"),
        ("d-90", "Degrees -90"),
        ("grid", "Grid"),
    ] {
        assert_eq!(said(&mut r, text), answers, "{text}");
    }
    assert_eq!((number(&r, "Columns"), number(&r, "Rows")), (Some(5.0), Some(4.0)));
    // Each way keeps its own numbers for the next time.
    start(&mut r, "select");
    start(&mut r, "array");
    assert_eq!((number(&r, "Columns"), number(&r, "Rows")), (Some(5.0), Some(4.0)));
    r.cmd(r#"{"do":"cycle"}"#);
    assert_eq!((number(&r, "Places"), number(&r, "Degrees")), (Some(8.0), Some(-90.0)));

    let mut r = ludwig_with(Mode::Design, "place_view");
    assert_eq!((said(&mut r, "1:20"), number(&r, "Scale")), ("Scale 1:20".into(), Some(20.0)));
    assert_eq!((said(&mut r, "100"), said(&mut r, "sill")), ("Scale 1:100".into(), "sill".into()));
    let mut r = ludwig_with(Mode::Design, "fillet");
    assert_eq!(said(&mut r, "1:20"), not_a_place("1:20"), "a radius is no scale");
    assert_eq!(number(&r, "Radius"), Some(250.0));
}

#[test]
fn what_is_asked_is_let_go_by_escape_and_by_another_command() {
    let mut r = ludwig_with(Mode::Design, "fillet");
    let asks = |r: &Rig| r.pad.chrome().line.asks;
    typed(&mut r, "radius");
    assert_eq!(asks(&r).as_deref(), Some("Radius"));
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!((asks(&r), r.pad.chrome().tool), (None, "fillet"), "the first Esc leaves the tool in hand");
    typed(&mut r, "radius");
    assert_eq!((said(&mut r, "chamfer"), asks(&r)), ("Chamfer".into(), None));
}

/// The field beside the key sends its text as it is typed; what stands in it is what is kept.
#[test]
fn what_the_field_types_is_kept_and_an_empty_one_is_not() {
    let mut r = ludwig_with(Mode::Design, "fillet");
    for text in ["2", "25", ""] {
        r.cmd(&format!(r#"{{"do":"text","text":"{text}"}}"#));
    }
    assert_eq!(number(&r, "Radius"), None, "nothing while the field is empty");
    start(&mut r, "chamfer");
    assert_eq!(number(&r, "Setback"), Some(250.0), "each command has its own");
    start(&mut r, "fillet");
    assert_eq!(number(&r, "Radius"), Some(25.0));
}

/// The ways and settings of several words, typed key by key with their spaces: `opposite corners` started Panel, `centre and
/// radius` Fillet, as the space ran the first word and the next one was a command (V440).
#[test]
fn a_name_of_several_words_is_typed_with_its_spaces() {
    let mut wrong = Vec::new();
    let mut tried = 0;
    for (mode, e) in tools() {
        let mut r = ludwig(mode);
        start(&mut r, e.id);
        let first = talk(&r);
        for turn in 0..ways(&first) {
            let names = |s: &Setting| match &s.value {
                Val::Way(_, ways) => ways.iter().map(|w| w.to_string()).collect(),
                Val::Of(_, names) => names.clone(),
                Val::Does => vec![],
                _ => vec![s.name.to_string()],
            };
            let all = talk(&r).settings.iter().flat_map(names).filter(|n| n.contains(' ')).collect::<Vec<_>>();
            for name in all {
                tried += 1;
                let [spaced, joined] = [true, false].map(|spaces| {
                    let mut r = ludwig(mode);
                    start(&mut r, e.id);
                    (0..turn).for_each(|_| r.cmd(r#"{"do":"cycle"}"#));
                    if spaces {
                        keyed(&mut r, &name)
                    } else {
                        typed(&mut r, &name.replace(' ', ""))
                    }
                    (r.pad.chrome().tool, r.pad.chrome().line.asks, answer(&r), talk(&r))
                });
                if spaced != joined {
                    wrong.push(format!("{} `{name}`: {} {:?}, not {:?}", e.id, spaced.0, spaced.2, joined.2));
                }
            }
            r.cmd(r#"{"do":"cycle"}"#);
        }
    }
    assert!(tried > 50, "{tried}");
    assert!(wrong.is_empty(), "{} of {tried}\n{}", wrong.len(), wrong.join("\n"));
}
