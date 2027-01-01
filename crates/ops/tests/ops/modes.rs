//! The modes' own rules: groups that resolve to rows of the table, each row once in a mode, one key per group id,
//! and the programs' modes (docs/COMMANDS.md "Modes").

use ludwig_ops::modes::{self, Mode, Program};
use ludwig_ops::table::{self, ludwig, pad, shared};
use std::collections::{HashMap, HashSet};

#[test]
fn groups_hold_rows_of_the_table_once_a_mode() {
    let mut ids = HashMap::new();
    for m in Mode::ALL {
        let p = m.profile();
        assert_eq!(p.mode, m);
        assert_eq!(Mode::of(m.id()), Some(m));
        let mut rows = HashSet::new();
        for g in p.groups {
            assert!(!g.rows.is_empty() && !g.name.is_empty(), "{}", g.id);
            // One id names one group everywhere: two modes share the group itself, never the id of two.
            assert!(std::ptr::eq(*ids.entry(g.id).or_insert(*g), *g), "{} names two groups", g.id);
            for r in g.rows {
                assert_eq!(table::find(r.id), Some(*r), "{} is not the table's", r.id);
                assert!(rows.insert(r.id), "{}: {} in two groups", m.id(), r.id);
            }
        }
    }
}

/// Shapes stays beside Draw so each keeps its own last tool (V320, V347).
#[test]
fn the_rail_keeps_one_order() {
    for m in Mode::ALL {
        let p = m.profile();
        let names: Vec<_> = p.groups.iter().map(|g| g.name).collect();
        let mut order = vec!["Select", "Draw", "Transform", "Edit", "Tools", "Annotate", "More"];
        if m == Mode::Sketch {
            order.insert(2, "Shapes");
        }
        if m == Mode::Solid {
            order.remove(5);
        }
        assert_eq!(names, order, "{}", m.id());
        // The first tool of each is the same one everywhere; in Sketch what changes a mark most is the eraser.
        assert_eq!(p.groups[0].rows[0], &shared::SELECT, "{}", m.id());
        assert_eq!(
            p.group_of(&ludwig::MOVE).unwrap().rows[..3],
            [&ludwig::MOVE, &ludwig::COPY, &ludwig::ROTATE],
            "{}",
            m.id()
        );
        // A mode opens with a tool of a group of its own in hand; a view of solids with none.
        assert_eq!(p.draws.is_some(), p.on_drawing(), "{}", m.id());
        assert!(p.draws.is_none_or(|d| p.groups.iter().any(|g| std::ptr::eq(*g, d))), "{}", m.id());
    }
}

/// A command that Sketch and 2D share has one letter, so a hand learns it once (V273). D alone is another's in Sketch: the
/// default colours, as wherever one paints.
#[test]
fn a_shared_command_keeps_its_letter() {
    let letters = |r: &ludwig_ops::CommandSpec, m: Mode| -> Vec<_> {
        r.keys.iter().filter(|k| k.acts_in(m)).map(|k| k.chord()).collect()
    };
    let shared = Mode::ALL.iter().flat_map(|m| m.profile().groups).flat_map(|g| g.rows);
    let both = |r: &&&ludwig_ops::CommandSpec| modes::modes(r).filter(|m| *m != Mode::Solid).count() == 2;
    let shared = shared.filter(both).filter(|r| r.id != shared::DIMENSION.id);
    let mut told = 0;
    for r in shared {
        assert_eq!(letters(r, Mode::Sketch), letters(r, Mode::Design), "{}", r.id);
        told += usize::from(!r.keys.is_empty());
    }
    assert!(told > 20, "{told} have a letter");
}

#[test]
fn a_row_names_its_modes() {
    let of = |r| modes::modes(r).collect::<Vec<_>>();
    assert_eq!(of(&shared::SELECT), Mode::ALL);
    assert_eq!(of(&ludwig::MOVE), Mode::ALL);
    assert_eq!(of(&shared::HATCH), [Mode::Sketch, Mode::Design]);
    assert_eq!(of(&pad::HEAD), [Mode::Sketch]);
    assert_eq!(of(&pad::PENCIL), [Mode::Sketch]);
    assert_eq!(of(&ludwig::CIRCLE), [Mode::Sketch, Mode::Design]);
    assert_eq!(of(&ludwig::TRIM), [Mode::Sketch, Mode::Design]);
    assert_eq!(of(&ludwig::FILLET), [Mode::Design]);
    // Offered in 3D, picked on the drawing.
    assert_eq!(of(&ludwig::EXTRUDE), [Mode::Design, Mode::Solid]);
    assert_eq!(of(&ludwig::MOVE_EDGE), [Mode::Design]);
    assert_eq!(of(&ludwig::SECTION), [Mode::Design]);
    assert_eq!(of(&shared::UNDO), [], "undo is in every mode, on no group key");
}

/// Sketch has the hand and exact shapes on one sheet, and took what was Art's (V134, V272).
#[test]
fn sketch_has_the_media_the_shapes_and_the_instruments() {
    let sketch = Mode::Sketch.profile();
    let group = |r| sketch.group_of(r).map(|g| g.id);
    for r in [&pad::PENCIL, &pad::PEN, &pad::MARKER, &pad::FREE] {
        assert_eq!(group(r), Some("draw"), "{}", r.id);
    }
    for r in [&shared::LINE, &ludwig::RECTANGLE, &ludwig::CIRCLE, &ludwig::SMOOTH_CURVE] {
        assert_eq!(group(r), Some("shapes"), "{}", r.id);
    }
    assert_eq!((group(&pad::RULE), group(&shared::DIMENSION)), (Some("instruments"), Some("notes")));
    for r in [&ludwig::CUT_PAPER, &ludwig::NEON] {
        assert_eq!(group(r), Some("craft"), "{}", r.id);
    }
    assert_eq!(Mode::of("art"), Some(Mode::Sketch), "what was left in Art opens in Sketch");
    assert_eq!(Mode::of("paint"), None);
}

/// 3D has the whole window (W1): what acts on the drawing, or on the tool in hand there, does not run unseen.
#[test]
fn three_d_runs_only_what_works_without_the_drawing() {
    let (three, two) = (Mode::Solid.profile(), Mode::Design.profile());
    for r in [&shared::UNDO, &shared::REDO, &shared::SAVE, &shared::OPEN, &shared::FULL_SCREEN, &shared::PRESENT] {
        assert!(three.runs(r) && two.runs(r), "{}", r.id);
    }
    for r in [&shared::ZOOM_IN, &shared::ZOOM_OUT, &shared::ZOOM_FIT] {
        assert!(three.runs(r) && two.runs(r), "{}", r.id);
    }
    // Select puts down what runs there; a press picks a part with any tool.
    assert!(three.runs(&shared::SELECT));
    assert!(three.runs(&shared::GROUP), "what is drawn can be picked there");
    assert!(three.runs(&shared::DELETE), "and deleted there (V453)");
    for r in [&pad::CYCLE, &pad::LARGER, &pad::OPACITY] {
        assert!(two.runs(r) && !three.runs(r), "{}", r.id);
    }
    assert!(!two.runs(&pad::ERASER), "a row of another mode");
}

#[test]
fn programs_offer_their_modes() {
    assert_eq!(Program::of("pad").unwrap().modes, [Mode::Sketch, Mode::Design]);
    let ludwig = Program::of("ludwig").unwrap();
    assert_eq!(ludwig.modes, Mode::ALL, "Ludwig sketches too (V267)");
    assert_eq!((ludwig.word(Mode::Design), ludwig.word(Mode::Solid)), ("2D", "3D"), "Ludwig's Design reads 2D");
    assert_eq!(Program::of("pad").unwrap().word(Mode::Design), "Design");
    assert!(Mode::ALL.iter().all(|m| m.profile().awake));
}

/// Every tool of the pad's sits in a Sketch or Design group, so a mode loses none.
#[test]
fn every_pad_tool_has_a_group() {
    use ludwig_ops::Life;
    for r in table::shared::ROWS.iter().chain(table::pad::ROWS).filter(|r| r.life == Life::Tool) {
        let hand = [Mode::Sketch, Mode::Design];
        assert!(hand.iter().any(|m| m.profile().group_of(r).is_some()), "{} has no group", r.id);
    }
}
