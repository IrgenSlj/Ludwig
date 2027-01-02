//! Every command from the command line with numbers and Enter alone (V398): what has sizes is made of them at 0,0, what
//! takes no number says so, and each step says what it wants.

use crate::rig::line::{answer, ludwig_with, said, talk, tools, typed};
use crate::typed_places::{drawn, kept, ready};
use ludwig_book::frame::Frame;
use ludwig_book::model::{Body, How};
use ludwig_ops::modes::Mode;
use ludwig_sketchbook::tool::talk::Val;

/// Each command and way that begins with a size, and the sizes that make one of it.
const SIZED: [(&str, usize, &[&str]); 16] = [
    ("line", 0, &["3000"]),
    ("polyline", 0, &["3000", ""]),
    ("rectangle", 0, &["3000", "2000"]),
    ("rectangle", 1, &["3000", "2000"]),
    ("circle", 0, &["500"]),
    ("circle", 1, &["500"]),
    ("ellipse", 0, &["500", "200"]),
    ("ellipse", 1, &["500", "200"]),
    ("polygon", 0, &["6", "500"]),
    ("spiral", 0, &["3", "500", "2000"]),
    ("box", 0, &["3000", "2000", "900"]),
    ("cylinder", 0, &["500", "900"]),
    ("cone", 0, &["500", "900"]),
    ("sphere", 0, &["500"]),
    ("ring", 0, &["500", "50"]),
    ("helix", 0, &["500", "900"]),
];

/// How many there are is asked before the place, and the rest after it.
fn counts(tool: &str) -> usize {
    usize::from(["polygon", "spiral"].contains(&tool))
}

#[test]
fn sizes_and_enter_alone_make_it_at_nought() {
    for (tool, way, sizes) in SIZED {
        let solid = ["box", "cylinder", "cone", "sphere", "ring", "helix"].contains(&tool);
        for mode in [Mode::Design, Mode::Solid].into_iter().take(1 + usize::from(solid)) {
            let mut placed = sizes.to_vec();
            placed.insert(counts(tool), "0,0");
            let whole = kept(&made(mode, tool, way, &placed));
            assert_ne!(whole, kept(&ready(mode, tool, way)), "{tool} {way} makes nothing");
            assert_eq!(kept(&made(mode, tool, way, sizes)), whole, "{tool} {way} {sizes:?}");
            let joined = sizes.join(" ");
            if !sizes.contains(&"") {
                assert_eq!(kept(&made(mode, tool, way, &[&joined])), whole, "{tool} {way} {joined}");
            }
        }
    }
}

fn made(mode: Mode, tool: &str, way: usize, texts: &[&str]) -> crate::rig::Rig {
    let mut r = ready(mode, tool, way);
    texts.iter().for_each(|text| typed(&mut r, text));
    r
}

/// Every command that begins with a size is in the list above, so a new one is typed too.
#[test]
fn every_command_that_begins_with_a_size_is_typed() {
    for (mode, e) in tools() {
        let mut r = ludwig_with(mode, e.id);
        let says = r.pad.chrome().line.takes;
        let sized = SIZED.iter().any(|(tool, ..)| *tool == e.id);
        typed(&mut r, "7");
        typed(&mut r, "120");
        let begun =
            talk(&r).wants != talk(&ludwig_with(mode, e.id)).wants || kept(&r) != kept(&ludwig_with(mode, e.id));
        // Extrude keeps the depth for the outline, and a drawing is moved up by its height.
        if begun && !["extrude", "move_drawing", "floor_plan"].contains(&e.id) {
            assert!(sized, "{} takes a size first: “{says}”", e.id);
        }
    }
}

/// The first place is taken however it is typed: a nought alone is 0,0 in every command, but where a size, a turn or a height
/// can be nought (V426).
#[test]
fn a_nought_alone_is_the_first_place() {
    // What each of these asks for may be nought, and is set to it.
    const MAY_BE: [&str; 12] = [
        "spiral",
        "extend",
        "fillet",
        "chamfer",
        "place_block",
        "floor_plan",
        "revolve",
        "shell",
        "rim",
        "sweep",
        "move_drawing",
        "site",
    ];
    // These want an outline first or a corner first, and say so.
    const OWN: [&str; 2] = ["extrude", "grid"];
    let mut taken = 0;
    for (mode, e) in tools().into_iter().flat_map(|(mode, e)| [(mode, e), (Mode::Solid, e)]) {
        if talk(&ludwig_with(mode, e.id)).wants.is_empty() || MAY_BE.contains(&e.id) || OWN.contains(&e.id) {
            continue;
        }
        let [mut short, mut whole] = [ludwig_with(mode, e.id), ludwig_with(mode, e.id)];
        let answers = [said(&mut short, "0"), said(&mut whole, "0,0")];
        assert_eq!(answers[0], answers[1], "{} in {mode:?}", e.id);
        assert_eq!(talk(&short), talk(&whole), "{} in {mode:?}", e.id);
        assert_eq!(kept(&short), kept(&whole), "{} in {mode:?}", e.id);
        taken += usize::from(answers[0].is_empty());
    }
    assert!(taken > 60, "most commands go on from there: {taken}");
}

/// No number is swallowed: it makes something, takes the command a step on, is what is set now, or is refused in words that
/// name the command.
#[test]
fn every_number_is_answered() {
    for (mode, e) in tools() {
        for before in [&[][..], &["0,0"], &["0,0", "700,300"]] {
            let mut r = ludwig_with(mode, e.id);
            if talk(&r).wants.is_empty() {
                continue;
            }
            before.iter().for_each(|text| typed(&mut r, text));
            let (wants, book) = (talk(&r).wants, kept(&r));
            let Some(name) = r.pad.chrome().line.command.filter(|_| !wants.is_empty()) else { continue };
            // The first of two numbers waits for the second.
            let answered = said(&mut r, "120");
            let half = r.pad.chrome().line.takes == "The second number";
            // A chain goes on in the same words, and draws what it has so far.
            let chain = ["polyline", "smooth_curve"].contains(&e.id);
            let went_on = half || chain || kept(&r) != book || talk(&r).wants != wants;
            assert!(went_on || !answered.is_empty(), "{} after {before:?} says nothing to 120", e.id);
            let set = talk(&r).settings.iter().any(|s| match &s.value {
                Val::Number(_) => answered.starts_with(&*s.name),
                _ => false,
            });
            assert!(answered.is_empty() || set || answered.starts_with(name), "{} after {before:?}: {answered}", e.id);
        }
    }
}

/// The words are of the step in hand: a place that is taken changes them, so the next step is never a guess.
#[test]
fn a_place_taken_changes_the_words() {
    let mut silent = std::collections::BTreeSet::new();
    for (mode, e) in tools().into_iter().flat_map(|(mode, e)| [(mode, e), (Mode::Solid, e)]) {
        let mut r = ludwig_with(mode, e.id);
        let (wants, book) = (talk(&r).wants, kept(&r));
        if wants.is_empty() {
            continue;
        }
        let refused = said(&mut r, "900,1700");
        let begun = refused.is_empty() && kept(&r) == book && r.pad.chrome().line.command.is_some();
        if begun && talk(&r).wants == wants {
            silent.insert(format!("{} in {mode:?}: {wants}", e.id));
        }
    }
    assert!(silent.is_empty(), "they say the same after their first place: {silent:#?}");
}

/// A count that the command cannot make is refused when it is typed, not after all the places are picked.
#[test]
fn a_count_beyond_the_command_is_refused_at_once() {
    for (tool, name) in [("spiral", ""), ("helix", "turns ")] {
        let mut r = ready(Mode::Design, tool, 0);
        assert_eq!(said(&mut r, &format!("{name}3000")), "Turns cannot be 3000.", "{tool}");
        assert_eq!(said(&mut r, &format!("{name}5")), "Turns 5", "{tool}");
    }
}

/// A way of working that brings settings of its own is answered by its name, not by what stands in its place now.
#[test]
fn a_way_is_answered_by_its_name() {
    for (mode, e) in tools() {
        let ways = talk(&ludwig_with(mode, e.id)).settings.into_iter().find_map(|s| match s.value {
            Val::Way(_, ways) => Some(ways),
            _ => None,
        });
        for way in ways.into_iter().flatten() {
            let mut r = ludwig_with(mode, e.id);
            assert_eq!(said(&mut r, way), *way, "{}", e.id);
        }
    }
}

/// The spacing of a row is one number, that of columns and rows two.
#[test]
fn an_array_takes_its_spacing_typed() {
    let row = |texts: &[&str]| {
        let r = made(Mode::Design, "array", 0, texts);
        assert_eq!(answer(&r), "", "{texts:?}");
        drawn(&r)
    };
    assert_eq!(row(&["3", "2", "0,0", "700", "400"]), row(&["3", "2", "0,0", "@700,400"]));
    assert_eq!(row(&["3", "1", "0,0", "700"]), row(&["3", "1", "0,0", "@700,0"]));
    assert_eq!(row(&["1", "3", "0,0", "700"]), row(&["1", "3", "0,0", "@0,700"]));
}

/// What one types to work on a thing: a place inside it, or a corner, says the outline as well as a place on its line does.
#[test]
fn a_place_inside_an_outline_or_at_its_corner_takes_it() {
    for (tool, way) in [("extrude", 0), ("loft", 0), ("sweep", 0), ("revolve", 0), ("bar", 1)] {
        for at in ["21500,21000", "20000,20000", "21500,20000"] {
            let mut r = made(Mode::Design, "rectangle", 0, &["20000,20000", "3000", "2000", ""]);
            typed(&mut r, tool);
            (0..way).for_each(|_| r.cmd(r#"{"do":"cycle"}"#));
            let asked = talk(&r).wants;
            assert_eq!(said(&mut r, at), "", "{tool} {at}");
            assert_ne!(talk(&r).wants, asked, "{tool} {at}");
        }
    }
    let mut r = made(Mode::Design, "rectangle", 0, &["20000,20000", "3000", "2000", ""]);
    for text in ["rec 21000,20500 500 500", "", "extrude", "21200,20700", "900"] {
        typed(&mut r, text);
    }
    let of = &r.pad.book().parts.last().unwrap().def;
    assert_eq!(
        Some(&of.outline.0),
        r.pad.book().sheet(&of.of).unwrap().live().last().map(|i| &i.meta.id),
        "the inner one"
    );
}

#[test]
fn move_takes_what_a_typed_place_lies_in_and_all_takes_everything() {
    for mode in [Mode::Design, Mode::Solid] {
        for pick in ["21500,21000", "all"] {
            let mut r = made(mode, "box", 0, &["20000,20000", "3000", "2000", "900", ""]);
            let foot = |r: &crate::rig::Rig| {
                let part = &r.pad.book().parts.last().unwrap().def;
                let item = r.pad.book().sheet(&part.of).unwrap().item(&part.outline).unwrap();
                let Body::Path(outline) = &item.body else { panic!("no path") };
                let Frame::Plane { origin, .. } = part.places[0].frame else { panic!("no plane") };
                origin.x + item.place.apply(outline.path.start()).x
            };
            let before = foot(&r);
            for text in ["move", pick, "", "0,0", "5000,0"] {
                typed(&mut r, text);
            }
            assert_eq!(foot(&r), before + 5000.0, "{mode:?} {pick}: {}", answer(&r));
        }
    }
}

/// Where each corner of the one new solid lies, lowest first.
fn stands(r: &crate::rig::Rig) -> (f64, f64) {
    let part = r.pad.book().parts.iter().rfind(|p| !p.meta.deleted).expect("a part");
    let (Frame::Plane { origin, .. }, How::Depth(depth)) = (part.def.places[0].frame, &part.def.how) else {
        panic!("not raised: {:?}", part.def)
    };
    (origin.z, *depth)
}

#[test]
fn a_third_number_is_how_high_a_place_is() {
    for mode in [Mode::Design, Mode::Solid] {
        let mut r = ready(mode, "box", 0);
        typed(&mut r, "20000,20000,900 1200 400 1300");
        assert_eq!(stands(&r), (900.0, 1300.0), "{mode:?}: {}", answer(&r));
        let mut r = ready(mode, "box", 0);
        typed(&mut r, "20000,20000 1200 400 -200");
        assert_eq!(stands(&r), (-200.0, 200.0), "{mode:?}: a height below zero goes down: {}", answer(&r));

        let mut r = ready(mode, "bar", 0);
        typed(&mut r, "radius 50");
        let parts = |r: &crate::rig::Rig| r.pad.book().parts.len();
        let before = parts(&r);
        typed(&mut r, "20000,20000,0 20000,20000,2700");
        assert_eq!(parts(&r), before + 1, "{mode:?}: a bar that stands: {}", answer(&r));
        typed(&mut r, "20000,20000,2700 @3000,0");
        assert_eq!(parts(&r), before + 2, "{mode:?}: one that lies up there: {}", answer(&r));
    }
}

#[test]
fn a_solid_moves_up_between_two_typed_places() {
    for (from, to, high) in [
        ("0,0", "0,0,500", 500.0),
        ("0,0,500", "0,0", -500.0),
        ("0,0,500", "@1000,0", 0.0),
        ("0,0,500", "@0,0,250", 250.0),
        ("0,0,500", "1000", 0.0),
    ] {
        let mut r = ready(Mode::Solid, "box", 0);
        typed(&mut r, "20000,20000 1200 400 1300");
        typed(&mut r, "");
        for text in ["move", "20100,20100", "", from, to] {
            typed(&mut r, text);
        }
        assert_eq!(stands(&r), (high, 1300.0), "{from} to {to}: {}", answer(&r));
    }
}

#[test]
fn a_word_that_is_not_understood_stops_what_follows() {
    let mut r = ready(Mode::Design, "line", 0);
    let before = kept(&r);
    assert!(said(&mut r, "0,0,900 3000,0,300").contains("two numbers, such as 0,0"), "{}", answer(&r));
    assert_eq!(kept(&r), before, "a line is level");
    let mut r = ready(Mode::Design, "box", 0);
    let before = kept(&r);
    assert!(said(&mut r, "20000,20q 1200 400 1300").contains("20000,20q"), "{}", answer(&r));
    assert_eq!(kept(&r), before, "no box at 0,0 instead");
}

/// What was refused was not done, so what follows would go on from the place before it: it waits, with the word that was refused, to be
/// mended. What was typed before it stands.
#[test]
fn a_word_that_is_refused_stops_what_follows() {
    let far = "90000000000,0";
    for (mode, tool, words, left, why) in [
        (Mode::Design, "polyline", "0,0 3000,0,300 3000,3000", "3000,0,300 3000,3000", "two numbers, such as 0,0"),
        (Mode::Solid, "polyline", "0,0,900 3000,0,300 3000,3000", "3000,0,300 3000,3000", "is level: it lies at 900"),
        (Mode::Design, "spiral", "3000 500 2000", "3000 500 2000", "Turns cannot be 3000."),
        (Mode::Design, "spiral", "turns 3000 500 2000", "3000 500 2000", "Turns cannot be 3000."),
        (Mode::Design, "polygon", "-5 500", "-5 500", "a whole number from 3 up"),
        (
            Mode::Design,
            "polyline",
            &format!("0,0 {far} 3000,0"),
            &format!("{far} 3000,0"),
            "further off than a drawing reaches",
        ),
        (Mode::Design, "rectangle", "<30 3000 2000", "<30 3000 2000", "An angle alone"),
        (Mode::Design, "polyline", "0,0 polar 7 3000,0", "polar 7 3000,0", "The angle steps are"),
        (Mode::Design, "offset", "500 90000,90000 100,100", "90000,90000 100,100", "no exact line is near enough"),
    ] {
        let (mut r, mut upto) = (ready(mode, tool, 0), ready(mode, tool, 0));
        let said = said(&mut r, words);
        assert!(said.contains(why), "{tool}: {words}: {said}");
        let line = r.pad.chrome().line;
        assert_eq!(line.wrong, left, "{tool}: {words}");
        let before = words.strip_suffix(left).unwrap().trim();
        before.split_whitespace().for_each(|word| typed(&mut upto, word));
        assert_eq!(kept(&r), kept(&upto), "{tool}: {words}: what follows is undone");
        assert_eq!(line.takes, upto.pad.chrome().line.takes, "{tool}: {words}: it waits where it was");
    }
}

/// What a word did may be said too, and is no refusal: what follows is done.
#[test]
fn what_is_only_said_stops_nothing() {
    let mut r = ready(Mode::Design, "line", 0);
    let before = kept(&r);
    said(&mut r, "ortho on osnap off 0,0 3000,0");
    assert_ne!(kept(&r), before, "{}", answer(&r));
    assert_eq!(r.pad.chrome().line.wrong, "");
}

/// A wall and, on the same outline, the slab under it; and the door that is to go out of the wall.
fn wall_over_slab(mode: Mode) -> crate::rig::Rig {
    let mut r = ready(mode, "box", 0);
    for text in ["20000,20000 6000 4000 2700", "20000,20000 6000 4000 -200", "22000,19900 900 400 2100", ""] {
        typed(&mut r, text);
    }
    r
}

#[test]
fn a_place_with_its_height_says_which_of_two_solids() {
    let less = |r: &crate::rig::Rig| {
        let parts = r.pad.book().parts.iter().filter(|p| !p.def.with.is_empty());
        parts.map(|p| p.def.name.clone()).collect::<Vec<_>>()
    };
    for mode in [Mode::Design, Mode::Solid] {
        for (from, name) in [("20000,22000,1000", "Box 2"), ("20000,22000,-100", "Box 3")] {
            let mut r = wall_over_slab(mode);
            for text in ["subtract", from] {
                typed(&mut r, text);
            }
            assert!(talk(&r).wants.contains(&format!("out of {name},")), "{mode:?} {from}: {}", talk(&r).wants);
            typed(&mut r, "22450,19900,0");
            assert_eq!(less(&r), [name], "{mode:?} {from}: {}", answer(&r));
        }
    }
}

#[test]
fn the_windows_and_the_ways_of_zoom_are_words() {
    for mode in [Mode::Design, Mode::Solid] {
        for (text, id) in [("layers", "layers"), ("export", "export"), ("save", "save")] {
            let mut r = ready(mode, "box", 0);
            typed(&mut r, "");
            typed(&mut r, text);
            assert_eq!(r.pad.chrome().line.ask.map(|a| a.1), Some(id), "{mode:?} {text}: {}", answer(&r));
        }
        let mut r = ready(mode, "box", 0);
        typed(&mut r, "");
        typed(&mut r, "zoom");
        assert_eq!(said(&mut r, "fit"), "Zoom fit", "{mode:?}");
    }
}
