//! Delete solid, by one pick each and by one call for several: a part goes, in 2D by its outline or in 3D by any face. Its figure stays,
//! and what was made with it is made without it, in the same step.

use crate::combine::{live, outline, part, under};
use crate::solids::{named, said};
use crate::steps::{Found, Heard, Steps, Takes, hand, shown};
use crate::{Command, fields};
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::model::Part;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Outcome};

pub(crate) const COMMAND: Command = Command::new(
    "Removes solids on the person's yes; their figure stays.",
    Entry::tool(&ludwig::DELETE_SOLID, || hand(DeleteSolid), Call::new(call, r#"{"part":"part"}"#)),
    &[fields::PART, fields::PARTS],
);

/// All of `gone` go, and each part that stays and was made with one of them lets go of it first.
fn delete(cx: &mut Cx, gone: &[&Part]) -> Vec<Edit> {
    let goes = |id: &str| gone.iter().find(|p| p.meta.id == id);
    let mut edits = Vec::new();
    for of in live(cx).filter(|p| goes(&p.meta.id).is_none()) {
        let let_go: Vec<&Part> = of.def.with.iter().filter_map(|w| goes(&w.part.0).copied()).collect();
        if !let_go.is_empty() {
            let mut def = of.def.clone();
            def.with.retain(|w| goes(&w.part.0).is_none());
            cx.notes.push(format!("makes {} without {}", def.name, said(let_go.into_iter(), false)));
            edits.push(Edit::SetPart { id: of.id(), def });
        }
    }
    edits.extend(gone.iter().map(|p| Edit::DeletePart { id: p.id() }));
    edits
}

/// `{"part": id}`, or `{"parts": ids or names}`.
fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = |f: Fields| Ok::<_, Error>((f.opt::<String>("part")?, f.opt::<Vec<String>>("parts")?));
    let gone = match Fields::of(args).and_then(read).map_err(|e| e.to_string())? {
        (Some(id), None) => vec![part(cx, &id)?],
        (None, Some(names)) => named(cx, &names)?,
        _ => return Err("give `part`, or `parts` for several".into()),
    };
    Ok(delete(cx, &gone))
}

/// Every part that is picked goes, a step each.
struct DeleteSolid;

impl Steps for DeleteSolid {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Side
    }

    fn step(&mut self, Found { at, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        match under(cx, at, None) {
            Ok(part) if take => Outcome::commit(delete(cx, &[part])),
            Err(why) if take => Outcome::refusal(why),
            hover => shown(None, hover.ok().and_then(|p| outline(cx, p))),
        }
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        let Act::Part(id) = act else { return Heard::Not };
        let picked = live(cx).find(|p| p.meta.id == id.0);
        picked.map_or(Heard::Not, |part| Heard::Done(Outcome::commit(delete(cx, &[part]))))
    }

    fn talk(&self, at: &Where) -> Talk {
        Talk::new(if at.solids { "Pick each solid to delete" } else { "Pick the outline of each solid to delete" })
    }
}
