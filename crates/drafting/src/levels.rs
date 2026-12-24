//! Levels by call (G2, V156): a height gets a name, by which the parts that stand on it are found.

use crate::fields;
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::level::{Level, LevelDef};
use ludwig_book::model::Book;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Takes};

/// The command as it is offered.
pub(crate) const ENTRY: Entry =
    Entry::program(&ludwig::LEVEL, Call::new(call, r#"{"name":"First floor","level":2800}"#));

/// What a program writes to call `level`.
pub(crate) const TAKES: Takes =
    Takes { id: "level", fields: &[fields::NAME, fields::LEVEL, fields::RENAME, fields::REMOVE] };

/// The level of that name, or what to say when there is none.
pub(crate) fn named<'a>(book: &'a Book, name: &str) -> Result<&'a Level, String> {
    book.level_named(name, None).ok_or_else(|| {
        let names: Vec<&str> = book.live_levels().map(|l| &*l.def.name).collect();
        let there = if names.is_empty() { "there is none yet".into() } else { format!("levels: {}", names.join(", ")) };
        format!("no level is called {} ({there}); the row level makes one, by its name and its height", name.trim())
    })
}

/// `{"name": "First floor", "level": 2800}` names that height, or moves the level of that name to it; `"rename"` calls it
/// otherwise. `{"name", "remove": true}` removes it.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    if !cx.layered {
        return Err("a sketch has no levels".into());
    }
    let read = || {
        let f = Fields::of(args)?;
        Ok((f.req::<String>("name")?, f.opt::<f64>("level")?, f.opt::<String>("rename")?, f.or("remove", false)?))
    };
    let (name, height, rename, remove) = read().map_err(|e: Error| e.to_string())?;
    if remove {
        if height.is_some() || rename.is_some() {
            return Err("`remove` is given alone with `name`".into());
        }
        return Ok(vec![Edit::DeleteLevel { id: named(cx.book, &name)?.id() }]);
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
            Ok((def != level.def).then(|| Edit::SetLevel { id: level.id(), def }).into_iter().collect())
        }
    }
}
