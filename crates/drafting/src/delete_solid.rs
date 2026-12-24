//! Delete solid, by one pick and by call: a part goes, in 2D by its outline or in 3D by any face (PLAN X9). Its figure stays,
//! and what was made with it is made without it, in the same step.

use crate::combine::{live, outline, part, under};
use crate::{Command, fields};
use ludwig_book::edit::Edit;
use ludwig_book::json::{Fields, Value};
use ludwig_book::model::Part;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Event, Outcome, Tool};

pub(crate) const COMMAND: Command = Command::new(
    "Takes a solid out of the project, on the person's yes; its figure stays.",
    Entry::tool(&ludwig::DELETE_SOLID, || Box::new(DeleteSolid), Call::new(call, r#"{"part":"part"}"#)),
    &[fields::PART],
);

/// `gone` goes, and each part that was made with it lets go of it first.
fn delete(cx: &mut Cx, gone: &Part) -> Vec<Edit> {
    let id = gone.id();
    let mut edits = Vec::new();
    for of in live(cx).filter(|p| p.def.with.iter().any(|w| w.part == id)) {
        let mut def = of.def.clone();
        def.with.retain(|w| w.part != id);
        cx.notes.push(format!("makes {} without {}", def.name, gone.def.name));
        edits.push(Edit::SetPart { id: of.id(), def });
    }
    edits.push(Edit::DeletePart { id });
    edits
}

/// `{"part": id}`.
fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let id: String = Fields::of(args).and_then(|f| f.req("part")).map_err(|e| e.to_string())?;
    let gone = part(cx, &id)?;
    Ok(delete(cx, gone))
}

/// Every part that is picked goes, a step each.
struct DeleteSolid;

impl Tool for DeleteSolid {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::End { p, .. } => match under(cx, p.at, None) {
                Ok(part) => Outcome { draft: Some(Draft::default()), ..Outcome::commit(delete(cx, part)) },
                Err(why) => Outcome::refusal(why),
            },
            Event::Move { p } | Event::Hover { p } => {
                let hover = under(cx, p.at, None).ok();
                let parts = hover.and_then(|p| outline(cx, p)).into_iter().collect();
                Outcome::draft(Draft { parts, hidden: Vec::new() })
            }
            Event::Cancel => Outcome::clear(),
            _ => Outcome::default(),
        }
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        let Act::Part(id) = act else { return Outcome::default() };
        let picked = live(cx).find(|p| p.meta.id == id.0);
        picked.map_or_else(Outcome::default, |part| Outcome::commit(delete(cx, part)))
    }

    fn finish(&mut self, _cx: &mut Cx) -> Outcome {
        Outcome::clear()
    }

    fn talk(&self, at: &Where) -> Talk {
        Talk::new(if at.solids { "Pick each solid to delete" } else { "Pick the outline of each solid to delete" })
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
