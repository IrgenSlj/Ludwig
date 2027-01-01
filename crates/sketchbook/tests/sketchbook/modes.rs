//! The pad's modes (`ludwig_ops::modes`): which keys show, whose entry a row takes, and what the prefs keep.

use crate::rig::Rig;
use ludwig_book::json;
use ludwig_ops::table;
use ludwig_sketchbook::pad::ModeState;
use ludwig_sketchbook::tool::catalogue::{Catalogue, Control, Entry, Kind, Plug};
use ludwig_sketchbook::tool::{Freehand, Tool};

fn freehand() -> Box<dyn Tool> {
    Box::new(Freehand::new())
}

/// A host that brings its own line, polyline and (section) hatch.
static HOST: [Entry; 3] = [
    Entry {
        id: "line",
        cmd: &table::shared::LINE,
        name: "Line",
        kind: Kind::Plug(Plug { id: "host_line", make: freehand, controls: &[Control::Size], makes: None, call: None }),
        medium: None,
    },
    Entry {
        id: "polyline",
        cmd: &table::ludwig::POLYLINE,
        name: "Polyline",
        kind: Kind::Plug(Plug {
            id: "host_polyline",
            make: freehand,
            controls: &[Control::Size],
            makes: None,
            call: None,
        }),
        medium: None,
    },
    Entry {
        id: "hatch",
        cmd: &table::shared::HATCH,
        name: "Hatch",
        kind: Kind::Plug(Plug { id: "host_hatch", make: freehand, controls: &[], makes: None, call: None }),
        medium: None,
    },
];

fn modes(r: &Rig) -> Vec<(&'static str, bool, ModeState)> {
    r.pad.chrome().modes.iter().map(|m| (m.id, m.on, m.state)).collect()
}

fn groups(r: &Rig) -> Vec<&'static str> {
    r.pad.chrome().groups.iter().map(|g| g.id).collect()
}

fn try_cmd(r: &mut Rig, line: &str) -> bool {
    r.pad.command(json::from_str(line).unwrap()).is_ok()
}

#[test]
fn a_pad_without_a_host_sketches_alone() {
    let mut r = Rig::new();
    assert_eq!(modes(&r), [], "nothing here draws exactly, and one mode needs no switch");
    assert_eq!(groups(&r), ["select", "draw", "shapes", "rub", "instruments", "notes", "craft"]);
    assert!(!try_cmd(&mut r, r#"{"do":"mode","mode":"design"}"#), "2D needs the tools that draw exactly");
    assert!(!try_cmd(&mut r, r#"{"do":"mode","mode":"3d"}"#), "the pad offers no 3D");
    assert_eq!(r.pad.chrome().current, "pencil", "the pad stays in Sketch");
}

#[test]
fn a_hosted_pad_designs_and_the_mode_says_whose_hatch_a_tap_takes() {
    let mut r = Rig::with(Catalogue::with(&HOST));
    let ready = ModeState::Ready;
    assert_eq!(modes(&r), [("sketch", false, ready), ("design", true, ready)]);
    assert_eq!(groups(&r), ["select", "lines", "annotate", "more"], "a group shows when the host brings a row");
    let c = r.pad.chrome();
    assert_eq!((c.current, c.group), ("line", Some("lines")), "a hosted pad starts with Design's first line tool");
    let used = |r: &Rig, id: &str| r.pad.chrome().groups.iter().find(|g| g.id == id).unwrap().used;
    assert!(!used(&r, "annotate"), "a group's key shows its own icon until one of its tools is picked");
    // The host's hatch has no value keys; the pad's hand hatch has its pattern's.
    r.cmd(r#"{"do":"pick","tool":"hatch"}"#);
    let c = r.pad.chrome();
    assert_eq!(
        (c.current, c.group, c.controls.is_empty()),
        ("hatch", Some("annotate"), true),
        "Design hatches a section"
    );
    assert!(used(&r, "annotate"));
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    r.cmd(r#"{"do":"pick","tool":"hatch"}"#);
    let c = r.pad.chrome();
    assert_eq!((c.current, c.group, c.controls.is_empty()), ("hatch", Some("notes"), false), "Sketch hatches by hand");
    assert!(c.groups.iter().any(|g| g.id == "draw") && !c.groups.iter().any(|g| g.id == "lines"));
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    r.cmd(r#"{"do":"pick","tool":"marker"}"#);
    assert_eq!(r.pad.chrome().current, "marker", "a pick by name still finds a tool the rail doesn't show");
}

/// Sketch draws by hand and exactly (V272): the media beside the exact shapes.
#[test]
fn sketch_draws_by_hand_and_exactly() {
    let mut r = Rig::with(Catalogue::with(&HOST));
    let exact = r.pad.chrome().controls;
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    let c = r.pad.chrome();
    assert_eq!((c.current, c.group), ("pencil", Some("draw")), "a sketch begins with the pencil");
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    let c = r.pad.chrome();
    assert_eq!((c.current, c.group, c.controls), ("line", Some("shapes"), exact), "the exact line, not the hand's");
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    assert_eq!(r.pad.chrome().group, Some("lines"), "the same line under 2D's key");
    // Left in Art, a mode that Sketch took in, it opens in Sketch with its pen in hand.
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    r.cmd(r#"{"do":"pick","tool":"marker"}"#);
    let prefs = json::to_string(&r.pad.chrome().prefs);
    let mut next = Rig::with(Catalogue::with(&HOST));
    next.cmd(&format!(r#"{{"do":"prefs","prefs":{}}}"#, prefs.replacen(r#""mode":"sketch""#, r#""mode":"art""#, 1)));
    let c = next.pad.chrome();
    assert_eq!((c.modes[0].on, c.current), (true, "marker"));
}

/// A tool two of our modes list under different keys shows under one in a mode of one's own.
#[test]
fn a_tool_has_one_key_in_a_mode_of_ones_own() {
    let mut r = Rig::with(Catalogue::with(&HOST));
    let own = r#"[{"name":"Mine","from":"sketch","rows":["pencil","line","polyline"]}]"#;
    r.cmd(&format!(r#"{{"do":"own_modes","modes":{own},"offer":true}}"#));
    r.cmd(r#"{"do":"mode","mode":"own:Mine"}"#);
    assert_eq!(groups(&r), ["draw", "shapes"], "under the key of the mode it started as");
    let offer = r.pad.chrome().offer;
    let times = |id: &str| offer.iter().flat_map(|o| &o.rows).filter(|e| e.id == id).count();
    assert_eq!((times("pencil"), times("line"), times("polyline")), (1, 1, 1));
}

/// Ludwig has all three (V267): Sketch on the same sheets, 2D and 3D.
#[test]
fn ludwig_switches_between_sketch_2d_and_3d() {
    let mut r = Rig::with(Catalogue::with(&HOST));
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    let c = r.pad.chrome();
    let modes: Vec<_> = c.modes.iter().map(|m| (m.id, m.name, m.on)).collect();
    assert_eq!(modes, [("sketch", "Sketch", true), ("design", "2D", false), ("3d", "3D", false)]);
    assert_eq!(c.current, "pencil");
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    assert_eq!(r.pad.chrome().group, Some("lines"), "no pencil off the rail in 2D");
    r.cmd(r#"{"do":"mode","mode":"3d"}"#);
    let three = r.pad.chrome();
    assert_eq!((three.groups.len(), three.current), (2, "select"), "Select and Match alone are keys of 3D here");
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    assert_eq!(r.pad.chrome().current, "pencil", "the pencil comes back to hand");
    assert!(!try_cmd(&mut r, r#"{"do":"program","program":"paint"}"#));
}

/// 3D has the whole window (W1): the drawing waits behind it as it was left. What is selected shows there too, so Escape lets it go (V428).
#[test]
fn the_drawing_waits_behind_3d_as_it_was_left() {
    let mut r = Rig::with(Catalogue::with(&HOST));
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.drag((100.0, 100.0), (200.0, 100.0));
    r.settle();
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.click(150.0, 100.0);
    let (view, chrome) = (*r.pad.viewport(), r.pad.chrome());
    assert_eq!(chrome.status.selected, 1);
    assert!(chrome.keys.iter().any(|k| k.id == "delete"));
    r.cmd(r#"{"do":"in_view","space":true}"#);
    r.cmd(r#"{"do":"mode","mode":"3d"}"#);
    let ids: Vec<_> = r.pad.chrome().keys.iter().map(|k| k.id).collect();
    for id in ["undo", "redo", "save", "open", "full_screen", "present", "zoom_in", "zoom_out", "zoom_fit", "select"] {
        assert!(ids.contains(&id), "{id}");
    }
    assert!(ids.contains(&"delete"), "what is selected shows there, and is deleted there (V453)");
    for id in ["group", "cycle", "larger", "opacity"] {
        assert!(!ids.contains(&id), "{id} acts on what is not in sight");
    }
    r.cmd(r#"{"do":"in_view","space":false}"#);
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    let back = r.pad.chrome();
    assert_eq!((back.current, &back.status), (chrome.current, &chrome.status), "what was selected still is");
    r.cmd(r#"{"do":"in_view","space":true}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!(r.pad.chrome().status.selected, 0);
    assert_eq!(*r.pad.viewport(), view);
    r.cmd(r#"{"do":"run","id":"full_screen"}"#);
    r.cmd(r#"{"do":"mode","mode":"3d"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    assert!(!r.pad.chrome().full, "Escape still leaves full screen");
}

/// A new book opens on paper in the pad, and in Ludwig in the modelling space, its origin in the middle (M1). A
/// book begun is never turned into another, and an emptied one opens as a new one does.
#[test]
fn a_new_book_opens_on_paper_in_the_pad_and_in_the_modelling_space_in_ludwig() {
    let shown = |r: &Rig| {
        let c = r.pad.chrome();
        c.sheets.iter().map(|s| (s.name.clone(), s.figure, s.page)).collect::<Vec<_>>()
    };
    let (paper, plan) = (vec![("Sheet 1".into(), false, true)], vec![("Plan".into(), true, false)]);
    let ludwig = r#"{"do":"program","program":"ludwig"}"#;
    let mut r = Rig::with(Catalogue::with(&HOST));
    assert_eq!(shown(&r), paper);
    let empty = r.pad.book().to_json().replacen(r#"{"id":"sheet-1","#, r#"{"id":"sheet-1","deleted":true,"#, 1);
    assert!(empty.contains("deleted"));
    r.cmd(ludwig);
    assert_eq!(shown(&r), plan);
    let v = *r.pad.viewport();
    assert_eq!(v.to_screen(ludwig_sketchbook::Point2::default()), v.at, "0,0 is in the middle of the window");
    assert!((r.pad.chrome().scale.unwrap() - 50.0).abs() < 1e-9);
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(ludwig);
    assert_eq!(shown(&r), plan, "there is nothing to undo, and it is a plan already");
    let load = |r: &mut Rig, book: &str| {
        r.pad.command(ludwig_sketchbook::pad::Command::Load { book: book.to_owned() }).unwrap();
    };
    load(&mut r, &empty);
    assert_eq!(shown(&r), plan, "a book without a sheet");
    let mut pad = Rig::new();
    load(&mut pad, &empty);
    assert_eq!(shown(&pad), paper);

    let mut begun = Rig::with(Catalogue::with(&HOST));
    begun.drag((100.0, 100.0), (200.0, 100.0));
    begun.cmd(ludwig);
    assert_eq!(shown(&begun), paper, "a book begun stays as it is");
}

#[test]
fn the_prefs_keep_the_mode_and_each_groups_last_entry() {
    let mut r = Rig::with(Catalogue::with(&HOST));
    r.cmd(r#"{"do":"pick","tool":"polyline"}"#);
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    r.cmd(r#"{"do":"pick","tool":"marker"}"#);
    let saved = json::to_string(&r.pad.chrome().prefs);
    let mut next = Rig::with(Catalogue::with(&HOST));
    next.cmd(&format!(r#"{{"do":"prefs","prefs":{saved}}}"#));
    let c = next.pad.chrome();
    assert_eq!((c.modes[0].on, c.current), (true, "marker"));
    next.cmd(r#"{"do":"mode","mode":"design"}"#);
    let lines = next.pad.chrome().groups.into_iter().find(|g| g.id == "lines").unwrap();
    assert_eq!(lines.last, "polyline", "Design's draw key remembers its polyline");
    // The page's first Design: the pad's record, its pencil in hand, comes to the drafting module in Design.
    let pad = Rig::new();
    let mut prefs = pad.pad.chrome().prefs;
    assert_eq!(prefs.tool, "pencil");
    prefs.mode = Some("design".into());
    let mut moved = Rig::with(Catalogue::with(&HOST));
    moved.cmd(&format!(r#"{{"do":"prefs","prefs":{}}}"#, json::to_string(&prefs)));
    let c = moved.pad.chrome();
    assert_eq!((c.current, c.group), ("line", Some("lines")), "no pencil off the rail in Design");
}

/// A mode a person made (M1): it starts as one of ours, shows the tools on its list in the groups they have in ours, takes
/// that mode's side of a tool both programs have, and is there again in the next session.
#[test]
fn a_mode_of_ones_own_shows_its_tools_and_comes_back() {
    let mut r = Rig::with(Catalogue::with(&HOST));
    r.cmd(r#"{"do":"own_modes","modes":[{"name":"Mine","from":"design"},{"name":" ","from":"design"},{"name":"No","from":"3d"},{"name":"Mine","from":"sketch"}],"offer":true}"#);
    let c = r.pad.chrome();
    let own: Vec<_> = c.own_modes.iter().map(|m| (m.id.as_str(), m.on, m.state)).collect();
    assert_eq!(own, [("own:Mine", false, ModeState::Ready)], "what has no name, a taken one, or no drawing drops out");
    let offered: Vec<_> = c.offer.iter().flat_map(|g| g.rows.iter().map(|r| r.id)).collect();
    assert!(
        ["select", "line", "polyline", "pencil", "hatch"]
            .iter()
            .all(|id| offered.iter().filter(|o| *o == id).count() == 1),
        "{offered:?}"
    );
    r.cmd(r#"{"do":"mode","mode":"own:Mine"}"#);
    assert_eq!(
        groups(&r),
        ["select", "lines", "annotate", "more"],
        "with no list it is a copy of the one it started as"
    );

    r.cmd(r#"{"do":"own_modes","modes":[{"name":"Mine","from":"design","rows":["pencil","line","hatch","gone"]}],"offer":false}"#);
    let c = r.pad.chrome();
    assert!(c.offer.is_empty());
    assert_eq!(groups(&r), ["lines", "annotate", "draw"]);
    let listed: Vec<_> = c.groups.iter().flat_map(|g| g.entries.iter().map(|e| e.id)).collect();
    assert!(listed.contains(&"pencil") && !listed.contains(&"pen") && !listed.contains(&"polyline"), "{listed:?}");
    assert!(c.modes.iter().all(|m| !m.on) && c.own_modes[0].on);
    r.cmd(r#"{"do":"pick","tool":"hatch"}"#);
    assert!(r.pad.chrome().controls.is_empty(), "the exact hatch, as in the mode it started as");
    r.cmd(r#"{"do":"pick","tool":"pencil"}"#);
    assert_eq!(r.pad.chrome().group, Some("draw"));
    let keys: Vec<_> = r.pad.chrome().keys.iter().map(|k| k.id).collect();
    assert!(
        keys.contains(&"undo") && !keys.contains(&"group"),
        "a key runs what the mode lists, or a row of no mode: {keys:?}"
    );

    // Another name keeps it in hand; the next session has it, its tool and the mode it was left in.
    r.cmd(r#"{"do":"own_modes","modes":[{"name":"Detail","from":"design","rows":["pencil","line","hatch"]}]}"#);
    let prefs = json::to_string(&r.pad.chrome().prefs);
    let mut next = Rig::with(Catalogue::with(&HOST));
    next.cmd(&format!(r#"{{"do":"prefs","prefs":{prefs}}}"#));
    let c = next.pad.chrome();
    assert_eq!((c.own_modes[0].id.as_str(), c.own_modes[0].on, c.current), ("own:Detail", true, "pencil"));
    // Without the tools it has it sleeps; taken away, it leaves the mode it started as.
    let mut bare = Rig::new();
    bare.cmd(&format!(r#"{{"do":"prefs","prefs":{prefs}}}"#));
    assert_eq!(bare.pad.chrome().own_modes[0].state, ModeState::Asleep);
    next.cmd(r#"{"do":"own_modes","modes":[]}"#);
    let on: Vec<_> = modes(&next).into_iter().filter(|m| m.1).map(|m| m.0).collect();
    assert_eq!(on, ["design"]);
}
