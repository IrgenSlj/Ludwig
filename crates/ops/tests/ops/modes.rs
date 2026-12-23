//! The modes' own rules: groups that resolve to rows of the table, each row once in a mode, one key per group id,
//! and the programs' modes (PLAN "Modes, first version").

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
        // Select takes what lies on the drawing, so it comes first wherever the drawing is in sight.
        assert_eq!(p.group_of(&shared::SELECT).is_some(), p.on_drawing(), "{}", m.id());
        assert!(!p.on_drawing() || std::ptr::eq(p.groups[0], &modes::SELECT), "{}: select comes first", m.id());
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

#[test]
fn a_row_names_its_modes() {
    let of = |r| modes::modes(r).collect::<Vec<_>>();
    assert_eq!(of(&shared::SELECT), [Mode::Sketch, Mode::Design, Mode::Art]);
    assert_eq!(of(&shared::HATCH), [Mode::Sketch, Mode::Design]);
    assert_eq!(of(&pad::HEAD), [Mode::Sketch]);
    assert_eq!(of(&pad::PENCIL), [Mode::Sketch, Mode::Art]);
    assert_eq!(of(&ludwig::CIRCLE), [Mode::Design, Mode::Art]);
    assert_eq!(of(&ludwig::TRIM), [Mode::Design]);
    // Picked on the drawing, which 3D does not show (W1).
    assert_eq!(of(&ludwig::EXTRUDE), [Mode::Design]);
    assert_eq!(of(&ludwig::MOVE_EDGE), [Mode::Design]);
    assert_eq!(of(&ludwig::SECTION), [Mode::Design]);
    assert_eq!(of(&shared::UNDO), [], "undo is in every mode, on no group key");
}

/// ART begins with what is there (A1, V134): the media and the eraser as Sketch has them, exact shapes, and what guides a line.
#[test]
fn art_has_the_media_the_shapes_and_the_guides() {
    let art = Mode::Art.profile();
    let ids: Vec<_> = art.groups.iter().map(|g| g.id).collect();
    assert_eq!(ids, ["select", "draw", "shapes", "collage", "print", "light", "type", "guides", "erase"]);
    assert_eq!((Mode::Art.id(), Mode::Art.name()), ("art", "Art"));
    let group = |r| art.group_of(r).map(|g| g.id);
    for r in [&pad::PENCIL, &pad::PEN, &pad::MARKER, &pad::FREE] {
        assert_eq!(group(r), Some("draw"), "{}", r.id);
    }
    for r in [&shared::LINE, &ludwig::RECTANGLE, &ludwig::CIRCLE, &ludwig::SMOOTH_CURVE] {
        assert_eq!(group(r), Some("shapes"), "{}", r.id);
    }
    assert_eq!(group(&ludwig::CONSTRUCTION_LINE), Some("guides"));
    assert_eq!(group(&shared::DIMENSION), None, "measuring is the other modes'");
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
    for r in [&shared::DELETE, &shared::GROUP, &shared::SELECT, &pad::CYCLE, &pad::LARGER, &pad::OPACITY] {
        assert!(two.runs(r) && !three.runs(r), "{}", r.id);
    }
    assert!(!two.runs(&pad::ERASER), "a row of another mode");
}

#[test]
fn programs_offer_their_modes() {
    assert_eq!(Program::of("pad").unwrap().modes, [Mode::Sketch, Mode::Design, Mode::Art]);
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
