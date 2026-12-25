//! Levels by call (G2, V156): a height gets a name, by which the parts that stand on it are found.

mod leads;

use crate::Command;
use crate::fields;
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::level::{Level, LevelDef, LevelId};
use ludwig_book::model::Book;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Field};

const STOREY: Field = (
    "storey",
    r#"{"type":"number","exclusiveMinimum":0,"maximum":10000000,"description":"How high the floor of that level is up to the next level over it, in mm; the levels over that go along."}"#,
);

pub(crate) const COMMAND: Command = Command::new(
    "Names a height of the building.",
    Entry::program(&ludwig::LEVEL, Call::new(call, r#"{"name":"First floor","level":2800}"#)),
    &[fields::NAME, fields::LEVEL, STOREY, fields::ALONE, fields::RENAME, fields::REMOVE],
);

/// The level of that name, or what to say when there is none.
pub(crate) fn named<'a>(book: &'a Book, name: &str) -> Result<&'a Level, String> {
    book.level_named(name, None).ok_or_else(|| {
        let names: Vec<&str> = book.live_levels().map(|l| &*l.def.name).collect();
        let there = if names.is_empty() { "there is none yet".into() } else { format!("levels: {}", names.join(", ")) };
        format!("no level is called {} ({there}); the row level makes one, by its name and its height", name.trim())
    })
}

/// `{"name": "First floor", "level": 2800}` names that height, or moves the level of that name to it; `"rename"` calls it
/// otherwise. `{"name", "storey": 3100}` says how high its floor is, and all over it goes along. What stands on a level that moves
/// goes with it (LC3), unless it goes `"alone"`. `{"name", "remove": true}` removes it.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    if !cx.layered {
        return Err("a sketch has no levels".into());
    }
    let read = || {
        let f = Fields::of(args)?;
        let ways = (f.opt::<f64>("storey")?, f.or("alone", false)?);
        Ok((f.req::<String>("name")?, f.opt::<f64>("level")?, f.opt::<String>("rename")?, f.or("remove", false)?, ways))
    };
    let (name, height, rename, remove, (storey, alone)) = read().map_err(|e: Error| e.to_string())?;
    if remove {
        if height.is_some() || rename.is_some() || storey.is_some() {
            return Err("`remove` is given alone with `name`".into());
        }
        return Ok(vec![Edit::DeleteLevel { id: named(cx.book, &name)?.id() }]);
    }
    if let Some(storey) = storey {
        if height.is_some() || rename.is_some() {
            return Err("`storey` is given with `name`, and `alone`".into());
        }
        return raised(cx, &over(cx.book, named(cx.book, &name)?, storey)?, alone);
    }
    let called = |was: &str| rename.as_deref().unwrap_or(was).trim().to_owned();
    match (cx.book.level_named(&name, None), height) {
        (None, Some(height)) => {
            let def = LevelDef { name: called(&name), height };
            Ok(vec![Edit::AddLevel { id: cx.ids.level(cx.book), def }])
        }
        (None, None) => named(cx.book, &name).map(|_| Vec::new()),
        (Some(level), height) => {
            let def = LevelDef { name: called(&level.def.name), height: height.unwrap_or(level.def.height) };
            if def.height != level.def.height {
                let mut edits = raised(cx, &[(level.id(), def.height)], alone)?;
                edits.extend((def.name != level.def.name).then(|| Edit::SetLevel { id: level.id(), def }));
                return Ok(edits);
            }
            Ok((def != level.def).then(|| Edit::SetLevel { id: level.id(), def }).into_iter().collect())
        }
    }
}

/// Where the levels over one go when its floor is so high.
fn over(book: &Book, level: &Level, storey: f64) -> Result<Vec<(LevelId, f64)>, String> {
    let over: Vec<&Level> = book.live_levels().filter(|l| l.def.height > level.def.height).collect();
    let next = over.iter().map(|l| l.def.height).fold(f64::INFINITY, f64::min);
    if over.is_empty() {
        return Err(format!("no level lies over {}: the row level names one, by its height", level.def.name));
    }
    Ok(over.iter().map(|l| (l.id(), l.def.height - next + level.def.height + storey)).collect())
}

/// The levels at their new heights, with what stands on them, or the levels `alone`.
fn raised(cx: &mut Cx, to: &[(LevelId, f64)], alone: bool) -> Result<Vec<Edit>, String> {
    let new = |l: &Level| to.iter().find(|(id, _)| id.0 == l.meta.id).map_or(l.def.height, |(_, to)| *to);
    let mut all: Vec<&Level> = cx.book.live_levels().collect();
    ludwig_math::sorted::sort_by(&mut all, |a, b| a.def.height.total_cmp(&b.def.height));
    if let Some([a, b]) = all.array_windows().find(|[a, b]| new(a) >= new(b))
        && !alone
    {
        return Err(format!(
            "{} would no longer lie under {}; `alone` moves the level without what stands on it",
            a.def.name, b.def.name
        ));
    }
    let mut edits: Vec<Edit> = Vec::new();
    let set = |l: &&Level| {
        let def = LevelDef { height: new(l), ..l.def.clone() };
        (def != l.def).then(|| Edit::SetLevel { id: l.id(), def })
    };
    // No two may lie at one height on the way: those that rise go from the top, those that sink from the bottom.
    edits.extend(all.iter().rev().filter(|l| new(l) > l.def.height).filter_map(set));
    edits.extend(all.iter().filter(|l| new(l) < l.def.height).filter_map(set));
    if !alone {
        edits.extend(leads::moved(cx, to).map_err(|why| why.words())?);
    }
    Ok(edits)
}
