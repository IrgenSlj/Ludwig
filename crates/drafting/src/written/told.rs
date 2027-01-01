//! What was written is held against what it was written from, and two writings of the same things against each other.

use super::{Written, record, text, written_as};
use crate::extrude::laid;
use crate::refs::TOL;
use ludwig_book::chosen;
use ludwig_book::json::Value;
use ludwig_book::layer;
use ludwig_book::model::{Body, Book, ItemId, PartId, Path, Place, SheetId};
use ludwig_book::placed;
use ludwig_book::recipe::Goes;
use ludwig_book::section;
use ludwig_math::tol::RESOLUTION;
use ludwig_plane::path::Path as Laid;
use ludwig_sketchbook::tool::catalogue::{Holds, Proof};

impl Written {
    /// Tells by name what the rows make another way than it is in `book`.
    pub fn proof(&self, book: &Book) -> Proof {
        let ids: Vec<&str> = self.made.iter().map(|(id, _)| &**id).collect();
        let of = |(id, step): &(String, usize)| Some((id.clone(), *step, told(book, id, &ids)?));
        let was: Vec<(String, usize, Told)> = self.made.iter().filter_map(of).collect();
        let holds: Holds = Box::new(move |book, made| {
            let now = |step: usize| made.get(step).and_then(|ids| ids.first());
            let ids: Vec<&str> = made.iter().filter_map(|ids| ids.first()).map(|id| &**id).collect();
            let same = |a: &str, b: &str| {
                a == b || was.iter().any(|(id, step, _)| id == a && now(*step).is_some_and(|id| id == b))
            };
            let mut said = Vec::new();
            for (_, step, was) in &was {
                let Some(now) = now(*step).and_then(|id| told(book, id, &ids)) else {
                    said.push(format!("{} does not come of the recipe", was.name));
                    continue;
                };
                for field in unlike(&was.fields, &now.fields, &same) {
                    said.push(format!("{}: its `{field}` is not in the recipe", was.name));
                }
            }
            said
        });
        Proof { on: self.base.clone(), holds }
    }
}

/// The numbers of the steps that are others `now`, and how far each goes for every 1 of a value that changed `by` so much.
pub(crate) fn gone_along(was: &[Value], now: &[Value], by: f64) -> Result<Vec<Goes>, String> {
    let row = |step: &Value| step.get("row").and_then(Value::as_str).unwrap_or_default().to_owned();
    if was.is_empty() {
        return Err("keep the recipe first, as it is drawn; then change the things to show a value".into());
    }
    if !was.iter().map(row).eq(now.iter().map(row)) {
        return Err(
            "what was shown is made by other steps than the recipe's: change the same things, and only them".into()
        );
    }
    let mut all = Vec::new();
    for (n, (was, now)) in was.iter().zip(now).enumerate() {
        let args = |step: &Value| step.get("args").cloned().unwrap_or(Value::Null);
        numbers_apart(&args(was), &args(now), &mut String::new(), &mut |at, far| {
            // A share is as a person means it: 0.5, not what is left of it after a subtraction.
            let share = (far / by * 1e9).round() / 1e9;
            all.push(Goes { step: n, at: at.to_owned(), by: share });
        })
        .map_err(|at| {
            format!("`{at}` of step {n}, {}, is no longer the same: change only sizes and places", row(was))
        })?;
    }
    if all.is_empty() {
        return Err("nothing of the recipe is another size or in another place".into());
    }
    Ok(all)
}

/// Tells each number that is another one, by where it stands; refuses what is not a number, or there no more.
fn numbers_apart(a: &Value, b: &Value, at: &mut String, tell: &mut impl FnMut(&str, f64)) -> Result<(), String> {
    let long = at.len();
    let mut under = |key: &str, a: &Value, b: &Value, at: &mut String| {
        if !at.is_empty() {
            at.push('.');
        }
        at.push_str(key);
        numbers_apart(a, b, at, tell)?;
        at.truncate(long);
        Ok(())
    };
    match (a, b) {
        (Value::Arr(one), Value::Arr(other)) if one.len() == other.len() => {
            one.iter().zip(other).enumerate().try_for_each(|(i, (a, b))| under(&i.to_string(), a, b, at))
        }
        (Value::Obj(one), Value::Obj(other)) if one.iter().map(|f| &f.0).eq(other.iter().map(|f| &f.0)) => {
            one.iter().zip(other).try_for_each(|((key, a), (_, b))| under(key, a, b, at))
        }
        _ => match (a.as_f64(), b.as_f64()) {
            (Some(a), Some(b)) => {
                if (b - a).abs() > RESOLUTION {
                    tell(at, b - a);
                }
                Ok(())
            }
            _ if a == b => Ok(()),
            _ => Err(at.clone()),
        },
    }
}

/// A line or a solid as it is compared: its record, without what is only its own.
pub(crate) struct Told {
    pub name: String,
    pub fields: Value,
}

/// `among` has all that is compared: of a group only those count.
pub(crate) fn told(book: &Book, id: &str, among: &[&str]) -> Option<Told> {
    if let Some(part) = book.part(&PartId(id.to_owned())) {
        return Some(Told { name: part.def.name.clone(), fields: written_as(part) });
    }
    if let Some(sheet) = book.sheet(&SheetId(id.to_owned())) {
        let (frame, away) = (section::zero(sheet).as_ref().map(written_as)?, Value::Bool(placed::is_outlines(sheet)));
        return Some(Told {
            name: sheet.head.name.clone(),
            fields: record(vec![("frame", frame), ("outlines", away)]),
        });
    }
    let id_of = ItemId(id.to_owned());
    let sheet = book.sheets.iter().find(|sheet| sheet.item(&id_of).is_some())?;
    let mut item = sheet.item(&id_of)?.clone();
    item.high = section::height(sheet, &item);
    // A width is said in hundredths of a mm on paper.
    item.size = layer::size(layer::weight(item.pen()), item.medium).unwrap_or(item.size);
    if let Some(path) = laid(&item) {
        // A circle starts anywhere.
        item.body =
            Body::Path(Path::new(path.circle().and_then(|c| Laid::from_circle(c, TOL).ok()).unwrap_or(path), 1.0));
        item.place = Place::IDENTITY;
    }
    let tied = item.tied.take();
    let mates = sheet.live().filter(|i| tied.is_some() && i.tied == tied && among.contains(&&*i.meta.id));
    let mates: Vec<Value> = mates.map(|i| text(&i.meta.id)).collect();
    let mut fields = written_as(&item);
    if mates.len() > 1 {
        fields.put("group", Value::Arr(mates));
    }
    Some(Told { name: [chosen::kind(&item), " ", id].concat(), fields })
}

/// What tells one thing from another that is the same: who it is, and how it came.
const ITS_OWN: [&str; 5] = ["meta", "id", "own", "scale", "next_place"];

/// The fields of two records that say something else; of what a solid is, each thing that is said of it.
pub(crate) fn unlike(a: &Value, b: &Value, same: &impl Fn(&str, &str) -> bool) -> Vec<String> {
    let (Value::Obj(was), Value::Obj(now)) = (a, b) else { return Vec::new() };
    let gone = now.iter().filter(|(key, _)| a.get(key).is_none());
    let mut all = Vec::new();
    for (key, v) in was.iter().chain(gone) {
        let (one, other) = (a.get(key).unwrap_or(&Value::Null), b.get(key).unwrap_or(&Value::Null));
        if ITS_OWN.contains(&&**key) || alike(one, other, same) {
            continue;
        }
        match v {
            Value::Obj(_) if **key == *"about" => {
                let none = Value::Obj(Vec::new());
                let of = |v| if matches!(v, &Value::Null) { none.clone() } else { Value::clone(v) };
                all.extend(unlike(&of(one), &of(other), same));
            }
            _ => all.push(key.to_string()),
        }
    }
    all
}

fn alike(a: &Value, b: &Value, same: &impl Fn(&str, &str) -> bool) -> bool {
    match (a, b) {
        (Value::Str(a), Value::Str(b)) => same(a, b),
        (Value::Arr(a), Value::Arr(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| alike(a, b, same)),
        (Value::Obj(_), Value::Obj(_)) => unlike(a, b, same).is_empty(),
        _ => match (a.as_f64(), b.as_f64()) {
            (Some(a), Some(b)) => (a - b).abs() <= RESOLUTION,
            _ => a == b,
        },
    }
}
