//! The project's own line types by call (2.18): one is kept, changed, called otherwise or removed, by its name. By hand the window
//! where the pieces are laid makes the same call.

use crate::Command;
use crate::fields;
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::line_type::LineTypeDef;
use ludwig_book::model::Book;
use ludwig_book::pen::Dash;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};

pub(crate) const COMMAND: Command = Command::new(
    "Keeps a line type.",
    Entry::program(&ludwig::LINE_TYPE, Call::new(call, r#"{"name":"Fence","dash":"made 10 -3 0 -3 6@40 -3"}"#)),
    &[fields::NAME, fields::DASH, fields::RENAME, fields::REMOVE],
);

fn missing(book: &Book, name: &str) -> String {
    let own: Vec<String> = book.live_line_types().map(|l| format!("{} ({})", l.def.name, l.def.dash.said())).collect();
    let own = if own.is_empty() { "none yet".into() } else { own.join(", ") };
    format!("no line type is called {}; the project's: {own}. A name with its pieces in `dash` makes one", name.trim())
}

/// `{"name": "Fence", "dash": "made 10 -3 0 -3"}` keeps it, or changes the one of that name; `"rename"` calls it otherwise, and
/// `"remove": true` removes it. The lines that are drawn with it stay as they are.
fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    if !cx.layered {
        return Err("a sketch keeps no line types".into());
    }
    let read = || {
        let f = Fields::of(args)?;
        Ok((f.req::<String>("name")?, f.opt::<Dash>("dash")?, f.opt::<String>("rename")?, f.or("remove", false)?))
    };
    let (name, dash, rename, remove) = read().map_err(|e: Error| e.to_string())?;
    let own = cx.book.line_type_named(&name, None);
    if remove {
        if dash.is_some() || rename.is_some() {
            return Err("`remove` is given alone with `name`".into());
        }
        return Ok(vec![Edit::DeleteLineType { id: own.ok_or_else(|| missing(cx.book, &name))?.id() }]);
    }
    let called = |was: &str| rename.as_deref().unwrap_or(was).trim().to_owned();
    let Some(own) = own else {
        let def = LineTypeDef { name: called(&name), dash: dash.ok_or_else(|| missing(cx.book, &name))? };
        return Ok(vec![Edit::AddLineType { id: cx.ids.line_type(cx.book), def }]);
    };
    let def = LineTypeDef { name: called(&own.def.name), dash: dash.unwrap_or(own.def.dash) };
    Ok((def != own.def).then(|| Edit::SetLineType { id: own.id(), def }).into_iter().collect())
}
