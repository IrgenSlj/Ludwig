//! The modes' own rules: groups that resolve to rows of the table, each row once in a mode, one key per group id,
//! and the programs' modes (PLAN "Modes, first version").

use ludwig_ops::modes::{self, Mode, Program};
use ludwig_ops::table::{self, ludwig, pad, shared};
use std::collections::HashSet;

#[test]
fn groups_hold_rows_of_the_table_once_a_mode() {
    let mut ids = HashSet::new();
    for m in Mode::ALL {
        let p = m.profile();
        assert_eq!(p.mode, m);
        assert_eq!(Mode::of(m.id()), Some(m));
        assert!(std::ptr::eq(p.groups[0], &modes::SELECT), "{}: select comes first", m.id());
        let mut rows = HashSet::new();
        for g in p.groups {
            assert!(!g.rows.is_empty() && !g.name.is_empty(), "{}", g.id);
            // One id names one group everywhere: the shared select group, else one mode's.
            assert!(ids.insert(g.id) || std::ptr::eq(*g, &modes::SELECT), "{} twice", g.id);
            for r in g.rows {
                assert_eq!(table::find(r.id), Some(*r), "{} is not the table's", r.id);
                assert!(rows.insert(r.id), "{}: {} in two groups", m.id(), r.id);
            }
        }
    }
}

#[test]
fn a_row_names_its_modes() {
    let of = |r| modes::modes(r).collect::<Vec<_>>();
    assert_eq!(of(&shared::SELECT), Mode::ALL);
    assert_eq!(of(&shared::HATCH), [Mode::Sketch, Mode::Design]);
    assert_eq!(of(&pad::RULE), [Mode::Sketch]);
    assert_eq!(of(&ludwig::TRIM), [Mode::Design]);
    assert_eq!(of(&ludwig::EXTRUDE), [Mode::Solid]);
    assert_eq!(of(&ludwig::MOVE_EDGE), [Mode::Design, Mode::Solid]);
    assert_eq!(of(&shared::UNDO), [], "undo is in every mode, on no group key");
}

#[test]
fn programs_offer_their_modes() {
    assert_eq!(Program::of("pad").unwrap().modes, [Mode::Sketch, Mode::Design]);
    let ludwig = Program::of("ludwig").unwrap();
    assert_eq!(ludwig.modes, [Mode::Design, Mode::Solid]);
    assert_eq!(ludwig.launches.unwrap().id, "pad", "Ludwig's launch key opens the pad; it is no mode");
    assert!(Program::of("pad").unwrap().launches.is_none());
    assert_eq!((ludwig.word(Mode::Design), ludwig.word(Mode::Solid)), ("2D", "3D"), "Ludwig's Design reads 2D");
    assert_eq!(Program::of("pad").unwrap().word(Mode::Design), "Design");
    assert!(Mode::Sketch.profile().awake && Mode::Design.profile().awake);
    assert!(Mode::Solid.profile().awake, "3D is a mode of Ludwig's (L5)");
}

/// Every command the pad hosts as a tool sits in a Sketch or Design group, so a mode loses none.
#[test]
fn every_pad_tool_has_a_group() {
    use ludwig_ops::{Host, Life};
    for r in table::all().filter(|r| r.hosts.pad == Host::Built && r.life == Life::Tool) {
        let hand = [Mode::Sketch, Mode::Design];
        assert!(hand.iter().any(|m| m.profile().group_of(r).is_some()), "{} has no group", r.id);
    }
}
