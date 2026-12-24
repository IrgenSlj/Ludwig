//! What the tool in hand says (V150, T2): what it wants, and what can be set of it by Tab, by a number and by a typed
//! word, all with one result. The command's own call is the measure: a field that no option stands for has its reason
//! written here.

use crate::rig::Rig;
use crate::rig::framed::{commit, framed, sid};
use ludwig_book::about::{About, Role};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_book::model::{Definition, How, ItemId, PartId};
use ludwig_drafting::ARGUMENTS;
use ludwig_ops::Life;
use ludwig_ops::modes::Mode;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::pad::Prefs;
use ludwig_sketchbook::tool::catalogue::Entry;
use ludwig_sketchbook::tool::talk::{Setting, Talk, Unit, Val};
use ludwig_sketchbook::{Point2, Point3};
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
    ("stretch", &["corners", "base", "target"]),
    ("boundary", &["at"]),
    ("area", &["at"]),
    ("move", &["items", "base", "target"]),
    ("copy", &["items", "base", "target"]),
    ("rotate", &["items", "base", "degrees"]),
    ("mirror", &["items", "base", "target"]),
    ("scale", &["items", "base", "factor"]),
    ("align", &["items", "points", "onto"]),
    ("array", &["items"]),
    ("hatch", &["at"]),
    ("text", &["start", "item"]),
    ("place_view", &["middle", "within", "view"]),
    ("part_list", &["at"]),
    ("make_block", &["items", "base"]),
    ("place_block", &["at"]),
    ("take_apart", &["item"]),
    ("named_value", &["across", "moves"]),
    ("section", &["from", "to"]),
    ("elevation", &["from", "to"]),
    ("extrude", &["outline"]),
    ("revolve", &["outline", "axis"]),
    ("union", &["part", "with"]),
    ("subtract", &["part", "with"]),
    ("intersect", &["part", "with"]),
    // The half where the part was picked keeps its name.
    ("split", &["part", "by_line", "keep"]),
    ("shell", &["part"]),
    ("rim", &["part"]),
];

/// What the hand sets another way, and which.
const ELSEWHERE: &[(&str, &[&str], &str)] = &[
    ("trim", &["boundaries"], "it is cut at whatever crosses it"),
    ("extend", &["boundaries"], "it runs on to whatever it meets"),
    ("cut_paper", &["paper"], "the value key beside the tools"),
    ("screen_print", &["colour"], "the value key beside the tools"),
    ("neon", &["glow"], "the value key beside the tools"),
    ("leds", &["glow"], "the value key beside the tools"),
    ("hatch", &["material"], "the value key beside the tools"),
    ("typewriter", &["text", "height", "middle"], "typed on the sheet; the size key; it stands where the click is"),
    ("text", &["text", "height", "middle"], "typed on the sheet; the size key; it stands where the click is"),
    ("dimension", &["text"], "typed on the sheet"),
    ("leader", &["text"], "typed on the sheet"),
    ("level_mark", &["text"], "typed on the sheet"),
    ("section", &["name"], "it is a sheet, renamed in the list of sheets"),
    ("elevation", &["name"], "it is a sheet, renamed in the list of sheets"),
    ("make_block", &["name"], "it is a sheet, renamed in the list of sheets"),
    ("part_list", &["remove"], "the settings of its sheet"),
    ("place_block", &["type", "values"], "the fields beside a copy that is picked"),
    ("place_block", &["size", "mirrored"], "Scale and Mirror change a copy as they do a line"),
    ("named_value", &["name", "least", "most", "rename", "remove"], "the settings of the block's sheet"),
    ("extrude", &["holes"], "each closed line in the outline is one"),
    ("revolve", &["holes"], "each closed line in the outline is one"),
    ("edit_paper", &["format", "landscape", "scale"], "the settings of the sheet"),
];

/// What only a program can say today: the hand has no way to it yet (PLAN X9).
const MISSING: &[(&str, &[&str])] = &[
    ("extrude", &["name", "origins"]),
    ("revolve", &["name", "origins"]),
    ("split", &["name"]),
    ("union", &["remove"]),
    ("subtract", &["remove"]),
    ("intersect", &["remove"]),
    ("laser", &["engraving"]),
];

/// Ludwig with a part, a block and two figures, the line open, in a mode and on a sheet that has what its tools need.
fn ludwig(mode: Mode) -> Rig {
    let mut r = framed();
    let def = Definition {
        name: "Frame".into(),
        of: sid("frame"),
        outline: ItemId("outline".into()),
        holes: vec![],
        how: How::Depth(90.0),
        places: vec![Frame::plan(Point3::default())],
        with: vec![],
        finish: Default::default(),
        halves: vec![],
        about: About { role: Some(Role::Door), ..About::default() },
    };
    commit(&mut r, vec![Edit::AddPart { id: PartId("frame".into()), def }]);
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    let line = json::parse(r#"{"refs":[[0,0],[300,0]]}"#).unwrap();
    let made = r.pad.call("line", &line, vec![]).unwrap();
    let (base, id) = (made.base, made.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
    let items: Vec<String> = r.drawn().iter().map(|i| format!("\"{}\"", i.meta.id)).collect();
    let block = json::parse(&format!(r#"{{"items":[{}],"base":[0,0],"name":"Sash"}}"#, items.join(","))).unwrap();
    let made = r.pad.call("make_block", &block, vec![]).unwrap();
    let (base, id) = (made.base, made.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
    let program = if matches!(mode, Mode::Sketch | Mode::Art) { "pad" } else { "ludwig" };
    r.cmd(&format!(r#"{{"do":"program","program":"{program}"}}"#));
    r.cmd(&format!(r#"{{"do":"mode","mode":"{}"}}"#, mode.id()));
    r.cmd(r#"{"do":"line","open":true,"everywhere":true}"#);
    r
}

fn typed(r: &mut Rig, text: &str) {
    r.cmd(&format!(r#"{{"do":"typed","text":"{text}"}}"#));
}

fn answer(r: &Rig) -> String {
    let said = r.pad.chrome().line.unwrap().said;
    said.last().filter(|s| !s.typed).map(|s| s.text.clone()).unwrap_or_default()
}

fn talk(r: &Rig) -> Talk {
    r.pad.chrome().talk
}

fn start(r: &mut Rig, tool: &str) {
    r.cmd(r#"{"do":"cancel"}"#);
    if tool == "make_block" || ["move", "copy", "rotate", "mirror", "scale", "align", "array"].contains(&tool) {
        r.cmd(r#"{"do":"pick","tool":"select"}"#);
        r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
        r.pick(Point2::new(150.0, 0.0));
    }
    r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
}

/// Tools of the free hand: the key says it all.
const PLAIN: [&str; 12] = [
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
];

/// Done as soon as it starts, on what is selected.
const AT_ONCE: &str = "join";

/// The commands of every mode that take a tool in hand, each once in the first mode that has it.
fn tools() -> Vec<(Mode, &'static Entry)> {
    let mut seen = BTreeSet::new();
    let mut found = Vec::new();
    for mode in [Mode::Design, Mode::Solid, Mode::Art] {
        let r = ludwig(mode);
        found.extend(
            r.pad
                .catalogue()
                .of(mode)
                .filter(|e| e.make().is_some() && e.cmd.life != Life::Instant && e.id != AT_ONCE && seen.insert(e.id))
                .map(|e| (mode, e)),
        );
    }
    found
}

/// The ways of the tool in hand; one where it has none.
fn ways(talk: &Talk) -> usize {
    let of = |s: &Setting| match &s.value {
        Val::Is(_) | Val::Now(_) => Some(2),
        Val::Way(_, ways) => Some(ways.len()),
        Val::Of(_, names) => Some(names.len()),
        Val::Number(_) | Val::Does => None,
    };
    let found: Vec<usize> = talk.settings.iter().filter_map(of).collect();
    assert!(found.len() < 2, "Tab turns one thing: {talk:?}");
    found.first().copied().unwrap_or(1)
}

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
    let rows: BTreeMap<&str, &[&str]> = ARGUMENTS.rows.iter().copied().collect();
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
        let others = PICKED.iter().copied().chain(elsewhere).chain(MISSING.iter().copied());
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
                assert_eq!(talk.find(s.name), Some((i, None)), "{} {}", e.id, s.name);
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
                Val::Is(_) | Val::Now(_) => Some(s.name.to_owned()),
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
    let other = if n.unit == Unit::Count { 5.0 } else { 37.5 };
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
                typed(&mut r, s.name);
                assert_eq!(r.pad.chrome().line.unwrap().asks, Some(s.name), "{}", e.id);
                typed(&mut r, "");
                assert_eq!((r.pad.chrome().line.unwrap().asks, now(&r)), (None, Some(other)), "{}", e.id);
                typed(&mut r, s.name);
                typed(&mut r, "8");
                assert_eq!((r.pad.chrome().line.unwrap().asks, now(&r)), (None, Some(8.0)), "{}", e.id);
            }
            r.cmd(r#"{"do":"cycle"}"#);
        }
    }
}

/// What is kept of a tool's settings: not what the pointer says, nor one of the book's own things.
fn kept(talk: &Talk) -> Vec<(&'static str, String)> {
    let of = |s: &Setting| match &s.value {
        Val::Is(on) => Some(on.to_string()),
        Val::Way(on, ways) => Some(ways[*on].to_owned()),
        Val::Number(n) if !n.pointer => Some(format!("{:?}", n.now)),
        _ => None,
    };
    talk.settings.iter().filter_map(|s| Some((s.name, of(s)?))).collect()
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

fn said(r: &mut Rig, text: &str) -> String {
    typed(r, text);
    answer(r)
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

fn ludwig_with(mode: Mode, tool: &str) -> Rig {
    let mut r = ludwig(mode);
    start(&mut r, tool);
    r
}

#[test]
fn a_line_in_progress_closes_by_its_letter_and_a_circle_starts_by_the_same_one_after() {
    let mut r = ludwig_with(Mode::Design, "polyline");
    assert_eq!(said(&mut r, "c"), "Circle", "nothing to close yet");
    start(&mut r, "polyline");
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
    assert_eq!(said(&mut r, "1:20"), "Lengths and places cannot be typed here yet.", "a radius is no scale");
    assert_eq!(number(&r, "Radius"), Some(10.0));
}

#[test]
fn what_is_asked_is_let_go_by_escape_and_by_another_command() {
    let mut r = ludwig_with(Mode::Design, "fillet");
    let asks = |r: &Rig| r.pad.chrome().line.unwrap().asks;
    typed(&mut r, "radius");
    assert_eq!(asks(&r), Some("Radius"));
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
    assert_eq!(number(&r, "Setback"), Some(10.0), "each command has its own");
    start(&mut r, "fillet");
    assert_eq!(number(&r, "Radius"), Some(25.0));
}
