//! The title block by call: the words of the strip at the page's bottom right (PLAN D1b). By hand they are typed in the
//! sheet's settings. The strip itself is drawn from the sheet ([`ludwig_book::title`]).

use crate::fields;
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::title::{self, FIELDS};
use ludwig_ops::table::ludwig;
use ludwig_plane::letter::{self, Unset};
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Takes};

/// The command as it is offered.
pub(crate) const ENTRY: Entry =
    Entry::program(&ludwig::TITLE_BLOCK, Call::new(call, r#"{"project":"House","number":"A-101","revision":"B"}"#));

/// What a program writes to call `title_block`.
pub(crate) const TAKES: Takes = Takes {
    id: "title_block",
    fields: &[
        (
            "studio",
            r#"{"type":"string","description":"Whose drawing it is. Studio, project and drawn_by are typed on one page: left empty, a page shows those of the book's first page that has them. The scale and the paper's size are read from the page."}"#,
        ),
        ("project", r#"{"type":"string"}"#),
        ("drawn_by", r#"{"type":"string"}"#),
        fields::NUMBER,
        ("revision", r#"{"type":"string"}"#),
        (
            "date",
            r#"{"type":"string","description":"As it is to be read, such as 2026-12-22. Ask the person rather than guess it."}"#,
        ),
        ("title", r#"{"type":"string","minLength":1,"description":"What the drawing shows. It is the sheet's name."}"#),
        fields::REMOVE,
    ],
};

const NOT_PAPER: &str = "a title block stands on paper with a size; edit_paper gives a page one";

/// `{"studio", "project", "drawn_by", "number", "revision", "date", "title"}`, each a text and each left as it is when
/// left out; the title is the sheet's name. `{"remove": true}` takes the strip off. A note tells all it then says.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let said = |e: Error| e.to_string();
    let mut sheet = cx.active().ok_or(NOT_PAPER)?.clone();
    let id = sheet.id();
    if fields.or("remove", false).map_err(said)? {
        return Ok(sheet.head.title.map(|_| Edit::TitleSheet { sheet: id, title: None }).into_iter().collect());
    }
    let was = sheet.head.clone();
    let mut title = was.title.clone().unwrap_or_default();
    for (name, word) in FIELDS.iter().zip(&mut title.0) {
        if let Some(text) = fields.opt::<String>(name).map_err(said)? {
            *word = one_line(&text)?;
        }
    }
    if let Some(name) = fields.opt::<String>("title").map_err(said)? {
        sheet.head.name = one_line(&name)?;
        if sheet.head.name.is_empty() {
            return Err("the title is the sheet's name, which cannot be empty".into());
        }
    }
    sheet.head.title = Some(title);
    let says: Vec<String> = (title::said(cx.book, &sheet).ok_or(NOT_PAPER)?)
        .filter(|(_, words)| !words.is_empty())
        .map(|(caption, words)| format!("{caption} \"{words}\""))
        .collect();
    let mut edits = Vec::new();
    if sheet.head.name != was.name {
        edits.push(Edit::RenameSheet { sheet: id.clone(), name: sheet.head.name });
    }
    if sheet.head.title != was.title {
        edits.push(Edit::TitleSheet { sheet: id, title: sheet.head.title });
    }
    cx.notes.push(format!("it says {}", says.join(", ")));
    Ok(edits)
}

/// The words without the space around them, when the lettering can set them on one line.
fn one_line(text: &str) -> Result<String, String> {
    let text = text.trim();
    match letter::width(text, 1.0) {
        Err(Unset::Char('\n')) => Err("a title block's words stand on one line each".into()),
        Err(Unset::Char(c)) => Err(format!("the lettering has no '{c}'")),
        _ => Ok(text.to_owned()),
    }
}
