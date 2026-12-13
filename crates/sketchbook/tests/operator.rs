//! An operator through the pad (`docs/COMMANDS.md`, `docs/PLANE.md` 3.3b): a host's plug brings it, and it runs
//! over the tool in hand with that tool's selection. It is refused while nothing is selected. Done by itself, kept
//! by Enter or dropped by Escape, it hands the selection back to the tool beneath; a new tool takes its place.

mod rig;

use ludwig_ops::table;
use ludwig_sketchbook::Vec2;
use ludwig_sketchbook::edit::Edit;
use ludwig_sketchbook::model::{ItemId, Place};
use ludwig_sketchbook::tool::catalogue::{Catalogue, Entry, Group, Kind, Plug};
use ludwig_sketchbook::tool::{Cx, Event, Outcome, Status, Tool};
use rig::Rig;

/// Moves what it was handed 10 units right at the end of a contact, then is done.
#[derive(Default)]
struct Nudge {
    items: Vec<ItemId>,
}

impl Tool for Nudge {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        let Event::End { .. } = ev else { return Outcome::default() };
        let Some(sheet) = cx.book.sheet(cx.sheet) else { return Outcome::default() };
        let by = Place::translate(Vec2::new(10.0, 0.0));
        let edits = sheet
            .live()
            .map(|i| (ItemId(i.meta.id.clone()), i))
            .filter(|(id, _)| self.items.contains(id))
            .map(|(id, i)| Edit::Place { sheet: cx.sheet.clone(), id, place: by.after(&i.place) })
            .collect();
        Outcome::done(edits)
    }

    fn selection(&self) -> Vec<ItemId> {
        self.items.clone()
    }

    fn status(&self) -> Status {
        Status { selected: self.items.len(), ..Status::default() }
    }

    fn hand(&mut self, items: Vec<ItemId>, _cx: &mut Cx) -> Outcome {
        self.items = items;
        Outcome::default()
    }
}

fn nudge() -> Box<dyn Tool> {
    Box::new(Nudge::default())
}

static HOST: [Entry; 2] = [
    Entry {
        id: "move",
        cmd: &table::ludwig::MOVE,
        group: Group::Sketch,
        name: "Move",
        kind: Kind::Plug(Plug { id: "host_move", make: nudge, controls: &[], call: None }),
        medium: None,
    },
    Entry {
        id: "copy",
        cmd: &table::ludwig::COPY,
        group: Group::Sketch,
        name: "Copy",
        kind: Kind::Plug(Plug { id: "host_copy", make: nudge, controls: &[], call: None }),
        medium: None,
    },
];

/// Two strokes, the select tool in hand.
fn rig() -> Rig {
    let mut r = Rig::with(Catalogue::with(&HOST));
    r.drag((100.0, 200.0), (300.0, 200.0));
    r.drag((100.0, 300.0), (300.0, 300.0));
    r.settle();
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r
}

fn turn(r: &Rig) -> (&'static str, &'static str, usize) {
    let c = r.pad.chrome();
    (c.tool, c.current, c.status.selected)
}

fn shifts(r: &Rig) -> Vec<f64> {
    r.pad.book().sheet(r.pad.active_sheet()).unwrap().live().map(|i| i.place.t.x).collect()
}

#[test]
fn the_catalogue_takes_a_plugged_operator() {
    assert_eq!(Catalogue::with(&HOST).faults(), Vec::<String>::new());
}

#[test]
fn an_operator_with_nothing_selected_is_refused_by_name() {
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"move"}"#);
    assert_eq!(turn(&r), ("select", "select", 0), "the select tool stays in hand");
    assert_eq!(r.pad.chrome().notice.map(|n| n.text).as_deref(), Some("nothing is selected"));
}

#[test]
fn an_operator_done_by_itself_hands_the_selection_back() {
    let mut r = rig();
    r.click(120.0, 200.0);
    assert_eq!(turn(&r), ("select", "select", 1));
    r.cmd(r#"{"do":"pick","tool":"move"}"#);
    assert_eq!(turn(&r).0, "move", "the operator runs over the select tool");
    assert_eq!(turn(&r).1, "move");
    r.click(500.0, 500.0);
    assert_eq!(shifts(&r), [10.0, 0.0], "only the selected stroke moves");
    assert_eq!(turn(&r), ("select", "select", 1), "done: the select tool is back with the stroke still selected");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(shifts(&r), [0.0, 0.0], "one undo step");
}

#[test]
fn escape_and_enter_end_an_operator_and_another_takes_its_place() {
    let mut r = rig();
    r.click(120.0, 200.0);
    r.cmd(r#"{"do":"pick","tool":"move"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!(turn(&r), ("select", "select", 1), "Escape drops the operator, not the selection");
    r.cmd(r#"{"do":"pick","tool":"move"}"#);
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!(turn(&r), ("select", "select", 1), "Enter keeps what it has and ends it");

    r.cmd(r#"{"do":"pick","tool":"move"}"#);
    r.cmd(r#"{"do":"pick","tool":"copy"}"#);
    assert_eq!((turn(&r).0, turn(&r).2), ("copy", 1), "a second operator takes the first's place and selection");
    r.click(500.0, 500.0);
    assert_eq!(turn(&r), ("select", "select", 1), "and gives back the tool beneath the first");
    assert_eq!(shifts(&r), [10.0, 0.0]);

    r.cmd(r#"{"do":"pick","tool":"move"}"#);
    r.cmd(r#"{"do":"pick","tool":"pencil"}"#);
    assert_eq!(turn(&r), ("pencil", "pencil", 0), "a tool ends the operator and stays");
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!(turn(&r), ("select", "select", 0), "the selection went with the operator");
}
