//! Recipes by hand (3.3): a pick runs the row that a program calls, so both make the same.

use crate::recipe::{BAY, VARIES, keep, lines, send, solids};
use crate::rig::Rig;
use crate::rig::line::{answer, talk, typed};

/// The whole program: only where there is 3D does it build.
fn rig() -> Rig {
    let mut r = crate::recipe::rig();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r
}

#[test]
fn a_recipe_placed_by_hand_is_what_a_call_makes() {
    let (mut hand, mut call) = (rig(), rig());
    for r in [&mut hand, &mut call] {
        keep(r, "Bay", BAY, VARIES).unwrap();
    }
    for word in ["recipe", "height 2800", "turned 90", "rise 300", "8000,500"] {
        typed(&mut hand, word);
    }
    let run = r#"{"id":"recipe","args":{"name":"Bay","at":[8000,500],"degrees":90,"rise":300,"values":[{"name":"height","to":2800}]}}"#;
    send(&mut call, run).unwrap();
    assert!(!solids(&call).is_empty());
    assert_eq!((solids(&hand), lines(&hand)), (solids(&call), lines(&call)));

    // It stays in hand as it was set, and each place is one step.
    let one = solids(&hand);
    typed(&mut hand, "20000,500");
    assert_eq!(solids(&hand).len(), 2 * one.len());
    hand.cmd(r#"{"do":"undo"}"#);
    assert_eq!(solids(&hand), one);
}

#[test]
fn a_value_keeps_to_its_range_and_the_next_recipe_has_its_own() {
    let mut r = rig();
    typed(&mut r, "recipe");
    assert!(talk(&r).wants.starts_with("No recipe yet"), "{}", talk(&r).wants);
    keep(&mut r, "Bay", BAY, VARIES).unwrap();
    keep(&mut r, "Plain", BAY, "[]").unwrap();
    typed(&mut r, "recipe");
    typed(&mut r, "bay");
    let names = |r: &_| talk(r).settings.iter().map(|s| s.name.to_string()).collect::<Vec<_>>();
    assert_eq!(names(&r), ["Recipe", "span", "height", "Turned", "Rise"]);
    typed(&mut r, "span 9000");
    assert_eq!(answer(&r), "span cannot be 9000.");
    typed(&mut r, "span 4000");
    assert_eq!(answer(&r), "span 4000");
    typed(&mut r, "plain");
    assert_eq!(names(&r), ["Recipe", "Turned", "Rise"]);
    typed(&mut r, "turned 30");
    assert_eq!(answer(&r), "Turned 30");
    typed(&mut r, "bay");
    typed(&mut r, "span");
    assert_eq!(talk(&r).settings.len(), 5);
    assert!(r.pad.chrome().line.takes.starts_with("span 3000"), "{}", r.pad.chrome().line.takes);

    // One that is kept meanwhile comes before it in the list: what is in hand stays, as it was set.
    typed(&mut r, "4000");
    keep(&mut r, "Third", BAY, "[]").unwrap();
    assert_eq!(names(&r), ["Recipe", "span", "height", "Turned", "Rise"]);
    assert!(r.pad.chrome().line.takes.starts_with("span 4000"), "{}", r.pad.chrome().line.takes);
}

#[test]
fn what_is_picked_is_kept_by_hand_as_by_call() {
    let (mut hand, mut call) = (rig(), rig());
    for r in [&mut hand, &mut call] {
        send(r, r#"{"id":"box","args":{"corners":[[1000,0],[2000,500]],"height":300,"name":"Step"}}"#).unwrap();
    }
    let part = call.pad.book().parts.iter().find(|p| &*p.def.name == "Step").unwrap().id().0;
    send(
        &mut call,
        &format!(r#"{{"id":"keep_recipe","args":{{"name":"Recipe 1","parts":["{part}"],"base":[1000,0]}}}}"#),
    )
    .unwrap();
    hand.cmd(r#"{"do":"pick","tool":"keep_recipe"}"#);
    hand.cmd(&format!(r#"{{"do":"part","part":"{part}"}}"#));
    typed(&mut hand, "");
    typed(&mut hand, "1000,0");
    assert_eq!(answer(&hand), "Keep recipe: Kept as Recipe 1");
    let kept = |r: &Rig| r.pad.book().live_recipes().map(|recipe| recipe.def.clone()).collect::<Vec<_>>();
    assert_eq!(kept(&hand).len(), 1);
    assert_eq!(kept(&hand), kept(&call));

    // With nothing picked it says what it is for.
    hand.cmd(r#"{"do":"pick","tool":"select"}"#);
    for word in ["recipe", "5000,0"] {
        typed(&mut hand, word);
    }
    assert_eq!(solids(&hand).len(), 2);
}
