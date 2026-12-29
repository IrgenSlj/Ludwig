//! New figure and new sheet by call. A figure is a sheet drawn in model mm, on the plan, as the key in the sheets makes one (L5). It leaves
//! every other sheet as it is; whoever calls opens it by its id to draw on it.

use crate::Command;
use crate::fields;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::model::{Anchor, SheetId, SheetKind};
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::pad::{new_page, new_sketch};
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};

pub(crate) const COMMAND: Command = Command::new(
    "Adds a figure: a sheet drawn in model mm, for plans and outlines.",
    Entry::program(&ludwig::NEW_FIGURE, Call::new(call, r#"{"name":"Frame"}"#)),
    &[fields::NAME],
);

pub(crate) const SHEET: Command = Command::new(
    "Adds a page: paper of a size, for views; or a sketch over the sheet.",
    Entry::program(&ludwig::NEW_SHEET, Call::new(sheet_call, r#"{"name":"Plans","format":"A1"}"#)),
    &[fields::NAME, fields::FORMAT, fields::LANDSCAPE, fields::SKETCH],
);

/// `{"name": text, "format": "A3", "landscape": true}`: an empty page of that name, on top; or with `"sketch": true` tracing
/// paper over the sheet of the call.
fn sheet_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = || {
        let f = Fields::of(args)?;
        Ok::<_, Error>((f.req::<String>("name")?, f.opt("format")?, f.opt("landscape")?, f.or("sketch", false)?))
    };
    let (name, format, landscape, sketch) = read().map_err(|e| e.to_string())?;
    if name.trim().is_empty() {
        return Err("a page needs a name to be found by".into());
    }
    if sketch {
        if format.is_some() || landscape.is_some() {
            return Err("a sketch has no paper size: leave out `format` and `landscape`".into());
        }
        return new_sketch(name, cx);
    }
    new_page(name, format, landscape, cx)
}

/// `{"name": text}`: an empty figure of that name, on top.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let name: String = Fields::of(args).and_then(|f| f.req("name")).map_err(|e| e.to_string())?;
    Ok(vec![new(name, cx)?.1])
}

/// The figure's id and the edit that makes it.
pub(crate) fn new(name: String, cx: &mut Cx) -> Result<(SheetId, Edit), String> {
    on_plane(name, Frame::plan(Default::default()), cx)
}

pub(crate) fn on_plane(name: String, frame: Frame, cx: &mut Cx) -> Result<(SheetId, Edit), String> {
    if name.trim().is_empty() {
        return Err("a figure needs a name to be found by".into());
    }
    let id = SheetId(format!("sheet-{}", cx.ids.item(None).0));
    let anchor = Anchor::View { view: "plan".into(), frame };
    Ok((id.clone(), Edit::AddSheet { id, name, kind: SheetKind::Paper, anchor }))
}
