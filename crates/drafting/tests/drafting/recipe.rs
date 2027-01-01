//! Recipes by call (3.3, V463): steps are kept with the numbers that may change, and run again at a place as one step.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::json;
use ludwig_book::model::{Anchor, Body, Item};
use ludwig_book::part::{By, With};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::Steps;

pub fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    r
}

pub fn propose(r: &mut Rig, call: &str) -> Result<(), String> {
    let steps: Steps = json::from_str(call).unwrap();
    r.pad.propose_steps(&steps).map(drop).map_err(|e| e.to_string())
}

pub fn send(r: &mut Rig, call: &str) -> Result<(), String> {
    propose(r, call)?;
    let (base, id) = r.pad.proposal().map(|p| (p.base, p.id.clone())).unwrap();
    r.pad.commit_proposal(base, &id).map(drop).map_err(|e| e.to_string())
}

/// A plate on two posts: the posts stand as far apart as it is wide, and it lies on them.
pub const BAY: &str = r#"[
    {"row":"rectangle","args":{"corners":[[0,0],[100,100]]}},
    {"row":"extrude","args":{"outline":"step:0","depth":2500,"name":"Post"}},
    {"row":"copy","args":{"parts":["step:1"],"base":[0,0],"target":[2900,0]}},
    {"row":"box","args":{"corners":[[0,0],[3000,100]],"height":200,"name":"Beam"}},
    {"row":"move","args":{"parts":["step:3.1"],"rise":2500}}]"#;

pub const VARIES: &str = r#"[
    {"name":"span","least":1000,"most":6000,"drawn":3000,"goes":[{"step":2,"at":"target.0"},{"step":3,"at":"corners.1.0"}]},
    {"name":"height","least":2000,"goes":[{"step":1,"at":"depth"},{"step":4,"at":"rise"}]}]"#;

pub fn keep(r: &mut Rig, name: &str, steps: &str, varies: &str) -> Result<(), String> {
    let call = format!(r#"{{"id":"keep_recipe","args":{{"name":"{name}","steps":{steps},"varies":{varies}}}}}"#);
    send(r, &call)
}

/// Where each live solid stands and how it is made, by its name.
pub fn solids(r: &Rig) -> Vec<(String, [f64; 3], String)> {
    let live = r.pad.book().parts.iter().filter(|p| !p.meta.deleted);
    let mut all: Vec<_> = live
        .flat_map(|part| {
            part.def.places.iter().map(|place| {
                let (at, ..) = place.pose.axes().unwrap();
                (part.def.name.to_string(), [at.x, at.y, at.z], format!("{:?}", part.def.how))
            })
        })
        .collect();
    ludwig_math::sorted::sort_by(&mut all, |a, b| format!("{a:?}").cmp(&format!("{b:?}")));
    all
}

/// How high each live path of the drawing in hand lies, and its corners.
pub fn lines(r: &Rig) -> Vec<(Option<f64>, Vec<[f64; 2]>)> {
    let corners = |i: &Item| match &i.body {
        Body::Path(p) => Some((i.high, p.path.spans().map(|s| [s.to().x, s.to().y]).collect())),
        _ => None,
    };
    r.sheet().live().filter_map(corners).collect()
}

#[test]
fn a_recipe_run_at_a_place_is_what_the_steps_make_there() {
    let mut by_recipe = rig();
    keep(&mut by_recipe, "Bay", BAY, VARIES).unwrap();
    assert_eq!(by_recipe.pad.book().live_recipes().count(), 1);
    let none = (solids(&by_recipe), lines(&by_recipe));
    let run =
        r#"{"id":"recipe","args":{"name":"bay","at":[8000,500],"rise":300,"values":[{"name":"height","to":2800}]}}"#;
    propose(&mut by_recipe, run).unwrap();
    assert_eq!((solids(&by_recipe), lines(&by_recipe)), none, "a proposal is dry");
    send(&mut by_recipe, run).unwrap();

    let mut by_steps = rig();
    let steps = BAY
        .replace(r#"{"row""#, r#"{"id""#)
        .replace(r#""depth":2500"#, r#""depth":2800"#)
        .replace(r#""rise":2500"#, r#""rise":2800"#);
    let (first, then) = steps.trim_start_matches('[').split_once("}},").unwrap();
    let then = then.trim_end_matches(']');
    let over =
        r#"{"id":"move","args":{"parts":["step:1","step:2","step:3.1"],"base":[0,0],"target":[8000,500],"rise":300}}"#;
    send(&mut by_steps, &format!(r#"{first}}},"then":[{then},{over}]}}"#)).unwrap();
    assert_eq!(solids(&by_recipe), solids(&by_steps));
    assert_eq!(lines(&by_recipe), lines(&by_steps));

    by_recipe.cmd(r#"{"do":"undo"}"#);
    assert_eq!((solids(&by_recipe), lines(&by_recipe)), none, "one undo has all of it back");
}

#[test]
fn a_recipe_is_turned_about_the_place_it_goes_to() {
    let mut r = rig();
    let post = r#"[{"row":"box","args":{"corners":[[0,0],[100,100]],"height":50,"name":"Post"}}]"#;
    keep(&mut r, "Post", post, "[]").unwrap();
    send(&mut r, r#"{"id":"recipe","args":{"name":"Post","at":[1000,0],"degrees":90}}"#).unwrap();
    let (_, ends) = lines(&r).pop().unwrap();
    assert_eq!(ends, [[1000.0, 100.0], [900.0, 100.0], [900.0, 0.0], [1000.0, 0.0]]);
}

#[test]
fn a_row_after_it_names_what_a_recipe_made_and_a_recipe_runs_another() {
    let mut r = rig();
    keep(&mut r, "Bay", BAY, VARIES).unwrap();
    let row = r#"[
        {"row":"recipe","args":{"name":"Bay","values":[{"name":"span","to":2000}]}},
        {"row":"recipe","args":{"name":"Bay","at":[2000,0],"values":[{"name":"span","to":2000}]}}]"#;
    let varies = r#"[{"name":"span","least":1500,"most":4000,"goes":[{"step":0,"at":"values.0.to"},{"step":1,"at":"at.0"},{"step":1,"at":"values.0.to"}]}]"#;
    keep(&mut r, "Row", row, varies).unwrap();
    let call = r#"{"id":"recipe","args":{"name":"Row","at":[0,5000],"values":[{"name":"span","to":3000}]},"then":[
        {"id":"describe","args":{"part":"step:0.1","role":"column"}}]}"#;
    send(&mut r, call).unwrap();
    let mut alone = rig();
    keep(&mut alone, "Bay", BAY, VARIES).unwrap();
    for x in [0, 3000] {
        send(&mut alone, &format!(r#"{{"id":"recipe","args":{{"name":"Bay","at":[{x},5000]}}}}"#)).unwrap();
    }
    assert_eq!((lines(&r), solids(&r).len()), (lines(&alone), 6));
    assert_eq!(r.pad.book().parts.iter().filter(|p| p.def.about.role.is_some()).count(), 1);
}

/// What lies where its steps are drawn lends it nothing: no height, and no solid of the same name.
#[test]
fn a_recipe_makes_the_same_whatever_is_there() {
    let steps = r#"[
        {"row":"rectangle","args":{"corners":[[0,0],[100,100]]}},
        {"row":"extrude","args":{"outline":"step:0","depth":2500,"name":"Post"}},
        {"row":"move","args":{"parts":["Post"],"rise":300}}]"#;
    let made = |high: bool| {
        let mut r = rig();
        keep(&mut r, "Post", steps, "[]").unwrap();
        if high {
            let over = r#"{"id":"box","args":{"corners":[[0,0],[500,500]],"height":100,"name":"Post"},"then":[
                {"id":"move","args":{"parts":["step:0.1"],"rise":4000}}]}"#;
            send(&mut r, over).unwrap();
        }
        let was = (lines(&r).len(), solids(&r).len());
        send(&mut r, r#"{"id":"recipe","args":{"name":"Post","at":[700,0]}}"#).unwrap();
        let first = solids(&r).iter().filter(|(_, at, _)| at[2] == 4000.0).count();
        assert_eq!((lines(&r).len(), solids(&r).len(), first), (was.0 + 1, was.1 + 1, usize::from(high)));
        lines(&r).pop()
    };
    assert_eq!(made(true), made(false));
}

/// A cut in it is by its own solid, each run's by that run's.
#[test]
fn a_recipe_cuts_its_own_solids() {
    let steps = r#"[
        {"row":"box","args":{"corners":[[0,0],[1000,1000]],"height":200,"name":"Plate"}},
        {"row":"circle","args":{"center":[500,500],"radius":100}},
        {"row":"extrude","args":{"outline":"step:1","depth":300,"name":"Core"}},
        {"row":"subtract","args":{"part":"step:0.1","with":["step:2"]}}]"#;
    let mut r = rig();
    keep(&mut r, "Plate", steps, "[]").unwrap();
    for x in [0, 4000] {
        send(&mut r, &format!(r#"{{"id":"recipe","args":{{"name":"Plate","at":[{x},0]}}}}"#)).unwrap();
    }
    let parts: Vec<_> = r.pad.book().parts.iter().map(|p| (&*p.def.name, p.id(), p.def.with.clone())).collect();
    let cut = |n: usize| vec![With { by: By::Cut, part: parts[n].1.clone(), kept: false }];
    assert_eq!(parts.iter().map(|(name, ..)| *name).collect::<Vec<_>>(), ["Plate", "Core", "Plate", "Core"]);
    assert_eq!((&parts[0].2, &parts[2].2), (&cut(1), &cut(3)));
}

/// What it draws on a plane of its own goes to the place with that plane, a solid and its line to the same bits.
#[test]
fn a_recipe_draws_on_a_plane_of_its_own() {
    let steps = r#"[
        {"row":"box","args":{"corners":[[0,0],[1000,1000]],"height":200,"name":"Foot"}},
        {"row":"work_plane","args":{"positions":[[500,0,0]],"normal":"x","name":"Side"}},
        {"row":"rectangle","args":{"corners":[[0,200],[100,900]]},"sheet":"step:1"},
        {"row":"extrude","args":{"outline":"step:2","depth":50,"name":"Fin"},"sheet":"step:1"}]"#;
    let made = |args: &str| {
        let mut r = rig();
        keep(&mut r, "Fin", steps, "[]").unwrap();
        send(&mut r, &format!(r#"{{"id":"recipe","args":{{"name":"Fin"{args}}}}}"#)).unwrap();
        let book = r.pad.book();
        let side = book.sheets.iter().find(|s| s.head.name == "Side").unwrap();
        let Anchor::View { frame, .. } = side.head.anchor else { panic!("no plane") };
        let fin = book.parts.iter().find(|p| &*p.def.name == "Fin").unwrap();
        assert_eq!((&fin.def.of, fin.def.places[0].pose.frame), (&side.id(), frame), "{args}");
        let origin = frame.to_world(Point2::ORIGIN).unwrap();
        [origin.x, origin.y, origin.z].map(|x| x.round() + 0.0)
    };
    assert_eq!(made(""), [500.0, 0.0, 0.0]);
    assert_eq!(made(r#","at":[4000,0],"rise":300"#), [4500.0, 0.0, 300.0]);
    assert_eq!(made(r#","at":[4000,0],"degrees":90"#), [4000.0, 500.0, 0.0]);
    made(r#","at":[4000,-700],"degrees":31"#);
}

/// What it draws on a view that every project has cannot go along, for that view stays: the proposal says so.
#[test]
fn a_recipe_tells_what_stays_behind() {
    let steps = r#"[
        {"row":"line","args":{"refs":[[0,0],[2000,0]]}},
        {"row":"line","args":{"refs":[[0,0],[2000,0]]}},
        {"row":"rotate","args":{"items":["step:1"],"axis_points":[[0,0,0],[1000,0,0]],"degrees":90}}]"#;
    let mut r = rig();
    keep(&mut r, "Frame", steps, "[]").unwrap();
    for (at, behind) in [("[0,0]", false), ("[4000,0]", true)] {
        propose(&mut r, &format!(r#"{{"id":"recipe","args":{{"name":"Frame","at":{at}}}}}"#)).unwrap();
        let asked = r.pad.proposal().unwrap();
        // The line that is turned is its own: no person is asked whether it may leave the plan.
        assert!(!asked.deletes());
        let said = json::to_string(asked);
        assert_eq!(said.contains("the line on Front stays where the steps draw it"), behind, "{said}");
    }
}

/// One that is changed since may no longer have what another asks of it, and the run says which and what.
#[test]
fn a_recipe_says_what_the_one_in_it_has_lost() {
    let mut r = rig();
    keep(&mut r, "Bay", BAY, VARIES).unwrap();
    let pair = r#"[{"row":"recipe","args":{"name":"Bay","values":[{"name":"span","to":2000}]}}]"#;
    keep(&mut r, "Pair", pair, "[]").unwrap();
    keep(&mut r, "Bay", BAY, "[]").unwrap();
    let why = send(&mut r, r#"{"id":"recipe","args":{"name":"Pair"}}"#).unwrap_err();
    assert!(why.contains("Pair: step 0, recipe") && why.contains("span"), "{why}");
}

/// In one call it is kept and run: the steps in it name their own, not those of the call.
#[test]
fn a_recipe_is_kept_and_run_in_one_call() {
    let mut r = rig();
    let keep = format!(r#"{{"id":"keep_recipe","args":{{"name":"Bay","steps":{BAY},"varies":{VARIES}}}"#);
    send(&mut r, &format!(r#"{keep},"then":[{{"id":"recipe","args":{{"name":"Bay","at":[9000,0]}}}}]}}"#)).unwrap();
    assert_eq!((r.pad.book().live_recipes().count(), solids(&r).len()), (1, 3));
}

/// It is tried at the ends of each value before it is kept, and what fails there is said.
#[test]
fn a_recipe_that_cannot_be_made_is_not_kept() {
    let mut r = rig();
    for (steps, varies, why) in [
        (r#"[{"row":"no_such","args":{}}]"#, "[]", "no_such"),
        (r#"[{"row":"recipe","args":{"name":"Gone"}}]"#, "[]", "Gone"),
        (BAY, r#"[{"name":"high","goes":[{"step":1,"at":"deep"}]}]"#, "drawn"),
        (BAY, r#"[{"name":"high","drawn":5,"goes":[{"step":1,"at":"deep"}]}]"#, "`deep` of step 1"),
        (BAY, r#"[{"name":"high","most":-1,"goes":[{"step":1,"at":"depth"}]}]"#, "the range of high"),
        (BAY, r#"[{"name":"high","least":0,"goes":[{"step":1,"at":"depth"}]}]"#, "with high 0"),
    ] {
        let said = keep(&mut r, "Bay", steps, varies).unwrap_err();
        assert!(said.contains(why), "{said}");
        assert_eq!(r.pad.book().live_recipes().count(), 0);
    }
}

#[test]
fn a_run_says_what_it_has_when_a_name_or_a_number_is_wrong() {
    let mut r = rig();
    let run = |r: &mut Rig, args: &str| send(r, &format!(r#"{{"id":"recipe","args":{args}}}"#)).unwrap_err();
    assert!(run(&mut r, r#"{"name":"Bay"}"#).contains("the project has none"));
    keep(&mut r, "Bay", BAY, VARIES).unwrap();
    assert!(run(&mut r, r#"{"name":"Roof"}"#).contains("there are Bay"));
    assert!(run(&mut r, r#"{"name":"Bay","values":[{"name":"width","to":9}]}"#).contains("it has span, height"));
    assert!(run(&mut r, r#"{"name":"Bay","values":[{"name":"span","to":9000}]}"#).contains("6000"));
}

/// Kept again under its name it is changed in what is given, and what it made stays; removed, that stays too.
#[test]
fn a_recipe_is_changed_and_removed_by_its_name() {
    let mut r = rig();
    keep(&mut r, "Bay", BAY, VARIES).unwrap();
    send(&mut r, r#"{"id":"recipe","args":{"name":"Bay"}}"#).unwrap();
    let made = solids(&r);
    send(&mut r, r#"{"id":"keep_recipe","args":{"name":"Bay","text":"Two posts and a beam.","base":[50,50]}}"#)
        .unwrap();
    let def = r.pad.book().live_recipes().next().unwrap().def.clone();
    assert_eq!((&*def.text, def.base.x, def.steps.len(), def.varies.len()), ("Two posts and a beam.", 50.0, 5, 2));
    send(&mut r, r#"{"id":"keep_recipe","args":{"name":"Bay","remove":true}}"#).unwrap();
    assert_eq!((r.pad.book().live_recipes().count(), solids(&r)), (0, made));
}
