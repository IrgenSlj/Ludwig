//! A clean copy of a saved book (V539): without what was deleted. In the book itself a deleted thing stays, with its id and all it was, so that
//! Restore finds it and two copies can be told apart. In a file that is handed on, it is weight, and something that was taken out on purpose.
//!
//! What is deleted stays where something that stays names it: the items of a deleted layer keep its look, and a run of a recipe knows what of it
//! was taken away. It works on the text, by the ids alone, so a kind of thing that comes later is clean without a word here.

use super::{FormatError, SAVED_COMMITS, samples};
use crate::json::{self, Named, Value};
use crate::model::Strokes;
use ludwig_math::sorted::sort_by;

/// The text of a book without what was deleted, and how many things that were.
pub struct Clean {
    pub text: String,
    pub left_out: usize,
}

/// A thing with an id of its own.
struct Record<'a> {
    id: &'a str,
    /// What of it may name others.
    says: &'a Value,
    /// The one of its sheet, for an item.
    sheet: Option<usize>,
    stays: bool,
}

/// The copy of the book in `text`.
pub fn clean(text: &str) -> Result<Clean, FormatError> {
    let mut file = json::parse(text).map_err(FormatError::Json)?;
    let stay = staying(&file);
    let left_out = stay.iter().filter(|stays| !**stays).count();
    let mut stay = stay.into_iter();
    // In the order in which [`records`] goes through them.
    let mut next = || stay.next().unwrap_or(true);
    steps(&mut file)?;
    if let Value::Obj(fields) = &mut file {
        fields.retain(|(name, _)| *name != *SAVED_COMMITS);
        for (_, all) in fields {
            let Value::Arr(all) = all else { continue };
            all.retain_mut(|one| {
                let stays = meta(one).is_none() || next();
                if let Value::Obj(fields) = one
                    && let Some((_, Value::Arr(items))) = fields.iter_mut().find(|(name, _)| *name == *ITEMS)
                {
                    items.retain(|item| meta(item).is_none() || next());
                }
                stays
            });
        }
    }
    Ok(Clean { text: json::to_string(&file), left_out })
}

/// The same book with its strokes in steps ([`Strokes::Steps`]), as a copy has them. The book itself keeps the form it came in.
pub fn in_steps(text: &str) -> Result<String, FormatError> {
    let mut file = json::parse(text).map_err(FormatError::Json)?;
    steps(&mut file)?;
    Ok(json::to_string(&file))
}

fn steps(file: &mut Value) -> Result<(), FormatError> {
    let Value::Obj(fields) = file else { return Ok(()) };
    let mut any = false;
    for (_, all) in fields.iter_mut().filter(|(name, _)| *name != *SAVED_COMMITS) {
        any |= samples::in_steps(all).map_err(FormatError::Json)?;
    }
    if !any {
        return Ok(());
    }
    fields.retain(|(name, _)| *name != *STROKES);
    let after = fields.iter().position(|(name, _)| *name == *"project").map_or(0, |i| i + 1);
    fields.insert(after, (STROKES.into(), Value::Str(Strokes::Steps.name().into())));
    Ok(())
}

const ITEMS: &str = "items";
const STROKES: &str = "strokes";

/// What is told of every record: of a sheet it stands in its head.
fn meta(of: &Value) -> Option<&Value> {
    of.get("meta").or_else(|| of.get("head")?.get("meta"))
}

fn records(file: &Value) -> Vec<Record<'_>> {
    let record = |of, says, sheet| {
        let meta = meta(of)?;
        let Some(Value::Str(id)) = meta.get("id") else { return Some(Record { id: "", says, sheet, stays: true }) };
        Some(Record { id, says, sheet, stays: meta.get("deleted") != Some(&Value::Bool(true)) })
    };
    let mut all: Vec<Record> = Vec::new();
    let Value::Obj(fields) = file else { return all };
    for one in fields.iter().filter_map(|(_, all)| all.as_array()).flatten() {
        let Some(found) = record(one, one.get("head").unwrap_or(one), None) else { continue };
        let (sheet, whole) = (all.len(), found.stays);
        all.push(found);
        for item in one.get(ITEMS).and_then(Value::as_array).into_iter().flatten() {
            all.extend(record(item, item, Some(sheet)).map(|item| Record { stays: item.stays && whole, ..item }));
        }
    }
    all
}

/// Which of the records stay: those that live, and what one that stays names.
fn staying(file: &Value) -> Vec<bool> {
    let all = records(file);
    let mut stay: Vec<bool> = all.iter().map(|r| r.stays).collect();
    let mut gone: Vec<(&str, usize)> =
        all.iter().enumerate().filter(|(_, r)| !r.stays).map(|(i, r)| (r.id, i)).collect();
    sort_by(&mut gone, |a, b| a.0.cmp(b.0));
    let mut open: Vec<usize> = (0..all.len()).filter(|i| stay[*i]).collect();
    while let Some(at) = open.pop() {
        let mut keep = |i: usize| {
            if !std::mem::replace(&mut stay[i], true) {
                open.push(i);
            }
        };
        all[at].sheet.into_iter().for_each(&mut keep);
        names(all[at].says, &mut |name| {
            // Its own: what two views make of one edge has the same id in both.
            if name == all[at].id {
                return;
            }
            let from = gone.partition_point(|(id, _)| *id < name);
            gone[from..].iter().take_while(|(id, _)| *id == name).for_each(|(_, i)| keep(*i));
        });
    }
    stay
}

/// Every word in `says` that may be an id, one within another too, as in `view:plan`.
fn names<'a>(says: &'a Value, hear: &mut dyn FnMut(&'a str)) {
    match says {
        Value::Str(word) => {
            hear(word);
            if word.contains([':', '/']) {
                word.split([':', '/']).for_each(hear);
            }
        }
        Value::Arr(all) => all.iter().for_each(|one| names(one, hear)),
        Value::Obj(fields) => fields.iter().for_each(|(name, one)| {
            hear(name);
            names(one, hear);
        }),
        _ => {}
    }
}
