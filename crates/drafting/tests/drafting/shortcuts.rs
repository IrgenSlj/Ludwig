//! The keys that start a command at once while the command line is closed (V150, T4), and what the screen says of them.

use crate::rig::Rig;
use crate::rig::framed::framed;
use crate::rig::line::{ludwig, typed};
use ludwig_ops::Life;
use ludwig_ops::modes::Mode;
use ludwig_ops::table;
use ludwig_sketchbook::pad::EntryView;
use std::collections::BTreeSet;

/// What the page does with a key: the chord's command, if one has it now.
fn press(r: &mut Rig, chord: &str) -> Option<&'static str> {
    let id = r.pad.chrome().keys.iter().find(|k| k.chord == chord).map(|k| k.id)?;
    r.cmd(&format!(r#"{{"do":"run","id":"{id}","key":"{chord}"}}"#));
    Some(id)
}

fn closed(mode: Mode) -> Rig {
    let mut r = ludwig(mode);
    r.cmd(r#"{"do":"line","open":false}"#);
    r
}

fn entries(r: &Rig) -> Vec<EntryView> {
    r.pad.chrome().groups.into_iter().flat_map(|g| g.entries).collect()
}

/// Every key the session sends names one command, starts it, and is what its key on the screen says.
#[test]
fn a_key_starts_its_command_at_once_in_every_mode() {
    for (mode, least) in [(Mode::Sketch, 17), (Mode::Design, 39), (Mode::Art, 22), (Mode::Solid, 5)] {
        let r = closed(mode);
        let keys = r.pad.chrome().keys;
        let chords: BTreeSet<&str> = keys.iter().map(|k| k.chord.as_str()).collect();
        assert_eq!(chords.len(), keys.len(), "{mode:?}: a chord twice");
        let shown = entries(&r);
        let mut started = 0;
        for k in keys.iter().filter(|k| k.canvas) {
            let row = table::find(k.id).unwrap();
            let Some(entry) = shown.iter().find(|e| e.id == k.id) else { continue };
            assert_eq!(entry.by.to_lowercase().replace(' ', "+"), k.chord, "{mode:?}: the screen says the key");
            let mut r = closed(mode);
            press(&mut r, &k.chord);
            if row.life != Life::Aid {
                let c = r.pad.chrome();
                let unmet = row.needs.selection && c.notice.is_some_and(|n| n.text == "nothing is selected");
                assert!(c.current == k.id || unmet, "{mode:?}: {} leaves {}", k.chord, c.current);
            }
            started += 1;
        }
        assert!(started >= least, "{mode:?}: only {started}");
    }
}

/// With the line open letters are the line's: the chords stay, and the keys on the screen say the short name instead.
#[test]
fn an_open_line_takes_the_letters_and_the_keys_say_the_short_names() {
    let mut r = closed(Mode::Design);
    let by = |r: &Rig, id: &str| entries(r).into_iter().find(|e| e.id == id).unwrap().by;
    assert_eq!((by(&r, "polyline"), by(&r, "trim"), by(&r, "edit_paper")), ("P".into(), "K".into(), String::new()));
    r.cmd(r#"{"do":"line","open":true}"#);
    assert_eq!((by(&r, "polyline"), by(&r, "trim"), by(&r, "edit_paper")), ("P".into(), "TR".into(), String::new()));
    let keys = r.pad.chrome().keys;
    assert!(keys.iter().all(|k| k.chord.starts_with("primary+") || k.chord.trim_start_matches("shift+").len() > 1));
    assert!(keys.iter().any(|k| k.chord == "primary+z") && keys.iter().any(|k| k.chord == "delete"));
    for e in entries(&r).iter().filter(|e| !e.by.is_empty()) {
        let mut r = ludwig(Mode::Design);
        typed(&mut r, &e.by);
        let row = table::find(e.id).unwrap();
        let done = row.life == Life::Instant || row.needs.selection || r.pad.chrome().current == e.id;
        assert!(done, "{} starts {}", e.by, e.id);
    }
}

/// E deletes what is selected, and with nothing selected asks for it, as every command that works on things does. Shift E
/// extrudes. The Delete key asks for nothing.
#[test]
fn e_erases_what_is_picked_before_or_after_it() {
    let mut r = closed(Mode::Design);
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    let before = r.drawn().len();
    let at = ludwig_sketchbook::Point2::new(150.0, 0.0);
    r.pick(at);
    assert_eq!(press(&mut r, "e"), Some("delete"));
    let gone = r.drawn().len();
    assert!(gone < before, "what was selected goes");
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    r.cmd(r#"{"do":"run","id":"delete","key":"delete"}"#);
    assert_eq!(r.pad.chrome().talk.wants, "", "the Delete key asks for nothing");
    press(&mut r, "e");
    assert!(r.pad.chrome().talk.wants.starts_with("Pick what to delete"), "{:?}", r.pad.chrome().talk.wants);
    r.tap(at);
    assert_eq!(r.drawn().len(), before, "not before Enter");
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!((r.drawn().len(), r.pad.chrome().status.selected), (gone, 0));
    press(&mut r, "shift+e");
    assert_eq!(r.pad.chrome().current, "extrude");
}

/// C closes the line being drawn, and copies when there is none (V239).
#[test]
fn c_closes_the_line_in_hand_and_else_copies() {
    let mut r = closed(Mode::Design);
    let before = r.drawn().len();
    assert_eq!(press(&mut r, "p"), Some("polyline"));
    for (x, y) in [(200.0, 200.0), (400.0, 200.0), (400.0, 380.0)] {
        r.tap(ludwig_sketchbook::Point2::new(x, y));
    }
    assert_eq!(press(&mut r, "c"), Some("close"));
    let drawn = r.drawn();
    assert_eq!(drawn.len(), before + 1);
    assert!(crate::rig::path(drawn.last().unwrap()).closed());
    assert_eq!(press(&mut r, "c"), Some("copy"));
    assert_eq!(press(&mut r, "shift+c"), Some("circle"));
    assert_eq!(r.pad.chrome().current, "circle");
}

/// The pad has no 3D to see a solid in, so its Shift E starts none; a mode of one's own never has a key twice.
#[test]
fn a_key_is_there_only_with_its_command() {
    let mut r = framed();
    r.cmd(r#"{"do":"program","program":"pad"}"#);
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    assert_eq!(press(&mut r, "shift+e"), None);
    r.cmd(r#"{"do":"own_modes","modes":[{"name":"Mine","from":"design","rows":["brush","place_block","line"]}]}"#);
    r.cmd(r#"{"do":"mode","mode":"own:Mine"}"#);
    let of = |chord: &str| r.pad.chrome().keys.iter().filter(|k| k.chord == chord).count();
    assert_eq!((of("b"), of("l"), of("m")), (1, 1, 0));
    let letters: Vec<_> = entries(&r).into_iter().filter(|e| e.by == "B").collect();
    assert_eq!(letters.len(), 1, "only the one that B starts says so: {letters:?}");
}
