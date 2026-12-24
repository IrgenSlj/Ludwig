//! New figure by call: a sheet drawn in model mm, on the plan, as the key in the sheets makes one (PLAN L5). It leaves
//! every other sheet as it is; whoever calls opens it by its id to draw on it.

use crate::fields;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json::{Fields, Value};
use ludwig_book::model::{Anchor, SheetId, SheetKind};
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Takes};

/// The command as it is offered.
pub(crate) const ENTRY: Entry = Entry::program(&ludwig::NEW_FIGURE, Call::new(call, r#"{"name":"Frame"}"#));

/// What a program writes to call `new_figure`.
pub(crate) const TAKES: Takes = Takes { id: "new_figure", fields: &[fields::NAME] };

/// `{"name": text}`: an empty figure of that name, on top.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let name: String = Fields::of(args).and_then(|f| f.req("name")).map_err(|e| e.to_string())?;
    Ok(vec![new(name, cx)?.1])
}

/// The figure's id and the edit that makes it.
pub(crate) fn new(name: String, cx: &mut Cx) -> Result<(SheetId, Edit), String> {
    if name.trim().is_empty() {
        return Err("a figure needs a name to be found by".into());
    }
    let id = SheetId(format!("sheet-{}", cx.ids.item(None).0));
    let anchor = Anchor::View { view: "plan".into(), frame: Frame::plan(Default::default()) };
    Ok((id.clone(), Edit::AddSheet { id, name, kind: SheetKind::Paper, anchor }))
}
