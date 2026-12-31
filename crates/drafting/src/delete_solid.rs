//! Delete solid, by one pick each and by one call for several: a part goes, in 2D by its outline or in 3D by any face. What came with
//! it goes along ([`gone::delete`]), and what was made with it is made without it, in the same step.

use crate::combine::{NO_PART, live, of_outlines, outline, part, under, whole};
use crate::solids::{Fault, named};
use crate::steps::{Found, Heard, Steps, Takes, hand, shown, unused};
use crate::{Command, fields, solids};
use ludwig_book::edit::Edit;
use ludwig_book::gone;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::model::{ItemId, Part, PartId};
use ludwig_book::places::PlaceId;
use ludwig_book::solids::{goes_along, said};
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Outcome};

pub(crate) const COMMAND: Command = Command::new(
    "Removes solids and their own lines on the person's yes.",
    Entry::tool(&ludwig::DELETE_SOLID, || hand(DeleteSolid), Call::new(call, r#"{"part":"part"}"#)),
    &[fields::PART, fields::PARTS, fields::PLACE],
);

/// All of `gone` go, with what was used up in them; what was made with one of them is made without it. Both are told.
fn delete(cx: &mut Cx, gone: &[&Part]) -> Vec<Edit> {
    let all = gone::along(cx.book, gone);
    cx.notes.extend(goes_along(&all, gone.len()));
    for (of, lets_go) in gone::made_with(cx.book, &all) {
        cx.notes.push(format!("makes {} without {}", of.def.name, said(lets_go.into_iter(), false)));
    }
    gone::delete(cx.book, gone, &[])
}

/// One place of a solid goes alone, or all of it does.
fn one(cx: &mut Cx, part: &Part, place: Option<PlaceId>) -> Result<Vec<Edit>, Fault> {
    match solids::one_of(part, place) {
        Some(place) => solids::take(cx, part, &[place]),
        None => Ok(delete(cx, &[part])),
    }
}

/// Just the places that are picked go; a part goes whole where that is all of them.
fn several(cx: &mut Cx, picks: &[(PartId, Option<PlaceId>)]) -> Result<Vec<Edit>, &'static str> {
    let (mut gone, mut less) = (Vec::new(), Vec::new());
    for part in whole(picks).iter().filter_map(|id| cx.book.part(id)) {
        let of = picks.iter().filter(|(id, _)| id.0 == part.meta.id);
        let places: Option<Vec<PlaceId>> = of.map(|(_, place)| *place).collect();
        match places.filter(|places| part.def.places.iter().any(|p| !places.contains(&p.id))) {
            Some(places) => less.push((part, places)),
            None => gone.push(part),
        }
    }
    let mut edits = if gone.is_empty() { Vec::new() } else { delete(cx, &gone) };
    for (part, places) in less {
        edits.extend(solids::take(cx, part, &places).map_err(|fault| fault.short())?);
    }
    // Each edit holds the whole of its part, so of two for one part the first would be lost.
    let sets = |edit: &Edit| if let Edit::SetPart { id, .. } = edit { Some(id.clone()) } else { None };
    let set: Vec<PartId> = edits.iter().filter_map(sets).collect();
    if (1..set.len()).any(|i| set[..i].contains(&set[i])) {
        Err("some of these are made with one another: delete them one at a time")
    } else {
        Ok(edits)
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
    fn picks_solids(&self) -> bool {
        true
    }

    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Side
    }

    fn step(&mut self, Found { at, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        match under(cx, at, None) {
            Ok(part) if take => Outcome::commit(delete(cx, &[part])),
            Err(why) if take => Outcome::refusal(why),
            hover => shown(None, hover.map_or_else(|_| Vec::new(), |p| outline(cx, p))),
        }
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        let (id, place) = match act {
            Act::Part(id, place) => (id, place),
            Act::Parts(parts) => {
                return Heard::Done(several(cx, parts).map_or_else(Outcome::refusal, Outcome::commit));
            }
            _ => return Heard::Not,
        };
        let Some(part) = live(cx).find(|p| p.meta.id == id.0) else { return Heard::Not };
        Heard::Done(one(cx, part, *place).map_or_else(|fault| Outcome::refusal(fault.short()), Outcome::commit))
    }

    fn given(&mut self, items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        let parts = of_outlines(cx, &items);
        let gone: Vec<&Part> = parts.iter().filter_map(|id| cx.book.part(id)).collect();
        if gone.is_empty() { unused(&items, NO_PART) } else { Outcome::commit(delete(cx, &gone)) }
    }

    fn talk(&self, at: &Where) -> Talk {
        Talk::new(if at.solids { "Pick each solid to delete" } else { "Pick the outline of each solid to delete" })
    }
}
