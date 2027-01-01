//! Recipes by hand (3.3): a pick runs the row that a program calls, so both make the same.

use crate::recipe::{BAY, VARIES, keep, lines, send, solids};
use crate::rig::Rig;
use crate::rig::line::{answer, talk, typed};
use ludwig_book::json;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::pad::Command;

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

/// What the list of recipes sends: a row of the table for each change, with only what it changes.
#[test]
fn the_list_names_a_recipe_anew_and_sets_what_its_values_can_be() {
    let mut r = rig();
    keep(&mut r, "Bay", BAY, VARIES).unwrap();
    let was = r.pad.book().live_recipes().next().unwrap().def.clone();
    let sheet = r.pad.chrome().sheet;
    let mut row = |args: &str| {
        let sent = format!(r#"{{"do":"row","id":"keep_recipe","sheet":"{sheet}","args":{args}}}"#);
        r.pad.command(json::from_str::<Command>(&sent).unwrap()).map_err(|e| e.to_string())?;
        Ok::<_, String>((r.pad.chrome().recipes, r.pad.book().live_recipes().next().map(|r| r.def.clone())))
    };
    let (shown, def) = row(r#"{"name":"Bay","rename":"Frame","text":"A beam on two posts."}"#).unwrap();
    assert_eq!((&*shown[0].name, &*shown[0].text), ("Frame", "A beam on two posts."));
    let values: Vec<_> = shown[0].values.iter().map(|v| (&*v.name, v.drawn, v.least, v.most)).collect();
    assert_eq!(values, [("span", 3000.0, Some(1000.0), Some(6000.0)), ("height", 2500.0, Some(2000.0), None)]);
    assert_eq!(def.unwrap().varies, was.varies);

    let least = r#"{"name":"Frame","varies":[{"name":"span","least":500,"most":null},{"name":"height","least":2000}]}"#;
    let (shown, def) = row(least).unwrap();
    assert_eq!((shown[0].values[0].least, shown[0].values[0].most), (Some(500.0), None));
    let def = def.unwrap();
    assert_eq!(
        def.varies.iter().map(|v| (&v.goes, v.drawn)).collect::<Vec<_>>(),
        was.varies.iter().map(|v| (&v.goes, v.drawn)).collect::<Vec<_>>()
    );
    assert_eq!(def.steps, was.steps);

    // A new value has to say what goes along, and a range holds what is drawn.
    assert!(row(r#"{"name":"Frame","varies":[{"name":"wide"}]}"#).is_err());
    assert!(
        row(r#"{"name":"Frame","varies":[{"name":"span","least":3500}]}"#).unwrap_err().contains("the range of span")
    );
    assert!(row(r#"{"name":"Gate","rename":"Door"}"#).unwrap_err().contains("no recipe `Gate`"));
    assert!(row(r#"{"name":"Frame","remove":true}"#).unwrap().0.is_empty());
}

/// What follows the pointer is the recipe as the click makes it: the same edges, where they will be.
#[test]
fn what_follows_the_pointer_is_what_the_click_makes() {
    let mut r = rig();
    keep(&mut r, "Bay", BAY, VARIES).unwrap();
    for word in ["recipe", "span 4000", "turned 90"] {
        typed(&mut r, word);
    }
    let before = r.pad.book().clone();
    let mut seen = Vec::new();
    for at in [Point2::new(8000.0, 500.0), Point2::new(9000.0, 500.0)] {
        let to = r.pad.viewport().to_screen(at);
        r.ev(Phase::Move, to);
        let mut edges = r.pad.space().unwrap().edges;
        edges.iter_mut().flatten().for_each(|p| p.x -= at.x);
        seen.push(edges);
    }
    assert_eq!(r.pad.book(), &before, "looking changes nothing");
    assert!(seen[0].len() > 20, "{}", seen[0].len());
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let same = seen[0].iter().flatten().zip(seen[1].iter().flatten());
    assert!(same.clone().all(|(a, b)| near(a.x, b.x) && near(a.y, b.y) && near(a.z, b.z)), "it only moves");

    // It reaches as far on the drawing as the outlines that the click makes, and up to the top of the beam.
    let there = lines(&r).len();
    typed(&mut r, "8000,500");
    let reach = |all: Vec<[f64; 2]>| {
        let end = |i: usize, of: fn(f64, f64) -> f64| all.iter().map(|p| p[i]).reduce(of).unwrap();
        [end(0, f64::min), end(0, f64::max), end(1, f64::min), end(1, f64::max)]
    };
    let made = reach(lines(&r).into_iter().skip(there).flat_map(|(_, corners)| corners).collect());
    let shown = reach(seen[0].iter().flatten().map(|p| [p.x + 8000.0, p.y]).collect());
    assert!(made.iter().zip(shown).all(|(a, b)| near(*a, b)), "{made:?} {shown:?}");
    let top = seen[0].iter().flatten().map(|p| p.z).fold(f64::MIN, f64::max);
    assert!(near(top, 2700.0), "{top}");
}

/// What its steps do to each other is not told to who places it.
#[test]
fn placed_it_says_nothing_of_its_own_steps() {
    let mut r = rig();
    let steps = r#"[{"row": "box", "args": {"corners": [[0, 0], [3000, 300]], "height": 300, "name": "Beam"}},
        {"row": "move", "args": {"parts": ["step:0.1"], "rise": 2500}}]"#;
    keep(&mut r, "Beam", steps, "[]").unwrap();
    typed(&mut r, "recipe");
    typed(&mut r, "8000,500");
    assert_eq!(solids(&r).len(), 1);
    let said = r.pad.chrome().notice.map(|n| n.text).unwrap_or_default();
    assert!(!said.contains("moves"), "{said}");
}
