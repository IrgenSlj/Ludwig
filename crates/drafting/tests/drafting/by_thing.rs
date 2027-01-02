//! Hide and lock for things, by hand and by call (V555, V556): alone and back, swapped, some or all shown again; in the model for 3D and
//! its views.

use crate::chosen::{in_space, pick};
use crate::rig::Rig;
use crate::rig::framed::{commit, framed, sid};
use crate::rig::line::talk;
use crate::rig::p;
use ludwig_book::edit::Edit;
use ludwig_book::json;
use ludwig_book::model::{Body, ItemId, Path};
use ludwig_drafting::refs::TOL;
use ludwig_plane::path::{Path as PlanePath, Span};
use ludwig_sketchbook::pad::Request;

/// Four upright lines 200 apart on the sill, a to d.
fn rig() -> Rig {
    let mut r = framed();
    let pen = r.pad.style().pen;
    let line = |(i, id): (usize, &str)| {
        let x = 200.0 * i as f64;
        let path = PlanePath::new(p(x, 0.0), &[Span::Line { to: p(x, 500.0) }], TOL).unwrap();
        Edit::Add {
            sheet: sid("sill"),
            id: ItemId(id.into()),
            pen,
            layer: None,
            body: Body::Path(Path::new(path, 1.0)),
        }
    };
    let edits = ["a", "b", "c", "d"].into_iter().enumerate().map(line).collect();
    commit(&mut r, edits);
    for cmd in [
        r#"{"do":"select","sheet":"sill"}"#,
        r#"{"do":"program","program":"ludwig"}"#,
        r#"{"do":"mode","mode":"design"}"#,
        r#"{"do":"pick","tool":"select"}"#,
        r#"{"do":"run","id":"zoom_fit"}"#,
    ] {
        r.cmd(cmd);
    }
    r
}

/// Of a to d each that is hidden or locked: `a hidden, b locked`.
fn odd(r: &Rig) -> String {
    let of = |id: &str| {
        let off = r.sheet().item(&ItemId(id.into()))?.mark.off;
        let said: Vec<&str> = [(off.hidden, "hidden"), (off.locked, "locked")]
            .iter()
            .filter(|(is, _)| *is)
            .map(|(_, said)| *said)
            .collect();
        (!said.is_empty()).then(|| format!("{id} {}", said.join(" and ")))
    };
    ["a", "b", "c", "d"].into_iter().filter_map(of).collect::<Vec<_>>().join(", ")
}

/// Which places of the third part are hidden, `h`, or locked, `l`.
fn places(r: &Rig) -> String {
    let part = r.pad.book().parts.iter().filter(|p| !p.meta.deleted).nth(2).unwrap();
    let off = part.def.places.iter().map(|at| at.mark.off);
    off.map(|off| {
        if off.hidden {
            'h'
        } else if off.locked {
            'l'
        } else {
            '.'
        }
    })
    .collect()
}

fn run(r: &mut Rig, id: &str) {
    r.cmd(&format!(r#"{{"do":"run","id":"{id}"}}"#));
}

fn enter(r: &mut Rig) {
    r.cmd(r#"{"do":"finish"}"#);
}

fn notice(r: &Rig) -> String {
    r.pad.chrome().notice.map(|n| n.text).unwrap_or_default()
}

fn undo(r: &mut Rig) {
    r.cmd(r#"{"do":"undo"}"#);
}

fn at(i: u32) -> ludwig_book::Point2 {
    p(200.0 * f64::from(i), 250.0)
}

#[test]
fn hide_and_lock_take_what_is_picked_or_ask() {
    let mut r = rig();
    r.pick(at(0));
    run(&mut r, "hide");
    assert_eq!((odd(&r).as_str(), notice(&r).as_str()), ("a hidden", "1 thing hidden"));
    run(&mut r, "lock");
    assert_eq!(talk(&r).wants, "Pick what to lock · Enter locks · Esc cancels", "what is hidden is picked no more");
    r.pick(at(0));
    enter(&mut r);
    assert_eq!(notice(&r), "nothing is picked", "nor can it be");
    r.pick(at(1));
    enter(&mut r);
    assert_eq!(odd(&r), "a hidden, b locked");
    undo(&mut r);
    undo(&mut r);
    assert_eq!(odd(&r), "", "each is one step");
}

#[test]
fn a_locked_line_is_not_moved_nor_deleted() {
    let mut r = rig();
    r.pick(at(1));
    run(&mut r, "lock");
    let was = r.pad.book().to_json();
    r.pick(at(1));
    run(&mut r, "delete");
    assert_eq!(r.pad.book().to_json(), was, "{}", notice(&r));
    run(&mut r, "unlock_all");
    assert_eq!((odd(&r).as_str(), notice(&r).as_str()), ("", "All things are free"));
    r.cmd(r#"{"do":"cancel"}"#);
    r.pick(at(1));
    run(&mut r, "delete");
    assert!(r.sheet().live().all(|i| i.meta.id != "b"));
}

#[test]
fn the_others_go_and_come_back_one_at_a_time() {
    let mut r = rig();
    r.drag(p(-50.0, 600.0), p(450.0, -100.0));
    run(&mut r, "hide_others");
    assert_eq!(odd(&r), "d hidden");
    r.cmd(r#"{"do":"cancel"}"#);
    r.pick(at(0));
    run(&mut r, "hide_others");
    assert_eq!(odd(&r), "b hidden, c hidden, d hidden");
    r.cmd(r#"{"do":"cancel"}"#);
    for was in ["d hidden", ""] {
        run(&mut r, "hide_others");
        assert_eq!((odd(&r).as_str(), notice(&r).as_str()), (was, "The others are as they were"));
    }
    run(&mut r, "lock_others");
    r.pick(at(2));
    enter(&mut r);
    assert_eq!(odd(&r), "a locked, b locked, d locked");
}

#[test]
fn some_are_shown_again_by_picking_among_what_is_hidden_as_one_step() {
    let mut r = rig();
    run(&mut r, "show_some");
    assert_eq!(notice(&r), "nothing is hidden by itself");
    r.drag(p(-50.0, 600.0), p(250.0, -100.0));
    run(&mut r, "hide");
    run(&mut r, "show_some");
    assert_eq!(odd(&r), "c hidden, d hidden", "only what was hidden is there to see");
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!(odd(&r), "a hidden, b hidden", "Esc leaves it as it was");
    run(&mut r, "show_some");
    r.pick(at(1));
    enter(&mut r);
    assert_eq!((odd(&r).as_str(), notice(&r).as_str()), ("a hidden", "1 thing shown again"));
    undo(&mut r);
    assert_eq!(odd(&r), "a hidden, b hidden");
    undo(&mut r);
    assert_eq!(odd(&r), "", "what it was picked from was no step");
    r.cmd(r#"{"do":"redo"}"#);
    run(&mut r, "show_some");
    run(&mut r, "line");
    assert_eq!(odd(&r), "a hidden, b hidden", "nor where another command starts");
    run(&mut r, "show_all");
    assert_eq!(odd(&r), "");
}

#[test]
fn some_are_freed_by_picking_among_what_is_locked() {
    let mut r = rig();
    r.drag(p(-50.0, 600.0), p(250.0, -100.0));
    run(&mut r, "lock");
    r.cmd(r#"{"do":"cancel"}"#);
    run(&mut r, "unlock_some");
    r.pick(at(1));
    enter(&mut r);
    assert_eq!(odd(&r), "a locked");
    run(&mut r, "swap_locked");
    assert_eq!(odd(&r), "b locked, c locked, d locked");
    run(&mut r, "unlock_all");
    run(&mut r, "swap_hidden");
    assert_eq!(odd(&r), "a hidden, b hidden, c hidden, d hidden");
}

#[test]
fn in_space_a_place_of_a_solid_is_a_thing() {
    let mut r = in_space();
    pick(&mut r, 2, 1);
    run(&mut r, "hide");
    assert_eq!(places(&r), ".h.");
    pick(&mut r, 2, 0);
    run(&mut r, "hide_others");
    assert_eq!(places(&r), ".hh");
    r.cmd(r#"{"do":"cancel"}"#);
    run(&mut r, "hide_others");
    assert_eq!(places(&r), ".h.");
    pick(&mut r, 2, 2);
    run(&mut r, "lock");
    assert_eq!(places(&r), ".hl");
    run(&mut r, "show_all");
    assert_eq!(places(&r), "..l");
}

#[test]
fn a_program_says_what_to_do_and_to_which() {
    let mut r = rig();
    let mut call = |args: &str| -> Result<String, String> {
        let args = json::parse(args).unwrap();
        let ask = Request { id: "hidden".into(), args, checks: vec![], layer: None };
        r.pad.propose(ask).map_err(|e| e.to_string())?;
        let id = r.pad.proposal().ok_or("nothing to do")?.id.clone();
        r.pad.commit_proposal(r.pad.revision(), &id).map_err(|e| e.to_string())?;
        Ok(odd(&r))
    };
    assert_eq!(call(r#"{"act":"hide","items":["a"]}"#).unwrap(), "a hidden");
    assert_eq!(call(r#"{"act":"lock_others","items":["b"]}"#).unwrap(), "a hidden, c locked, d locked");
    assert_eq!(call(r#"{"act":"back"}"#).unwrap(), "a hidden");
    assert_eq!(call(r#"{"act":"swap_hidden"}"#).unwrap(), "b hidden, c hidden, d hidden");
    assert_eq!(call(r#"{"act":"show"}"#).unwrap(), "");
    for (args, why) in [
        (r#"{"act":"hide"}"#, "name them in `items` or `parts`"),
        (r#"{"act":"back","items":["a"]}"#, "takes no names"),
        (r#"{"act":"hide","items":["z"]}"#, "is not on this sheet"),
        (r#"{"act":"dim"}"#, "is none of them"),
    ] {
        let said = call(args).unwrap_err();
        assert!(said.contains(why), "{said}");
    }
}
