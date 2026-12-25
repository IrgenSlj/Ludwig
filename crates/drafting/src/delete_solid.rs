//! Delete solid, by one pick each and by one call for several: a part goes, in 2D by its outline or in 3D by any face. Its figure stays,
//! and what was made with it is made without it, in the same step.

use crate::combine::{live, outline, part, under};
use crate::solids::{Fault, named};
use crate::steps::{Found, Heard, Steps, Takes, hand, shown};
use crate::{Command, fields, solids};
use ludwig_book::edit::Edit;
use ludwig_book::gone;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::model::Part;
use ludwig_book::places::PlaceId;
use ludwig_book::solids::said;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Outcome};

pub(crate) const COMMAND: Command = Command::new(
    "Removes solids on the person's yes; their figure stays.",
    Entry::tool(&ludwig::DELETE_SOLID, || hand(DeleteSolid), Call::new(call, r#"{"part":"part"}"#)),
    &[fields::PART, fields::PARTS, fields::PLACE],
);

/// All of `gone` go; what was made with one of them is made without it, and that is told.
fn delete(cx: &mut Cx, gone: &[&Part]) -> Vec<Edit> {
    for (of, lets_go) in gone::made_with(cx.book, gone) {
        cx.notes.push(format!("makes {} without {}", of.def.name, said(lets_go.into_iter(), false)));
    }
    gone::delete(cx.book, gone)
}

/// One place of a solid goes alone, or all of it does.
fn one(cx: &mut Cx, part: &Part, place: Option<PlaceId>) -> Result<Vec<Edit>, Fault> {
    match solids::one_of(part, place) {
        Some(place) => solids::take(cx, part, place),
        None => Ok(delete(cx, &[part])),
    }
}

/// `{"part": id}`, or `{"parts": ids or names}`; with `"place"`, one place of the one that is named.
fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = |f: Fields| Ok::<_, Error>((f.opt::<String>("part")?, f.opt::<Vec<String>>("parts")?));
    let f = Fields::of(args).map_err(|e| e.to_string())?;
    let gone = match read(f).map_err(|e| e.to_string())? {
        (Some(id), None) => vec![part(cx, &id)?],
        (None, Some(names)) => named(cx, &names)?,
        _ => return Err("give `part`, or `parts` for several".into()),
    };
    match (solids::placed(&f, &gone)?, &gone[..]) {
        (place @ Some(_), [part]) => one(cx, part, place).map_err(|fault| fault.words()),
        _ => Ok(delete(cx, &gone)),
    }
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
        let Act::Part(id, place) = act else { return Heard::Not };
        let Some(part) = live(cx).find(|p| p.meta.id == id.0) else { return Heard::Not };
        Heard::Done(one(cx, part, *place).map_or_else(|fault| Outcome::refusal(fault.short()), Outcome::commit))
    }

    fn talk(&self, at: &Where) -> Talk {
        Talk::new(if at.solids { "Pick each solid to delete" } else { "Pick the outline of each solid to delete" })
    }
}
