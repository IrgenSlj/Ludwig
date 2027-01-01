//! What a run of a recipe writes down of itself (3.16, V489), and when it lets go of it.

use crate::recipe::{BAY, VARIES, keep, propose, rig, send};
use crate::rig::Rig;
use ludwig_book::family::Values;
use ludwig_book::used::UseDef;
use ludwig_sketchbook::Point2;

/// The runs of recipes that are there, each with the name of its recipe.
fn uses(r: &Rig) -> Vec<(String, UseDef)> {
    r.pad.book().live_uses().map(|(used, recipe)| (recipe.def.name.clone(), used.def.clone())).collect()
}

/// A Bay that is kept, and run at a place at a width of its own.
fn placed() -> Rig {
    let mut r = rig();
    keep(&mut r, "Bay", BAY, VARIES).unwrap();
    let run = r#"{"id":"recipe","args":{"name":"bay","at":[8000,500],"degrees":90,"rise":100,"values":[{"name":"span","to":4000}]}}"#;
    send(&mut r, run).unwrap();
    r
}

#[test]
fn a_run_writes_down_how_it_was_made_and_all_that_came_of_it() {
    let mut r = placed();
    let all = uses(&r);
    let [(name, used)] = &all[..] else { panic!("{all:?}") };
    assert_eq!((name.as_str(), used.at, used.degrees, used.rise), ("Bay", Point2::new(8000.0, 500.0), 90.0, 100.0));
    assert_eq!(used.values, Values(vec![("span".into(), 4000.0)]));
    assert_eq!(&used.on, r.pad.active_sheet());
    // Two outlines and three solids: the copy of the post is one of its own.
    let book = r.pad.book();
    let solids = book.parts.iter().filter(|p| used.made.contains(&p.meta.id)).count();
    let lines = r.sheet().live().filter(|i| used.made.contains(&i.meta.id)).count();
    assert_eq!((used.made.len(), lines, solids), (lines + solids, r.sheet().live().count() - before(), 3));
    // It is one step with what it made.
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(uses(&r), []);
}

/// What the sample has drawn already.
fn before() -> usize {
    rig().sheet().live().count()
}

#[test]
fn a_recipe_in_another_is_made_with_it_and_writes_nothing_down() {
    let mut r = rig();
    keep(&mut r, "Bay", BAY, VARIES).unwrap();
    let twice =
        r#"[{"row":"recipe","args":{"name":"Bay","at":[0,0]}},{"row":"recipe","args":{"name":"Bay","at":[0,4000]}}]"#;
    keep(&mut r, "Hall", twice, "[]").unwrap();
    assert_eq!(uses(&r), [], "nor does what is tried before it is kept");
    send(&mut r, r#"{"id":"recipe","args":{"name":"Hall"}}"#).unwrap();
    let all = uses(&r);
    assert_eq!(all.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["Hall"]);
    let made = &all[0].1.made;
    assert_eq!(r.pad.book().parts.iter().filter(|p| made.contains(&p.meta.id)).count(), 6);
    // Two rows of one call are two runs.
    send(&mut r, r#"{"id":"recipe","args":{"name":"Bay","at":[0,9000]},"then":[{"id":"recipe","args":{"name":"Bay","at":[0,12000]}}]}"#)
        .unwrap();
    assert_eq!(uses(&r).len(), 3);
}

#[test]
fn a_recipe_that_is_kept_anew_says_which_runs_it_lets_go_of() {
    let mut r = placed();
    let said = |r: &Rig| r.pad.proposal().unwrap().notes.clone();
    propose(&mut r, r#"{"id":"keep_recipe","args":{"name":"Bay","text":"A plate on two posts."}}"#).unwrap();
    assert_eq!(said(&r), [""; 0]);
    let why = ["Bay is placed once: what is there stays as it is, and follows the recipe no more"];
    let other = BAY.replace("2500", "2600");
    let other = format!(r#"{{"id":"keep_recipe","args":{{"name":"Bay","steps":{other},"varies":{VARIES}}}}}"#);
    propose(&mut r, &other).unwrap();
    assert_eq!(said(&r), why);
    let solids = crate::recipe::solids(&r);
    send(&mut r, &other).unwrap();
    assert_eq!((uses(&r), crate::recipe::solids(&r)), (vec![], solids));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(uses(&r).len(), 1);
    propose(&mut r, r#"{"id":"keep_recipe","args":{"name":"Bay","remove":true}}"#).unwrap();
    assert_eq!(said(&r), why);
}
