//! The hand's tools have one core (G5, V163): a tool lists its steps, and `drafting/src/steps.rs` picks, shows, takes numbers
//! and lets go. How far a hand reaches is said once, in `sketchbook/src/taps.rs`.

use super::facts::texts;

/// The drafting files that read the pointer themselves, each with the reason. A new one is a tool that goes its own way.
const OWN: [(&str, &str); 7] = [
    ("at_once.rs", "it picks nothing: it acts on what is selected"),
    ("lamp.rs", "a tube is drawn in one stroke"),
    ("laser.rs", "a cut is drawn in one stroke"),
    ("paper.rs", "a piece is cut out in one stroke"),
    ("press.rs", "a squeegee is pulled and a stamp is pressed"),
    ("tool.rs", "a line's points are placed as the press goes down"),
    ("work_plane.rs", "it takes a face, an edge or places of the model, and nothing of the drawing"),
];

#[test]
fn a_tool_that_picks_lists_its_steps() {
    let texts = texts("drafting");
    let with = |sign: &str| -> Vec<&str> {
        texts.iter().filter(|(_, t)| t.contains(sign)).map(|(f, _)| f.as_str()).filter(|f| *f != "steps.rs").collect()
    };
    assert_eq!(with(" Tool for "), OWN.map(|(file, _)| file));
    assert!(with("impl Steps for ").len() > 20, "how a tool lists its steps has changed");
}

#[test]
fn how_far_a_hand_reaches_is_said_once() {
    for krate in ["drafting", "sketchbook"] {
        for (file, text) in texts(krate) {
            let said = text.lines().find(|l| l.contains("const ") && (l.contains("REACH") || l.contains("APERTURE")));
            assert!(said.is_none(), "{krate}/src/{file}: {said:?} belongs in taps.rs, for every tool");
        }
    }
}
