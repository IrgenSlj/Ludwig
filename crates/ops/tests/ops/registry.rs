//! The table's own rules: unique ids and aliases, one command per key in each program, pairs that resolve across
//! programs, and no row left out of its section.

use ludwig_ops::spec::CommandSpec;
use ludwig_ops::table::{self, ludwig, pad, shared};
use std::collections::HashMap;

/// Whether the section `rows` or the shared one has `c`: the section says which program a command is for.
fn within(rows: &[&CommandSpec], c: &CommandSpec) -> bool {
    shared::ROWS.iter().chain(rows).any(|r| r.id == c.id)
}

#[test]
fn ids_are_unique_snake_case() {
    let mut seen = HashMap::new();
    for c in table::all() {
        assert!(
            c.id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') && !c.id.is_empty(),
            "{} is not snake case",
            c.id
        );
        assert!(seen.insert(c.id, ()).is_none(), "{} twice", c.id);
        assert!(!c.name.is_empty(), "{} has no name", c.id);
        assert_eq!(table::find(c.id), Some(c));
    }
}

#[test]
fn aliases_are_unique_upper_case() {
    let mut seen: HashMap<&str, &str> = HashMap::new();
    for c in table::all().filter(|c| !c.alias.is_empty()) {
        assert!(c.alias.bytes().all(|b| b.is_ascii_uppercase()), "{}: alias {}", c.id, c.alias);
        if let Some(other) = seen.insert(c.alias, c.id) {
            panic!("alias {} on {} and {}", c.alias, other, c.id);
        }
        assert_eq!(table::by_alias(&c.alias.to_ascii_lowercase()), Some(c));
    }
}

/// Every key starts one command in each program, and Enter and Escape stay the lifecycle's own.
#[test]
fn keys_are_unique_per_program() {
    for (program, rows) in [("ludwig", ludwig::ROWS), ("pad", pad::ROWS)] {
        let mut seen: HashMap<String, &str> = HashMap::new();
        for c in shared::ROWS.iter().chain(rows) {
            for k in c.keys {
                assert!(!["Enter", "Escape"].contains(&k.key), "{}: {} is the lifecycle's", c.id, k.key);
                if let Some(other) = seen.insert(k.chord(), c.id) {
                    panic!("{program}: {} starts {other} and {}", k.chord(), c.id);
                }
            }
        }
    }
}

/// The owner's bindings (BACKLOG A14, 2026-12-16): no row may take them over, and they stay where they are.
#[test]
fn the_owners_keys_are_kept() {
    for (chord, id) in [("v", "select"), ("e", "eraser"), ("f", "full_screen"), ("x", "swap_colours")] {
        let rows: Vec<&str> = table::all()
            .filter(|c| within(pad::ROWS, c) && c.keys.iter().any(|k| k.canvas && k.chord() == chord))
            .map(|c| c.id)
            .collect();
        assert_eq!(rows, [id], "the pad's {chord}");
    }
}

/// A pair joins two rows of one intent, one in each program, and both name it.
#[test]
fn pairs_resolve_across_programs() {
    for c in table::all() {
        for id in c.pair {
            let other = table::find(id).unwrap_or_else(|| panic!("{} pairs unknown {id}", c.id));
            assert_ne!(c, other);
            assert!(other.pair.contains(&c.id), "{} pairs {id}, not back", c.id);
            let only = |x: &CommandSpec| (within(ludwig::ROWS, x), within(pad::ROWS, x));
            assert!(
                matches!((only(c), only(other)), ((true, false), (false, true)) | ((false, true), (true, false))),
                "{} and {id} are not one in each program",
                c.id
            );
        }
    }
}

/// A row that is written and not listed is in no key, menu or answer: every static of a section stands in its list.
#[test]
fn every_row_written_is_listed() {
    let sections = [
        (include_str!("../../src/table/shared.rs"), shared::ROWS),
        (include_str!("../../src/table/ludwig.rs"), ludwig::ROWS),
        (include_str!("../../src/table/pad.rs"), pad::ROWS),
    ];
    for (source, rows) in sections {
        let (written, listed) = source.split_once("pub static ROWS").expect("a section ends in its list");
        let written: Vec<&str> =
            written.lines().filter_map(|l| l.strip_prefix("pub static ")?.split_once(": C ").map(|(n, _)| n)).collect();
        assert_eq!(written.len(), rows.len(), "rows written, and listed");
        for name in written {
            assert!(listed.contains(&format!("&{name},")), "{name} is not in ROWS");
        }
    }
}
