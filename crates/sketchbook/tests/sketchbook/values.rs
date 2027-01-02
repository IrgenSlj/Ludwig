//! The table of the values of a stroke, walked (V627): each tool with each value it reads. No value has a test of its own here: a new
//! row of the table is in all of them.

use crate::rig::Rig;
use ludwig_sketchbook::pad::ReadView;
use ludwig_sketchbook::tool::catalogue::ENTRIES;

fn rig(tool: &str) -> Rig {
    let mut r = Rig::new();
    if r.pad.chrome().tool != tool {
        r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
    }
    r
}

fn now(r: &Rig, id: &str) -> Option<ReadView> {
    r.pad.chrome().values.into_iter().find(|v| v.of.id == id)
}

fn types(r: &mut Rig, text: &str) -> String {
    r.cmd(&format!(r#"{{"do":"typed","text":"{text}"}}"#));
    r.pad.chrome().line.said.last().expect("an answer").text.clone()
}

/// Every tool with a value it reads, as it is at first.
fn walk() -> Vec<(&'static str, ReadView)> {
    let all: Vec<_> =
        ENTRIES.iter().flat_map(|e| rig(e.id).pad.chrome().values.into_iter().map(move |v| (e.id, v))).collect();
    assert!(all.len() > 50, "{} pairs of a tool and a value", all.len());
    all
}

#[test]
fn what_is_typed_is_what_it_is_then() {
    for (tool, v) in walk() {
        let mut r = rig(tool);
        let [low, high] = v.range;
        for n in [low, high, ((low + high) / 2.0).round()] {
            let said = types(&mut r, &format!("{} {n}", v.of.id));
            assert!(said.starts_with(v.of.name) && !said.contains(" to "), "{tool}: {said}");
            let is = now(&r, v.of.id).expect("still read").now;
            assert!((is - n).abs() <= 0.005 * n.max(1.0), "{tool}, {}: {is} for {n}", v.of.id);
        }
    }
}

#[test]
fn past_its_range_nothing_changes_and_the_range_is_said() {
    for (tool, v) in walk() {
        let mut r = rig(tool);
        for n in [v.range[1] * 2.0 + 1.0, -1.0] {
            let said = types(&mut r, &format!("{} {n}", v.of.id));
            assert!(said.contains(" to ") && said.contains(v.of.unit.sign()), "{tool}: {said}");
            assert_eq!(now(&r, v.of.id), Some(v), "{tool}");
        }
    }
}

#[test]
fn its_name_alone_asks_for_the_number() {
    for (tool, v) in walk() {
        let mut r = rig(tool);
        for word in v.of.words.iter().chain([&v.of.id]) {
            let said = types(&mut r, word);
            assert!(said.contains(v.of.about), "{tool}, {word}: {said}");
            types(&mut r, &v.range[1].to_string());
            let is = now(&r, v.of.id).expect("still read").now;
            assert!((is - v.range[1]).abs() <= 0.005 * is, "{tool}, {word}: {is}");
            types(&mut r, &format!("{} {}", v.of.id, v.range[0]));
        }
    }
}
