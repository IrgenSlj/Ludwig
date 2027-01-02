//! The keys that fit what is chosen (V246): a click of the wheel, or two fingers tapped on glass, opens them; a quick click of the right
//! button takes the last command at once (V438).
//! Each key that shows changes something, the last command is on top, and the letters stand beside the names.

use crate::rig::Rig;
use crate::rig::framed::{commit, framed, sid};
use crate::rig::p;
use ludwig_book::edit::Edit;
use ludwig_book::layer::{LayerDef, LayerId, Own};
use ludwig_book::model::{Body, ItemId, Path};
use ludwig_drafting::refs::TOL;
use ludwig_plane::path::{Path as PlanePath, Span};
use ludwig_sketchbook::pad::FitsView;

/// a and b meet at a corner; c stands alone, on the layer Walls.
fn rig() -> Rig {
    let mut r = framed();
    let pen = r.pad.style().pen;
    let walls = LayerId("Walls".into());
    let mut edits = vec![Edit::AddLayer { id: walls.clone(), def: LayerDef::new("Walls".into()) }];
    for (id, from, to) in [
        ("a", p(0.0, 0.0), p(0.0, 500.0)),
        ("b", p(0.0, 500.0), p(600.0, 500.0)),
        ("c", p(900.0, 0.0), p(900.0, 500.0)),
    ] {
        let body = Body::Path(Path::new(PlanePath::new(from, &[Span::Line { to }], TOL).unwrap(), 1.0));
        edits.push(Edit::Add { sheet: sid("sill"), id: ItemId(id.into()), pen, layer: None, body });
    }
    edits.push(Edit::Lay { sheet: sid("sill"), id: ItemId("c".into()), layer: Some(walls), own: Own::default() });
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

fn choose(r: &mut Rig, of: &[(f64, f64)]) {
    for (i, &(x, y)) in of.iter().enumerate() {
        r.mods.shift = i > 0;
        r.pick(p(x, y));
    }
    r.mods.shift = false;
}

const A: (f64, f64) = (0.0, 200.0);
const B: (f64, f64) = (300.0, 500.0);
const C: (f64, f64) = (900.0, 200.0);
const BESIDE: (f64, f64) = (450.0, 200.0);

fn click(r: &mut Rig, (x, y): (f64, f64)) -> Option<FitsView> {
    let at = r.pad.viewport().to_screen(p(x, y));
    r.right_at(at, 0.0);
    r.pad.chrome().fits
}

/// What can be pressed: the keys of the groups that are not grey, then those after them.
fn ids(fits: &FitsView) -> Vec<&'static str> {
    let of_groups = fits.groups.iter().flat_map(|g| g.keys.iter().map(|k| k.id).filter(|id| !g.idle.contains(id)));
    of_groups.chain(fits.keys.iter().map(|k| k.id)).collect()
}

fn names(fits: &FitsView) -> Vec<&'static str> {
    fits.groups.iter().map(|g| g.name).collect()
}

fn count(r: &Rig) -> usize {
    r.drawn().len()
}

#[test]
fn only_what_changes_something_has_a_key() {
    let mut r = rig();
    let show = ["hide", "lock", "hide_others", "lock_others"];
    let end = ["to_front", "to_back", "choose", "delete", "properties"];
    choose(&mut r, &[A, B]);
    let two = wheel(&mut r, BESIDE).unwrap();
    assert_eq!(two.chosen, 2, "beside everything the choice stays");
    assert_eq!(ids(&two), [&show[..], &["put_on_layer", "group", "make_block", "join"], &end].concat());
    // The ends of these do not meet, and one of them lies on a layer.
    choose(&mut r, &[A, C]);
    let apart = wheel(&mut r, BESIDE).unwrap();
    // The project has one layer, so to set it alone changes nothing.
    let layer = ["put_on_layer", "work_on_layer", "hide_layer", "lock_layer"];
    assert_eq!(ids(&apart), [&show[..], &layer, &["group", "make_block"], &end].concat());
    assert_eq!((names(&two), names(&apart)), (vec!["Show", "Layer", "Together"], vec!["Show", "Layer", "Together"]));
    let all = |fits: &FitsView| fits.groups.iter().map(|g| g.keys.len()).collect::<Vec<_>>();
    assert_eq!(all(&two), all(&apart), "a key that does nothing is grey, and none moves");
    r.cmd(r#"{"do":"run","id":"group"}"#);
    assert_eq!(r.pad.chrome().fits, None, "a command puts the keys away");
    let tied = wheel(&mut r, BESIDE).unwrap();
    let tied = ids(&tied);
    assert!(tied.contains(&"ungroup") && !tied.contains(&"group"), "one group is not tied again");
}

/// All that is on the same layer, of the same kind or of the same material is a key away, and grey where that is no more (V621).
#[test]
fn all_that_is_like_what_is_chosen_is_a_key_away() {
    let same = |fits: &FitsView| {
        let of = fits.same.as_ref().unwrap();
        let ids: Vec<_> = of.keys.iter().map(|k| k.id).filter(|id| !of.idle.contains(id)).collect();
        (of.keys.len(), ids)
    };
    let mut r = rig();
    assert_eq!(wheel(&mut r, BESIDE).unwrap().same, None, "nothing is chosen");
    choose(&mut r, &[C]);
    let alone = wheel(&mut r, BESIDE).unwrap();
    assert_eq!(same(&alone), (3, vec!["same_type"]), "no other lies on its layer");
    choose(&mut r, &[A]);
    assert_eq!(same(&wheel(&mut r, BESIDE).unwrap()), (3, vec!["same_layer", "same_type"]));
    r.cmd(r#"{"do":"run","id":"same_layer"}"#);
    assert_eq!(r.pad.chrome().status.selected, 2, "a and b lie on none");
    r.cmd(r#"{"do":"run","id":"same_type"}"#);
    assert_eq!(r.pad.chrome().status.selected, 3, "all are lines");
    let was = r.pad.book().clone();
    r.cmd(r#"{"do":"run","id":"same_material"}"#);
    assert_eq!(
        (r.pad.chrome().status.selected, *r.pad.book() == was),
        (3, true),
        "none has a material: nothing else is chosen"
    );
}

/// What is hidden or locked is turned about from there only where something is: else it would hide all there is.
#[test]
fn what_is_hidden_is_swapped_from_the_window() {
    let mut r = rig();
    choose(&mut r, &[A]);
    let first = wheel(&mut r, BESIDE).unwrap();
    let top: Vec<_> = first.groups[0].keys.iter().take(4).map(|k| k.id).collect();
    assert_eq!(top, ["hide", "swap_hidden", "lock", "swap_locked"], "on top");
    assert_eq!(first.groups[0].idle, ["swap_hidden", "swap_locked", "show_all", "unlock_all"]);
    r.cmd(r#"{"do":"run","id":"hide"}"#);
    r.cmd(r#"{"do":"run","id":"swap_hidden"}"#);
    let hidden = |id: &str| r.drawn().iter().find(|i| i.meta.id == id).unwrap().mark.off.hidden;
    assert_eq!(["a", "b", "c"].map(hidden), [false, true, true]);
}

/// What is out of sight cannot be chosen: with nothing chosen the window has what brings it back (V557).
#[test]
fn what_is_hidden_comes_back_from_the_window_with_nothing_chosen() {
    let mut r = rig();
    let none = wheel(&mut r, BESIDE).unwrap();
    assert!(none.groups.is_empty(), "nothing is hidden or locked: {:?}", names(&none));
    choose(&mut r, &[A]);
    r.cmd(r#"{"do":"run","id":"hide"}"#);
    let shown = wheel(&mut r, BESIDE).unwrap();
    assert_eq!((shown.chosen, names(&shown), ids(&shown)), (0, vec!["Show"], vec!["swap_hidden", "show_all"]));
    r.cmd(r#"{"do":"run","id":"show_all"}"#);
    assert!(r.pad.book().sheets.iter().flat_map(|s| s.live()).all(|i| !i.mark.off.hidden));
    choose(&mut r, &[A]);
    r.cmd(r#"{"do":"run","id":"hide_others"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    let back = ids(&wheel(&mut r, BESIDE).unwrap());
    assert_eq!(back, ["swap_hidden", "hide_others", "show_all"], "the same again brings the others back");
}

/// Each key that is not grey does what its command does, for lines, a group and a solid, on a drawing and in 3D.
#[test]
fn each_key_of_the_groups_changes_something_and_a_grey_one_nothing() {
    let solid = |r: &mut Rig| {
        r.cmd(r#"{"do":"row","id":"rectangle","sheet":"sill","args":{"corners":[[0,1000],[400,1400]]}}"#);
        let outline = r.drawn().pop().unwrap().meta.id;
        r.cmd(&format!(r#"{{"do":"row","id":"extrude","sheet":"sill","args":{{"outline":"{outline}","depth":300,"holes":[],"name":"Block"}}}}"#));
        let part = r.pad.book().parts.last().unwrap().meta.id.clone();
        r.in_3d();
        r.cmd(&format!(r#"{{"do":"part","part":"{part}"}}"#));
    };
    type Case<'a> = (&'a str, &'a dyn Fn(&mut Rig));
    let cases: [Case; 4] = [
        ("a line", &|r| choose(r, &[A])),
        ("a line on a layer", &|r| choose(r, &[C])),
        ("a group", &|r| {
            choose(r, &[A, B]);
            r.cmd(r#"{"do":"run","id":"group"}"#);
        }),
        ("a solid", &solid),
    ];
    for (of, make) in cases {
        let fresh = || {
            let mut r = rig();
            make(&mut r);
            r.cmd(r#"{"do":"aside","at":[300,200],"wheel":true}"#);
            r
        };
        let fits = fresh().pad.chrome().fits.unwrap();
        assert!(names(&fits).starts_with(&["Show"]), "{of}");
        for (group, key) in fits.groups.iter().flat_map(|g| g.keys.iter().map(move |k| (g, k.id))) {
            // These ask where, or which layer; and with nothing hidden to swap would hide all.
            if ["make_block", "put_on_layer", "work_on_layer", "swap_hidden", "swap_locked"].contains(&key) {
                continue;
            }
            let mut r = fresh();
            let was = r.pad.book().clone();
            r.cmd(&format!(r#"{{"do":"run","id":"{key}"}}"#));
            assert_eq!(*r.pad.book() != was, !group.idle.contains(&key), "{key} over {of}");
        }
    }
}

/// Properties and Choose by are a key away from what is chosen (V289), and say their shortcut; open already, they have no key
/// there, which would shut them.
#[test]
fn what_is_chosen_goes_on_to_its_windows() {
    let mut r = rig();
    choose(&mut r, &[A, B]);
    let fits = wheel(&mut r, BESIDE).unwrap();
    let by = |id: &str| fits.keys.iter().find(|k| k.id == id).map(|k| k.by.clone());
    assert_eq!((by("properties").as_deref(), by("choose").as_deref()), (Some("Ctrl 1"), Some("Ctrl 2")));
    for id in ["choose", "properties"] {
        r.cmd(&format!(r#"{{"do":"run","id":"{id}"}}"#));
        assert!(!ids(&wheel(&mut r, BESIDE).unwrap()).contains(&id), "{id} is open");
    }
    let now = r.pad.chrome();
    assert!(now.properties && now.choose.is_some());
}

/// A copy of a block is one already: it is taken apart, not made one again.
#[test]
fn a_block_is_made_of_things_and_a_copy_is_taken_apart() {
    let mut r = rig();
    choose(&mut r, &[A, B]);
    r.cmd(r#"{"do":"run","id":"make_block"}"#);
    r.pick(p(0.0, 0.0));
    r.cmd(r#"{"do":"cancel"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    choose(&mut r, &[A]);
    let copy = ids(&wheel(&mut r, BESIDE).unwrap());
    assert!(copy.contains(&"take_apart") && !copy.contains(&"make_block"), "{copy:?}");
}

#[test]
fn each_key_does_what_it_says() {
    for (key, left) in [("join", 2), ("group", 3), ("to_front", 3), ("to_back", 3), ("delete", 1)] {
        let mut r = rig();
        choose(&mut r, &[A, B]);
        assert!(ids(&wheel(&mut r, BESIDE).unwrap()).contains(&key));
        let was = r.pad.book().clone();
        r.cmd(&format!(r#"{{"do":"run","id":"{key}"}}"#));
        assert!(*r.pad.book() != was, "{key} changes something");
        assert_eq!(count(&r), left, "{key}");
    }
}

#[test]
fn trying_keeps_nothing() {
    let mut r = rig();
    choose(&mut r, &[A, B]);
    r.cmd(r#"{"do":"run","id":"group"}"#);
    let was = r.pad.book().clone();
    wheel(&mut r, BESIDE).unwrap();
    assert!(*r.pad.book() == was);
    r.cmd(r#"{"do":"undo"}"#);
    assert!(*r.pad.book() != was, "and is no step to undo");
}

#[test]
fn two_fingers_on_something_else_choose_it() {
    let mut r = rig();
    choose(&mut r, &[A, B]);
    let one = fingers(&mut r, C).unwrap();
    assert_eq!((one.chosen, r.pad.chrome().status.selected), (1, 1));
    assert!(!ids(&one).contains(&"join") && !ids(&one).contains(&"group"), "one thing alone");
    choose(&mut r, &[A, B]);
    assert_eq!(fingers(&mut r, A).unwrap().chosen, 2, "one that is chosen keeps the others");
}

#[test]
fn the_last_command_is_on_top_and_escape_puts_them_away() {
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"polyline"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    choose(&mut r, &[A]);
    let fits = wheel(&mut r, BESIDE).unwrap();
    let again = fits.again.unwrap();
    assert_eq!((again.id, again.by.as_str(), fits.chosen), ("polyline", "P", 1));
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!((r.pad.chrome().fits, r.pad.chrome().tool), (None, "select"));
}

/// The wheel clicked there, which brings the window.
fn wheel(r: &mut Rig, (x, y): (f64, f64)) -> Option<FitsView> {
    let at = r.pad.viewport().to_screen(p(x, y));
    r.cmd(&format!(r#"{{"do":"aside","at":[{},{}],"wheel":true}}"#, at.x, at.y));
    r.pad.chrome().fits
}

/// Two fingers tapped there.
fn fingers(r: &mut Rig, (x, y): (f64, f64)) -> Option<FitsView> {
    r.two_fingers(r.pad.viewport().to_screen(p(x, y)));
    r.pad.chrome().fits
}

/// Whatever is chosen, a right click is the last command again, and that has what is chosen: beside it, on it and over something else,
/// on a drawing and in 3D (V438). It opens no window.
#[test]
fn with_something_chosen_a_right_click_takes_the_last_command_on_it() {
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"move"}"#);
    for place in [BESIDE, A, C] {
        for _ in 0..2 {
            r.cmd(r#"{"do":"cancel"}"#);
        }
        choose(&mut r, &[A, B]);
        assert_eq!(click(&mut r, place), None, "{place:?}");
        assert_eq!((r.pad.chrome().tool, r.pad.chrome().status.selected), ("move", 2), "{place:?}");
    }
    let mut r = rig();
    r.cmd(r#"{"do":"row","id":"rectangle","sheet":"sill","args":{"corners":[[0,1000],[400,1400]]}}"#);
    let outline = r.drawn().pop().unwrap().meta.id;
    r.cmd(&format!(r#"{{"do":"row","id":"extrude","sheet":"sill","args":{{"outline":"{outline}","depth":300,"holes":[],"name":"Block"}}}}"#));
    let part = r.pad.book().parts.last().unwrap().meta.id.clone();
    r.in_3d();
    r.cmd(r#"{"do":"pick","tool":"move"}"#);
    for _ in 0..2 {
        r.cmd(r#"{"do":"cancel"}"#);
    }
    r.cmd(&format!(r#"{{"do":"part","part":"{part}"}}"#));
    r.cmd(&format!(r#"{{"do":"aside","at":[300,200],"on":{{"part":"{part}"}}}}"#));
    let now = r.pad.chrome();
    assert_eq!((now.tool, now.solids.len(), now.fits), ("move", 1, None));
}

/// With nothing chosen a right click is the last command again, in 2D and in 3D and also over a thing (V418). Two fingers on glass, which
/// has no wheel, bring the window there.
#[test]
fn with_nothing_chosen_a_right_click_takes_the_last_command() {
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"polyline"}"#);
    for place in [BESIDE, A] {
        r.cmd(r#"{"do":"pick","tool":"select"}"#);
        assert_eq!(click(&mut r, place), None);
        assert_eq!((r.pad.chrome().tool, r.pad.chrome().status.selected), ("polyline", 0));
        assert_eq!(click(&mut r, place), None);
        assert_eq!(r.pad.chrome().tool, "select", "and the next one leaves it");
    }
    r.in_3d();
    r.cmd(r#"{"do":"pick","tool":"box"}"#);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.cmd(r#"{"do":"aside","at":[300,200],"fingers":true}"#);
    assert_eq!((r.pad.chrome().tool, r.pad.chrome().fits.map(|f| f.chosen)), ("select", Some(0)));
    r.cmd(r#"{"do":"aside"}"#);
    r.cmd(r#"{"do":"aside","at":[300,200]}"#);
    assert_eq!((r.pad.chrome().tool, r.pad.chrome().fits), ("box", None));
}

#[test]
fn the_space_bar_takes_the_last_command_on_what_is_chosen() {
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"move"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    choose(&mut r, &[A, B]);
    r.cmd(r#"{"do":"again"}"#);
    let now = r.pad.chrome();
    assert_eq!((now.tool, now.status.selected), ("move", 2));
}

/// Sketch is drawn in by hand: there a click with nothing chosen goes on with the last tool at once (V149).
#[test]
fn in_sketch_the_last_tool_comes_back_and_the_wheel_has_the_keys() {
    let mut r = rig();
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    r.cmd(r#"{"do":"pick","tool":"pen"}"#);
    assert!(click(&mut r, BESIDE).is_none());
    assert_eq!(r.pad.chrome().tool, "select", "it puts the tool down");
    assert!(click(&mut r, BESIDE).is_none());
    assert_eq!(r.pad.chrome().tool, "pen");
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    choose(&mut r, &[A]);
    assert!(ids(&wheel(&mut r, BESIDE).expect("keys for what is chosen")).contains(&"delete"));
    r.cmd(r#"{"do":"cancel"}"#);
    assert!(click(&mut r, BESIDE).is_none());
    assert_eq!(r.pad.chrome().tool, "pen", "a right click is the last tool there too (V438)");
}

#[test]
fn two_fingers_open_them_too() {
    let mut r = rig();
    choose(&mut r, &[A, B]);
    let at = r.pad.viewport().to_screen(p(BESIDE.0, BESIDE.1));
    r.two_fingers(at);
    assert_eq!(r.pad.chrome().fits.unwrap().chosen, 2);
    assert_eq!(r.pad.chrome().values_at, None);
}

/// The wheel clicked at a place: the usual commands of the mode and the latest ones, whatever is in hand, and that stays (V393).
#[test]
fn the_wheel_brings_the_usual_commands_and_the_latest_ones() {
    let ids = |v: &[ludwig_sketchbook::pad::EntryView]| v.iter().map(|e| e.id).collect::<Vec<_>>();
    let wheel = |r: &mut Rig| {
        r.cmd(r#"{"do":"aside","at":[300,200],"wheel":true}"#);
        r.pad.chrome().fits.expect("the wheel opens it")
    };
    let mut r = rig();
    for tool in ["hatch", "text", "hatch", "circle", "measure"] {
        r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
    }
    let shown = wheel(&mut r);
    assert_eq!(shown.at, [300.0, 200.0]);
    assert!(ids(&shown.usual).starts_with(&["line", "rectangle", "circle"]), "{:?}", ids(&shown.usual));
    assert_eq!(shown.usual.len(), 24);
    assert!(ids(&shown.usual).ends_with(&["layer_alone", "show_layers"]), "groups, blocks and layers too (V396)");
    assert_eq!(shown.again.map(|e| e.id), Some("measure"));
    assert_eq!(ids(&shown.latest), ["hatch", "text"], "each once, and none that stands above");
    assert_eq!(r.pad.chrome().current, "measure", "what is in hand stays");
    r.in_3d();
    let solid = wheel(&mut r);
    assert!(ids(&solid.usual).starts_with(&["box", "cylinder"]), "{:?}", ids(&solid.usual));
}

/// Two fingers beside everything bring the same, as glass has no wheel; over what is chosen they bring what fits that alone.
#[test]
fn with_nothing_chosen_two_fingers_bring_the_same_as_the_wheel() {
    let mut r = rig();
    r.two_fingers(r.pad.viewport().to_screen(p(450.0, -2000.0))); // out of a finger's reach of them all
    let beside = r.pad.chrome().fits.expect("the usual commands");
    assert_eq!((beside.chosen, beside.usual.len()), (0, 24));
    choose(&mut r, &[A]);
    let on = fingers(&mut r, A).expect("the keys that fit");
    assert_eq!((on.chosen, on.usual.len(), on.latest.len()), (1, 0, 0));
}

/// The window is the person's own in each mode, and comes back with the settings (2.16, V402).
#[test]
fn the_window_has_the_commands_that_were_put_in_it() {
    fn usual(r: &mut Rig) -> Vec<&'static str> {
        r.cmd(r#"{"do":"aside","at":[300,200],"wheel":true}"#);
        let shown = r.pad.chrome().fits.expect("the wheel opens it");
        shown.usual.iter().map(|e| e.id).collect()
    }
    let mut r = rig();
    let before = usual(&mut r);
    r.cmd(r#"{"do":"own_key","id":"rectangle","on":false}"#);
    r.cmd(r#"{"do":"own_key","id":"hatch"}"#);
    let mine: Vec<_> = before.iter().copied().filter(|id| *id != "rectangle").chain(["hatch"]).collect();
    assert!(r.pad.chrome().fits.is_some(), "it stays open while it is changed");
    assert_eq!(usual(&mut r), mine);
    let add = |r: &mut Rig, id: &str| {
        let text = format!(r#"{{"do":"own_key","id":"{id}"}}"#);
        r.pad.command(ludwig_book::json::from_str(&text).unwrap())
    };
    assert!(add(&mut r, "offset").is_ok() && add(&mut r, "no_such").is_err());
    assert_eq!(usual(&mut r), mine, "one that is there stays where it is, and what is refused changes nothing");
    let prefs = ludwig_book::json::to_string(&r.pad.chrome().prefs);
    r.in_3d();
    assert!(usual(&mut r).starts_with(&["box", "cylinder"]), "another mode keeps its own");
    let mut again = rig();
    again.cmd(&format!(r#"{{"do":"prefs","prefs":{prefs}}}"#));
    again.cmd(r#"{"do":"mode","mode":"design"}"#);
    assert_eq!(usual(&mut again), mine);
    let more: Vec<_> = ludwig_ops::table::all().filter(|c| !mine.contains(&c.id)).collect();
    let took = more.iter().filter(|c| add(&mut again, c.id).is_ok()).count();
    assert!(took == 12 && more.len() > 12, "36 are the most: {took} of {}", more.len());
    again.cmd(r#"{"do":"own_key"}"#);
    assert_eq!(usual(&mut again), before);
}

/// While a tool looks for a place the window has the snaps; one of them holds for that place and no longer (2.16, V402).
#[test]
fn a_snap_from_the_window_holds_for_one_place() {
    let mut r = rig();
    let assist = r.pad.chrome().assist.now;
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    r.hover(p(BESIDE.0, BESIDE.1));
    r.cmd(r#"{"do":"aside","at":[300,200],"wheel":true}"#);
    let shown = r.pad.chrome().fits.expect("the wheel opens it");
    assert_eq!((shown.snaps.len(), shown.usual.len()), (9, 0));
    r.cmd(r#"{"do":"once","kind":"middle"}"#);
    assert!(r.pad.chrome().fits.is_none(), "chosen, it goes");
    assert!(r.pad.chrome().talk.wants.contains("Middle"));
    // By an end of a there is no middle: the press takes nothing, and the snap still waits.
    r.pick(p(0.0, 0.0));
    assert!(r.pad.chrome().notice.is_some_and(|n| n.text.contains("Middle")));
    r.pick(p(0.0, 250.0));
    assert!(!r.pad.chrome().talk.wants.contains("Middle"), "one place, and it is over");
    r.pick(p(600.0, 500.0));
    r.cmd(r#"{"do":"finish"}"#);
    let line = r.drawn().pop().expect("a line");
    let drawn = crate::rig::path(&line);
    assert_eq!((drawn.start(), drawn.end()), (p(0.0, 250.0), p(600.0, 500.0)));
    assert_eq!(r.pad.chrome().assist.now, assist, "what is on in Assist stays");
}

/// None is no snap at all, for one place; Escape lets a snap go before the tool.
#[test]
fn a_place_can_be_taken_beside_an_end_with_no_snap() {
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    r.cmd(r#"{"do":"once","kind":"none"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!(r.pad.chrome().current, "line", "Escape lets go of the snap alone");
    r.pick(p(0.0, 0.0));
    r.cmd(r#"{"do":"once","kind":"none"}"#);
    r.pick(p(600.0, 500.0));
    r.cmd(r#"{"do":"finish"}"#);
    let line = r.drawn().pop().expect("a line");
    let drawn = crate::rig::path(&line);
    assert_eq!(drawn.start(), p(0.0, 0.0), "drawn to the end of a");
    assert_ne!(drawn.end(), p(600.0, 500.0), "where the pointer was, two px off the end of b");
}
