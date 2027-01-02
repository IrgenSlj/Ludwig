//! The names that hands bring from other programs (V560): each starts one command, in the way it is known for, in 2D and in 3D.

use crate::rig::Rig;
use crate::rig::framed::framed;
use crate::rig::line::{answer, talk, typed};
use ludwig_ops::table::known::{APART, KNOWN};
use ludwig_ops::table::{all, known};
use std::collections::BTreeSet;

/// What a typed word came to: the command in hand, what was said, and what the page was asked for.
fn came(mode: &str, word: &str) -> (String, String, Option<&'static str>) {
    let mut r = framed();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(&format!(r#"{{"do":"in_view","space":{}}}"#, mode == "3d"));
    r.cmd(&format!(r#"{{"do":"mode","mode":"{mode}"}}"#));
    r.cmd(r#"{"do":"line","open":true}"#);
    typed(&mut r, word);
    let chrome = r.pad.chrome();
    // Orbit says nothing yet: it asks how far.
    let said = answer(&r) + &chrome.line.asks.unwrap_or_default();
    (chrome.current.to_string(), said, chrome.line.ask.map(|(_, id)| id))
}

#[test]
fn every_name_from_another_program_starts_its_command_in_2d_and_in_3d() {
    let mut wrong = Vec::new();
    for known in KNOWN {
        for word in known.names.split(' ') {
            for mode in ["design", "3d"] {
                let (current, said, asked) = came(mode, word);
                let ours = said.trim_start_matches("In 2D now: ").trim_start_matches("In 3D now: ");
                let right = current == known.row.id || asked == Some(known.row.id) || ours.starts_with(known.row.name);
                if !right {
                    wrong.push(format!("{word} in {mode}, for {}: {current}, {said}", known.row.id));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Typed with something selected, and typed first, so that the command asks for it.
#[test]
fn a_name_known_for_one_way_of_a_command_starts_it_so() {
    let ways: Vec<_> = KNOWN.iter().filter(|k| !k.then.is_empty()).collect();
    for known in &ways {
        for first in [true, false] {
            let select = |r: &mut Rig, now: bool| {
                if now {
                    r.cmd(r#"{"do":"run","id":"select_all"}"#);
                }
            };
            let (mut by_name, mut by_hand) = (framed(), framed());
            let word = known.names.split(' ').next().unwrap();
            select(&mut by_name, first);
            typed(&mut by_name, word);
            if !first {
                if !known.row.needs.selection {
                    continue;
                }
                select(&mut by_name, true);
                typed(&mut by_name, "");
            }
            select(&mut by_hand, true);
            typed(&mut by_hand, known.row.name);
            let plain = talk(&by_hand);
            typed(&mut by_hand, known.then);
            assert_eq!(by_name.pad.chrome().current, known.row.id, "{word}, selected first: {first}");
            assert_eq!(talk(&by_name).settings, talk(&by_hand).settings, "{word}, selected first: {first}");
            if ["ring", "angle"].contains(&known.then) {
                assert_ne!(talk(&by_hand).settings, plain.settings, "{word}: {} is another way", known.then);
            }
        }
    }
    assert!(ways.len() > 4);
}

/// The four names for how far it is between two places are one command in one way (V625).
#[test]
fn di_me_measure_and_distance_are_the_same() {
    for picked in [false, true] {
        let of = |word: &str| {
            let mut r = framed();
            r.cmd(r#"{"do":"line","open":true}"#);
            if picked {
                r.cmd(r#"{"do":"run","id":"select_all"}"#);
            }
            typed(&mut r, word);
            (r.pad.chrome().current.to_string(), talk(&r))
        };
        let first = of("di");
        assert_eq!(first.0, "measure");
        for word in ["me", "measure", "distance", "dist", "DI"] {
            assert_eq!(of(word), first, "{word}, something selected: {picked}");
        }
    }
}

#[test]
fn no_name_is_known_twice_or_is_a_command_of_ours() {
    let ours: BTreeSet<String> = all()
        .flat_map(|row| [row.alias.to_lowercase(), row.id.replace('_', ""), row.name.to_lowercase().replace(' ', "")])
        .collect();
    let mut seen = BTreeSet::new();
    for word in KNOWN.iter().flat_map(|k| k.names.split(' ')) {
        assert!(seen.insert(word), "{word} stands twice");
        assert!(!ours.contains(word), "{word} is a command's own name already");
        assert_eq!(known(&word.to_uppercase()).map(|k| k.row.id), known(word).map(|k| k.row.id));
    }
    for (word, why) in APART {
        assert!(known(word).is_none() && !why.is_empty(), "{word}");
    }
}
