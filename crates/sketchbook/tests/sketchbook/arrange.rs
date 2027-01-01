//! Select and arrange, notes, the sheet stack and fill candidates, replayed through the pad.

use crate::rig::Rig;
use ludwig_book::model::{Body, Item, NOTE_LINE, Place, Sticky};
use ludwig_sketchbook::gesture::Mods;
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::taps::Pointer;

fn live(r: &Rig) -> Vec<Item> {
    r.pad.book().sheet(r.pad.active_sheet()).unwrap().live().cloned().collect()
}

fn two_crossing_strokes() -> Rig {
    let mut r = Rig::new();
    r.drag((100.0, 200.0), (300.0, 200.0));
    r.drag((200.0, 100.0), (200.0, 300.0));
    r.settle();
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r
}

#[test]
fn a_tap_selects_and_a_drag_moves_in_one_step() {
    let mut r = two_crossing_strokes();
    r.click(120.0, 200.0);
    assert_eq!(r.pad.chrome().status.selected, 1);
    r.drag((120.0, 200.0), (170.0, 250.0));
    let ppu = r.pad.chrome().px_per_unit;
    let moved = &live(&r)[0];
    let t = moved.place.t;
    assert!((t.x - 50.0 / ppu).abs() < 1e-9 && (t.y + 50.0 / ppu).abs() < 1e-9, "screen down is sheet down: {t:?}");
    assert_eq!(live(&r)[1].place, Place::IDENTITY, "only the selected stroke moves");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(live(&r)[0].place, Place::IDENTITY, "one undo step");
}

#[test]
fn a_second_tap_or_tab_steps_down_through_overlapping_items() {
    let mut r = two_crossing_strokes();
    let (first, second) = (live(&r)[0].meta.id.clone(), live(&r)[1].meta.id.clone());
    r.click(200.0, 200.0);
    assert_eq!(r.pad.chrome().status.choice, Some([0, 2]), "the topmost of two");
    r.settle();
    r.click(200.0, 200.0);
    assert_eq!(r.pad.chrome().status.choice, Some([1, 2]));
    r.cmd(r#"{"do":"cycle"}"#);
    assert_eq!(r.pad.chrome().status.choice, Some([0, 2]), "Tab wraps to the top");
    // Delete takes the selected one: the topmost, drawn second.
    r.cmd(r#"{"do":"delete"}"#);
    let left: Vec<String> = live(&r).iter().map(|i| i.meta.id.clone()).collect();
    assert_eq!(left, [first]);
    assert_ne!(left[0], second);
}

/// Shift Tab goes the other way (V511): three strokes cross, so back is not the same as on.
#[test]
fn shift_tab_steps_back_up_through_overlapping_items() {
    let mut r = Rig::new();
    for (from, to) in
        [((100.0, 200.0), (300.0, 200.0)), ((200.0, 100.0), (200.0, 300.0)), ((100.0, 100.0), (300.0, 300.0))]
    {
        r.drag(from, to);
    }
    r.settle();
    r.cmd(r#"{"do":"run","id":"select"}"#);
    r.click(200.0, 200.0);
    let on = |r: &Rig| r.pad.chrome().status.choice;
    let key = |r: &Rig| r.pad.chrome().keys.iter().any(|k| k.chord == "shift+tab");
    assert_eq!((on(&r), key(&r)), (Some([0, 3]), true));
    for (id, at) in [("cycle", 1), ("cycle_back", 0), ("cycle_back", 2), ("cycle_back", 1)] {
        r.cmd(&format!(r#"{{"do":"run","id":"{id}"}}"#));
        assert_eq!(on(&r), Some([at, 3]), "{id}");
    }
    r.cmd(r#"{"do":"run","id":"pencil"}"#);
    assert!(!key(&r), "a pen has nothing to go back through");
}

#[test]
fn alt_drag_moves_copies_and_leaves_the_originals() {
    let mut r = two_crossing_strokes();
    r.click(120.0, 200.0);
    r.mods = Mods { alt: true, ..Mods::default() };
    r.drag((120.0, 200.0), (120.0, 400.0));
    r.mods = Mods::default();
    let items = live(&r);
    assert_eq!(items.len(), 3);
    assert_eq!(items[0].place, Place::IDENTITY);
    assert_eq!(items[2].body, items[0].body, "the copy has the original's body");
    assert!(items[2].place.t.y < 0.0, "and lies below it");
    assert_eq!(r.pad.chrome().status.selected, 1, "the copy is now the selection");
}

#[test]
fn a_window_dragged_right_takes_what_is_inside_and_left_what_it_touches() {
    let mut r = two_crossing_strokes();
    r.drag((90.0, 150.0), (310.0, 250.0));
    assert_eq!(r.pad.chrome().status.selected, 1, "only the horizontal stroke lies wholly inside");
    r.drag((250.0, 150.0), (150.0, 250.0));
    assert_eq!(r.pad.chrome().status.selected, 2, "dragged left it takes both, in place of the selection");
    r.drag((350.0, 150.0), (400.0, 250.0));
    assert_eq!(r.pad.chrome().status.selected, 0, "an empty window clears the selection");
}

#[test]
fn strokes_are_tied_in_the_pad_and_what_the_eraser_leaves_stays_tied() {
    let mut r = two_crossing_strokes();
    r.drag((350.0, 90.0), (90.0, 350.0));
    assert_eq!(r.pad.chrome().status.selected, 2);
    r.cmd(r#"{"do":"run","id":"group"}"#);
    r.cmd(r#"{"do":"pick","tool":"circle_eraser"}"#);
    r.drag((250.0, 180.0), (250.0, 220.0));
    let items = live(&r);
    assert!(items.len() == 3 && items[0].tied.is_some(), "one stroke is in two pieces");
    assert!(items.iter().all(|i| i.tied == items[0].tied));
}

#[test]
fn a_shift_loop_on_empty_paper_adds_what_it_touches() {
    let mut r = two_crossing_strokes();
    r.mods = Mods { shift: true, ..Mods::default() };
    r.down(80.0, 150.0);
    for (x, y) in [(150.0, 150.0), (150.0, 250.0), (80.0, 250.0), (80.0, 160.0)] {
        r.mv(x, y);
    }
    r.up(80.0, 160.0);
    r.mods = Mods::default();
    assert_eq!(r.pad.chrome().status.selected, 1, "the loop crosses the horizontal stroke only");
    r.cmd(r#"{"do":"delete"}"#);
    assert_eq!(live(&r).len(), 1);
    // A tap on empty paper clears the selection.
    r.click(200.0, 120.0);
    r.settle();
    r.click(700.0, 500.0);
    assert_eq!(r.pad.chrome().status.selected, 0);
}

#[test]
fn a_note_is_typed_kept_reopened_and_emptied_away() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"text"}"#);
    r.click(300.0, 300.0);
    let editing = r.pad.chrome().status.editing.expect("a note opens");
    assert!(live(&r).is_empty(), "nothing is kept while typing");
    r.cmd(r#"{"do":"text","text":"north wall\nkeep the sill","width":6.5}"#);
    r.settle();
    r.click(600.0, 500.0);
    assert!(r.pad.chrome().status.editing.is_none());
    let items = live(&r);
    let Body::Note(n) = &items[0].body else { panic!("a note") };
    assert_eq!(n.text, "north wall\nkeep the sill");
    assert!((n.text_at().x - editing.at.x).abs() < 1e-9, "the text starts where the tap was");
    let m = 2.0 * 0.15;
    assert!((n.extent.y - (2.0 * NOTE_LINE + m) * n.em).abs() < 1e-9 && (n.extent.x - (6.5 + m) * n.em).abs() < 1e-9);

    r.settle();
    r.click(310.0, 310.0);
    assert_eq!(r.pad.chrome().status.editing.map(|e| e.text).as_deref(), Some("north wall\nkeep the sill"));
    r.cmd(r#"{"do":"text","text":"","width":0}"#);
    r.cmd(r#"{"do":"finish"}"#);
    assert!(live(&r).is_empty(), "an emptied note goes");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(live(&r).len(), 1);
}

#[test]
fn a_sticky_note_takes_the_chosen_paper_and_escape_drops_typing() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"style","sticky":"rose"}"#);
    r.cmd(r#"{"do":"pick","tool":"sticky"}"#);
    r.click(300.0, 300.0);
    assert_eq!(r.pad.chrome().status.editing.and_then(|e| e.paper).as_deref(), Some("#f6cad6"));
    r.cmd(r#"{"do":"text","text":"ask about the beam"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    assert!(live(&r).is_empty());
    r.click(300.0, 300.0);
    r.cmd(r#"{"do":"text","text":"ask about the beam"}"#);
    r.cmd(r#"{"do":"pick","tool":"pencil"}"#);
    let Body::Note(n) = &live(&r)[0].body else { panic!("a note") };
    assert_eq!(n.sticky, Some(Sticky::Rose), "putting the tool down keeps the note");
}

#[test]
fn a_locked_or_hidden_sheet_refuses_drawing_and_says_why() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"sheet_state","sheet":"sheet-1","locked":true}"#);
    r.drag((100.0, 100.0), (300.0, 100.0));
    assert!(live(&r).is_empty());
    let notice = r.pad.chrome().notice.expect("a notice");
    assert!(notice.text.contains("locked"), "{}", notice.text);
    r.cmd(r#"{"do":"pick","tool":"pan"}"#);
    r.drag((100.0, 100.0), (300.0, 100.0));
    assert_eq!(r.pad.chrome().notice.map(|n| n.seq), Some(notice.seq), "the hand still pans, quietly");

    r.cmd(r#"{"do":"pick","tool":"pencil"}"#);
    r.cmd(r#"{"do":"sheet_state","sheet":"sheet-1","locked":false}"#);
    r.drag((100.0, 100.0), (300.0, 100.0));
    assert_eq!(live(&r).len(), 1);
    r.pad.take_scene();
    r.cmd(r#"{"do":"sheet_state","sheet":"sheet-1","hidden":true}"#);
    assert_eq!(r.pad.take_scene().removes.len(), 1, "a hidden sheet leaves the scene");
    let sheet = &r.pad.chrome().sheets[0];
    assert!(sheet.hidden && !sheet.locked);
}

#[test]
fn sheets_reorder_rename_veil_and_delete_down_to_one() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"new_sheet","kind":"trace","name":"Trace 1"}"#);
    r.cmd(r#"{"do":"new_sheet","kind":"trace","name":"Trace 2"}"#);
    let names = |r: &Rig| r.pad.chrome().sheets.iter().map(|s| s.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&r), ["Sheet 1", "Trace 1", "Trace 2"]);
    let top = r.pad.chrome().sheet;
    r.cmd(&format!(r#"{{"do":"move_sheet","sheet":"{top}","by":-2}}"#));
    assert_eq!(names(&r), ["Trace 2", "Sheet 1", "Trace 1"]);
    r.cmd(&format!(r#"{{"do":"move_sheet","sheet":"{top}","by":1}}"#));
    assert_eq!(names(&r), ["Sheet 1", "Trace 2", "Trace 1"]);
    r.cmd(&format!(r#"{{"do":"rename_sheet","sheet":"{top}","name":"  Overlay  "}}"#));
    r.cmd(&format!(r#"{{"do":"look","sheet":"{top}","veil":0.7}}"#));
    let overlay = r.pad.chrome().sheets.into_iter().find(|s| s.id == top).unwrap();
    assert_eq!((overlay.name.as_str(), overlay.veil), ("Overlay", 0.7));

    r.cmd(&format!(r#"{{"do":"delete_sheet","sheet":"{top}"}}"#));
    assert_eq!(names(&r), ["Sheet 1", "Trace 1"]);
    assert_eq!(r.pad.chrome().sheet, "sheet-1", "the active sheet passes to the one below");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(names(&r).len(), 3);
    let ids: Vec<String> = r.pad.chrome().sheets.iter().map(|s| s.id.clone()).collect();
    r.cmd(&format!(r#"{{"do":"delete_sheet","sheet":"{}"}}"#, ids[1]));
    r.cmd(&format!(r#"{{"do":"delete_sheet","sheet":"{}"}}"#, ids[2]));
    let last = Command::DeleteSheet { sheet: ids[0].clone() };
    assert!(r.pad.command(last).is_err(), "a book keeps one sheet");
}

#[test]
fn tab_steps_the_fill_through_nested_regions() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    for (x, y, s) in [(100.0, 100.0, 300.0), (200.0, 200.0, 50.0)] {
        for (px, py) in [(x, y), (x + s, y), (x + s, y + s)] {
            r.click(px, py);
            r.settle();
        }
        for _ in 0..3 {
            r.click(x, y + s);
        }
        r.settle();
    }
    r.cmd(r#"{"do":"pick","tool":"hatch"}"#);
    r.mv(220.0, 220.0);
    assert_eq!(r.pad.chrome().status.choice, Some([0, 2]), "inside both squares");
    r.cmd(r#"{"do":"cycle"}"#);
    assert_eq!(r.pad.chrome().status.choice, Some([1, 2]));
    r.click(220.0, 220.0);
    r.settle();
    let Body::Hatch(f) = &live(&r)[2].body else { panic!("a hatch") };
    assert!(f.holes.is_empty(), "the outer square with the pointer inside the inner one has no hole around it");
    let span = f.boundary.iter().map(|p| p.x).fold(f64::MIN, f64::max)
        - f.boundary.iter().map(|p| p.x).fold(f64::MAX, f64::min);
    assert!(span * r.pad.chrome().px_per_unit > 250.0, "the outer square was filled");
}

#[test]
fn shift_held_while_moving_keeps_the_move_level_plumb_or_diagonal() {
    let mut r = two_crossing_strokes();
    r.click(120.0, 200.0);
    r.mods = Mods { shift: true, ..Mods::default() };
    r.drag((120.0, 200.0), (220.0, 212.0));
    let t = live(&r)[0].place.t;
    assert!(t.y.abs() < 1e-9 && t.x > 0.0, "a nearly level move stays level: {t:?}");
    r.cmd(r#"{"do":"undo"}"#);
    r.drag((120.0, 200.0), (200.0, 290.0));
    r.mods = Mods::default();
    let t = live(&r)[0].place.t;
    assert!((t.x + t.y).abs() < 1e-9 && t.x > 0.0, "a steep diagonal settles on 45°, screen down is sheet down: {t:?}");
    assert_eq!(r.pad.chrome().status.selected, 1, "Shift on a selected item keeps the selection");
}

/// Two level strokes 24 px apart, Select in hand and nothing picked.
fn two_lines() -> Rig {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    for y in [300.0, 324.0] {
        r.click(100.0, y);
        r.settle();
        r.click(400.0, y);
        r.settle();
        r.cmd(r#"{"do":"finish"}"#);
    }
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    assert_eq!(live(&r).len(), 2);
    r
}

#[test]
fn a_finger_picks_from_farther_and_the_nearest_first() {
    let mut r = two_lines();
    let picked = |r: &Rig| r.pad.chrome().status.selected;
    r.click(250.0, 285.0);
    assert_eq!(picked(&r), 0, "a mouse is exact: 15 px off is open ground");
    r.settle();

    r.pointer = Pointer::Touch;
    r.click(250.0, 285.0);
    assert_eq!(picked(&r), 1, "a finger reaches 20 px");
    r.settle();
    r.click(250.0, 260.0);
    assert_eq!(picked(&r), 0, "40 px off is open ground for it too");
    r.settle();

    // Between the two, 10 px from the first and 14 from the second, which was drawn later and so lies on top.
    r.click(250.0, 310.0);
    r.settle();
    r.cmd(r#"{"do":"delete"}"#);
    let left = live(&r);
    assert_eq!(left.len(), 1);
    r.pointer = Pointer::Mouse;
    r.click(250.0, 324.0);
    assert_eq!(picked(&r), 1, "the nearer one is gone, the one on top is still there");
}

#[test]
fn a_finger_beside_a_line_draws_a_window_and_a_wobble_moves_nothing() {
    let mut r = two_lines();
    let before = live(&r);
    r.pointer = Pointer::Touch;
    r.drag((250.0, 285.0), (90.0, 335.0));
    assert_eq!(live(&r), before, "15 px off a line it starts a window, it moves nothing");
    assert_eq!(r.pad.chrome().status.selected, 2, "dragged left the window takes what it touches");

    r.down(250.0, 300.0);
    r.mv(256.0, 304.0);
    r.up(256.0, 304.0);
    assert_eq!(live(&r), before, "7 px is a finger's tap");
}
