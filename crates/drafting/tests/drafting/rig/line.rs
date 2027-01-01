//! Ludwig with its command line open, in any mode, and every tool that can be taken in hand there.

use super::Rig;
use super::framed::{commit, framed, sid};
use crate::recipe;
use ludwig_book::about::{About, Role};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_book::model::{Definition, How, ItemId, PartId};
use ludwig_ops::Life;
use ludwig_ops::modes::Mode;
use ludwig_sketchbook::tool::catalogue::Entry;
use ludwig_sketchbook::tool::talk::{Setting, Talk, Val};
use ludwig_sketchbook::{Point2, Point3};
use std::collections::BTreeSet;

/// Ludwig with a part, a block and two figures, the line open, in a mode and on a sheet that has what its tools need.
pub fn ludwig(mode: Mode) -> Rig {
    let mut r = framed();
    let def = Definition {
        name: "Frame".into(),
        of: sid("frame"),
        outline: ItemId("outline".into()),
        holes: vec![],
        how: How::Depth(90.0),
        places: vec![Frame::plan(Point3::default())].into(),
        with: vec![],
        finish: Default::default(),
        halves: vec![],
        about: About { role: Some(Role::Door), ..About::default() },
    };
    commit(&mut r, vec![Edit::AddPart { id: PartId("frame".into()), def }]);
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    let line = json::parse(r#"{"refs":[[0,0],[300,0]]}"#).unwrap();
    let made = r.pad.call("line", &line, vec![]).unwrap();
    let (base, id) = (made.base, made.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
    let items: Vec<String> = r.drawn().iter().map(|i| format!("\"{}\"", i.meta.id)).collect();
    let block = json::parse(&format!(r#"{{"items":[{}],"base":[0,0],"name":"Sash"}}"#, items.join(","))).unwrap();
    let made = r.pad.call("make_block", &block, vec![]).unwrap();
    let (base, id) = (made.base, made.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(&format!(r#"{{"do":"in_view","space":{}}}"#, mode == Mode::Solid));
    r.cmd(&format!(r#"{{"do":"mode","mode":"{}"}}"#, mode.id()));
    r.cmd(r#"{"do":"line","open":true}"#);
    r
}

pub fn typed(r: &mut Rig, text: &str) {
    r.cmd(&format!(r#"{{"do":"typed","text":"{text}"}}"#));
}

/// Types this key by key as the page does (`line.js`): a space ends what stands in the field, but where a longer name goes on
/// with it, and Enter comes last.
pub fn keyed(r: &mut Rig, text: &str) {
    let mut field = String::new();
    for c in text.chars() {
        if c == ' ' && !r.pad.chrome().line.goes_on {
            typed(r, &std::mem::take(&mut field));
            continue;
        }
        field.push(c);
        r.cmd(&format!(r#"{{"do":"typing","text":"{field}"}}"#));
    }
    typed(r, &field);
}

pub fn answer(r: &Rig) -> String {
    let said = r.pad.chrome().line.said;
    said.last().filter(|s| !s.typed).map(|s| s.text.clone()).unwrap_or_default()
}

/// What the line answers to a number or a place it cannot read.
pub fn not_a_place(text: &str) -> String {
    format!("Not a coordinate or a length: “{text}”. Try 0,0, @500,200, 3000 or 3000<45.")
}

pub fn talk(r: &Rig) -> Talk {
    r.pad.chrome().talk
}

pub fn start(r: &mut Rig, tool: &str) {
    r.cmd(r#"{"do":"cancel"}"#);
    if tool == "recipe" && r.pad.book().live_recipes().next().is_none() {
        recipe::keep(r, "Bay", recipe::BAY, recipe::VARIES).unwrap();
    }
    if ["make_block", "keep_recipe"].contains(&tool)
        || ["move", "copy", "rotate", "mirror", "scale", "align", "array"].contains(&tool)
    {
        r.cmd(r#"{"do":"pick","tool":"select"}"#);
        r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
        r.pick(Point2::new(150.0, 0.0));
    }
    r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
}

pub fn said(r: &mut Rig, text: &str) -> String {
    typed(r, text);
    answer(r)
}

pub fn ludwig_with(mode: Mode, tool: &str) -> Rig {
    let mut r = ludwig(mode);
    start(&mut r, tool);
    r
}

/// Done as soon as it starts, on what is selected.
const AT_ONCE: &str = "join";

/// The commands of every mode that take a tool in hand, each once in the first mode that has it.
pub fn tools() -> Vec<(Mode, &'static Entry)> {
    let mut seen = BTreeSet::new();
    let mut found = Vec::new();
    for mode in [Mode::Design, Mode::Solid, Mode::Sketch] {
        let r = ludwig(mode);
        found.extend(
            r.pad
                .catalogue()
                .of(mode)
                .filter(|e| e.make().is_some() && e.cmd.life != Life::Instant && e.id != AT_ONCE && seen.insert(e.id))
                .map(|e| (mode, e)),
        );
    }
    found
}

/// The ways of the tool in hand; one where it has none.
pub fn ways(talk: &Talk) -> usize {
    let of = |s: &Setting| match &s.value {
        Val::Is(_) | Val::Now(_) => Some(2),
        Val::Way(_, ways) => Some(ways.len()),
        Val::Of(_, names) => Some(names.len()),
        Val::Number(_) | Val::Does => None,
    };
    let found: Vec<usize> = talk.settings.iter().filter_map(of).collect();
    assert!(found.len() < 2, "Tab turns one thing: {talk:?}");
    found.first().copied().unwrap_or(1)
}
