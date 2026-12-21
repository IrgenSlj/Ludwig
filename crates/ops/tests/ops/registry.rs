//! The table's own rules: unique ids and aliases, one command per key in each program, pairs that resolve across
//! programs, sections that say who hosts them.

use ludwig_ops::spec::{CommandSpec, Host};
use ludwig_ops::table::{self, ludwig, pad, shared};
use std::collections::HashMap;

fn hosted(h: Host) -> bool {
    h != Host::No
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
    for (program, host) in [("ludwig", 0), ("pad", 1)] {
        let mut seen: HashMap<String, &str> = HashMap::new();
        for c in table::all() {
            let h = if host == 0 { c.hosts.ludwig } else { c.hosts.pad };
            if !hosted(h) {
                continue;
            }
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
            .filter(|c| hosted(c.hosts.pad) && c.keys.iter().any(|k| k.canvas && k.chord() == chord))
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
            let only = |x: &CommandSpec| (hosted(x.hosts.ludwig), hosted(x.hosts.pad));
            assert!(
                matches!((only(c), only(other)), ((true, false), (false, true)) | ((false, true), (true, false))),
                "{} and {id} are not one in each program",
                c.id
            );
        }
    }
}

#[test]
fn sections_say_who_hosts() {
    for c in shared::ROWS {
        assert!(hosted(c.hosts.ludwig) && hosted(c.hosts.pad), "{} is shared", c.id);
        assert!(c.pair.is_empty(), "{} is one command in both programs, not a pair", c.id);
    }
    for c in ludwig::ROWS {
        assert!(hosted(c.hosts.ludwig) && c.hosts.pad == Host::No, "{} is Ludwig's", c.id);
    }
    for c in pad::ROWS {
        assert!(hosted(c.hosts.pad) && c.hosts.ludwig == Host::No, "{} is the pad's", c.id);
    }
}
