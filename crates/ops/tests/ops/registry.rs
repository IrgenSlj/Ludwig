//! The table's own rules: unique ids and aliases, one command per key in each mode, pairs that resolve across
//! programs, and no row left out of its section.

use ludwig_ops::modes::Mode;
use ludwig_ops::spec::{CommandSpec, Key};
use ludwig_ops::table::{self, ludwig, pad, shared};
use std::collections::{BTreeMap, BTreeSet, HashMap};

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

/// The keys that act in a mode with the command line closed: of the rows that run there, each in the modes it names.
fn keys_in(mode: Mode) -> impl Iterator<Item = (&'static CommandSpec, &'static Key)> {
    let runs = move |c: &&CommandSpec| mode.profile().runs(c);
    table::all().filter(runs).flat_map(|c| c.keys.iter().map(move |k| (c, k))).filter(move |(_, k)| k.acts_in(mode))
}

/// A key starts one command in a mode, and Enter and Escape stay the lifecycle's own. A key that works on the line in
/// hand may share one that starts a command: it goes first while there is such a line.
#[test]
fn a_key_starts_one_command_in_a_mode() {
    for mode in Mode::ALL {
        let mut seen: HashMap<(String, bool), &str> = HashMap::new();
        for (c, k) in keys_in(mode) {
            assert!(!["Enter", "Escape", " "].contains(&k.key), "{}: {} is the lifecycle's", c.id, k.key);
            if let Some(other) = seen.insert((k.chord(), k.in_hand), c.id) {
                panic!("{}: {} starts {other} and {}", mode.id(), k.chord(), c.id);
            }
        }
    }
}

/// The owner's bindings (A14, 2026-12-16): where their row runs no other may take them over.
#[test]
fn the_owners_keys_are_kept() {
    for (chord, id) in OWNERS {
        let modes: Vec<Mode> = Mode::ALL.into_iter().filter(|m| m.profile().runs(table::find(id).unwrap())).collect();
        assert!(!modes.is_empty(), "{id} runs somewhere");
        for mode in modes {
            let at_rest = |k: &Key| k.chord() == chord && !k.in_hand;
            let rows: Vec<&str> = keys_in(mode).filter(|(_, k)| at_rest(k)).map(|(c, _)| c.id).collect();
            assert_eq!(rows, [id], "{chord} in {}", mode.id());
        }
    }
}

const OWNERS: [(&str, &str); 7] = [
    ("v", "select"),
    ("e", "eraser"),
    ("f", "full_screen"),
    ("x", "swap_colours"),
    ("c", "copy"),
    ("p", "polyline"),
    ("z", "zoom_selection"), // pressed it is at once, typed it waits for a letter (V423)
];

/// A letter means one command, typed with Enter or pressed alone: where a one-letter short name runs, that letter is its
/// key or no one's, but for the owner's.
#[test]
fn a_letter_means_the_same_typed_and_pressed() {
    for mode in [Mode::Design, Mode::Solid] {
        for (c, k) in keys_in(mode).filter(|(_, k)| !k.in_hand && !OWNERS.iter().any(|(o, _)| *o == k.chord())) {
            let typed = table::by_alias(&k.chord()).filter(|t| mode.profile().runs(t));
            assert!(typed.is_none_or(|t| t == c), "{} in {}: pressed {}, typed {typed:?}", k.key, mode.id(), c.id);
        }
    }
}

/// The tools of a working day are one letter away: every key of a mode's rail has one, but More, the last, and the solids of
/// 3D, where one tool makes them so far.
#[test]
fn every_group_of_a_mode_has_a_key() {
    for mode in Mode::ALL {
        for g in mode.profile().groups.iter().filter(|g| g.name != "More" && g.id != "make") {
            let has = |c: &CommandSpec| keys_in(mode).any(|(r, k)| r == c && !k.primary);
            assert!(g.rows.iter().any(|c| has(c)), "{}: no key starts a command of {}", mode.id(), g.name);
        }
    }
}

/// `docs/COMMANDS.md` lists the keys as the table has them: `BLESS=1` writes them again.
#[test]
fn the_documented_keys_are_the_tables() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/COMMANDS.md");
    let text = std::fs::read_to_string(path).expect("the document");
    let (start, end) = ("<!-- keys: written by the test -->\n", "<!-- keys: end -->");
    let (from, to) = (text.find(start).expect("the keys begin") + start.len(), text.find(end).expect("the keys end"));
    let list = |rows: &mut dyn Iterator<Item = &'static CommandSpec>, mode: Option<Mode>| {
        let mut keys: BTreeMap<(bool, &str, bool), String> = BTreeMap::new();
        for c in rows {
            let own: Vec<&Key> = c.keys.iter().filter(|k| !k.primary && mode.is_none_or(|m| k.acts_in(m))).collect();
            let Some(first) = own.first() else { continue };
            let labels: Vec<String> = own.iter().map(|k| format!("`{}`", k.label())).collect();
            let modes: Vec<&str> = first.modes.iter().map(|m| m.name()).collect();
            let only = if mode.is_none() && !modes.is_empty() { format!(" ({})", modes.join(", ")) } else { "".into() };
            keys.insert(
                (first.key.len() > 1, first.key, first.shift),
                format!("{} {}{only}", labels.join(" "), c.name),
            );
        }
        keys.into_values().collect::<Vec<_>>().join(" · ")
    };
    let free = |c: &&CommandSpec| ludwig_ops::modes::modes(c).next().is_none();
    let mut list_of =
        format!("| Mode | Keys |\n|---|---|\n| On every drawing | {} |\n", list(&mut table::all().filter(free), None));
    for mode in Mode::ALL {
        let shown = |c: &&CommandSpec| mode.profile().group_of(c).is_some();
        list_of += &format!("| {} | {} |\n", mode.name(), list(&mut table::all().filter(shown), Some(mode)));
    }
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(path, format!("{}{list_of}{}", &text[..from], &text[to..])).expect("written");
    } else {
        assert_eq!(&text[from..to], list_of, "run it with BLESS=1 and read the diff");
    }
}

/// `came.rs` has every row once, in the order they came: `BLESS=1` adds the new ones at its end.
#[test]
fn each_row_has_its_place_in_the_order_they_came() {
    let new: Vec<&str> = table::all().map(|c| c.id).filter(|id| !table::CAME.contains(id)).collect();
    if std::env::var_os("BLESS").is_some() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/table/came.rs");
        let text = std::fs::read_to_string(path).expect("the list");
        let kept = text.strip_suffix("];\n").expect("its end");
        let lines: String = new.iter().map(|id| format!("    \"{id}\",\n")).collect();
        std::fs::write(path, format!("{kept}{lines}];\n")).expect("written");
        return;
    }
    assert!(new.is_empty(), "{new:?}: run it with BLESS=1");
    let once: BTreeSet<_> = table::CAME.iter().collect();
    assert_eq!(once.len(), table::CAME.len(), "one is there twice");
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
