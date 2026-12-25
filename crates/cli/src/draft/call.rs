//! `ludwig draft new BOOK` and `ludwig draft call BOOK ROW ARGS`: a new drawing, and one command on a saved one, by the same
//! rows, checks and save as an agent's call (DECISIONS "Every change can be made by hand and by a program").

use super::book::{pad, with_book};
use super::disk::encode;
use ludwig_agent::port::{Document, Proposed, Query, Refusal, Scope};
use ludwig_agent::tools::Table;
use ludwig_book::file::File;
use ludwig_local::saved_file::{OpenedFile, SaveError};
use serde_json::{Value, json};
use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;

/// An empty drawing. A file that is there stays as it is. A name with no ending gets Ludwig's own, `.mies`.
pub fn new(args: &[String]) -> Result<(), String> {
    let [path] = args else { return Err(super::USAGE.to_owned()) };
    if path == "-" {
        return Err("draft new needs a book file: it makes it".into());
    }
    let mut path = PathBuf::from(path);
    let named = path.extension().is_some();
    if !named {
        path.set_extension("mies");
    }
    let there = || format!("{path:?} is there already: nothing was written");
    let mut file = OpenedFile::open(&path).map_err(|e| format!("opening {path:?}: {e}"))?;
    if file.bytes().is_some() {
        return Err(there());
    }
    let pad = pad();
    let book = File { book: format!("{}\n", pad.book().to_json()).into(), parts: Vec::new() };
    file.save(encode(&path, book)?).map_err(|why| match why {
        SaveError::Changed => there(),
        SaveError::Io(e) => format!("writing {path:?}: {e}"),
        SaveError::Uncertain(e) => format!("{path:?} is written, but the disk did not say it is kept: {e}"),
    })?;
    if !named {
        eprintln!("made {}", path.display());
    }
    writeln!(io::stdout().lock(), "{}", pad.active_sheet().0).map_err(|e| format!("writing the sheet's id: {e}"))
}

struct Asked {
    book: String,
    row: String,
    args: Value,
    sheet: Option<String>,
    layer: Option<String>,
    checks: Value,
    then: Value,
}

impl Asked {
    fn read(args: &[String]) -> Result<Self, String> {
        let [book, row, rest @ ..] = args else { return Err(super::USAGE.to_owned()) };
        if book == "-" {
            return Err("draft call needs a book file: it saves into it".into());
        }
        let (text, options) = match rest {
            [text, options @ ..] if !text.starts_with("--") => (text.as_str(), options),
            options => ("{}", options),
        };
        let read = |what: &str, text: &str| serde_json::from_str(text).map_err(|e| format!("{what} is no JSON: {e}"));
        let mut asked = Self {
            book: book.clone(),
            row: row.clone(),
            args: read("ARGS", text)?,
            sheet: None,
            layer: None,
            checks: json!([]),
            then: json!([]),
        };
        for option in options.chunks(2) {
            match option {
                [flag, id] if flag == "--sheet" => asked.sheet = Some(id.clone()),
                [flag, name] if flag == "--layer" => asked.layer = Some(name.clone()),
                [flag, checks] if flag == "--checks" => asked.checks = read("--checks", checks)?,
                [flag, then] if flag == "--then" => asked.then = rows(read("--then", then)?)?,
                _ => return Err(super::USAGE.to_owned()),
            }
        }
        Ok(asked)
    }
}

/// The rows of `--then`, `[{"row": "extrude", "args": {…}}]` as an agent sends them, as the drawing takes them.
fn rows(then: Value) -> Result<Value, String> {
    let shape =
        || "--then wants [{\"row\": ROW, \"args\": ARGS}], each with a \"layer\" or a \"sheet\" if need be".to_owned();
    let Value::Array(mut all) = then else { return Err(shape()) };
    for step in &mut all {
        let fields = step.as_object_mut().ok_or_else(shape)?;
        let row = fields.remove("row").ok_or_else(shape)?;
        if fields.keys().any(|k| !["args", "layer", "sheet"].contains(&&**k)) {
            return Err(shape());
        }
        fields.insert("id".into(), row);
    }
    Ok(all.into())
}

/// The record of what was made, or what was read, goes to standard output; the line for the person to standard error.
pub fn run(args: &[String]) -> Result<(), String> {
    let asked = Asked::read(args)?;
    let record = with_book(&asked.book, |doc| {
        let table = Table::new(&ludwig_drafting::ARGUMENTS);
        let row = doc.rows().into_iter().find(|r| r.id == asked.row).ok_or_else(|| {
            let near = table.unknown(&asked.row).message;
            near.replace(
                "rows without ids lists them all",
                "ludwig draft capabilities lists them, each with an example",
            )
        })?;
        table.fits(row.id, &asked.args, "").map_err(said)?;
        for (i, step) in asked.then.as_array().into_iter().flatten().enumerate() {
            let (id, args) = (step["id"].as_str().unwrap_or_default(), step.get("args").unwrap_or(&Value::Null));
            table.fits(id, args, &format!("then[{i}].")).map_err(said)?;
        }
        if let Some(sheet) = &asked.sheet {
            doc.open(sheet).map_err(said)?;
        }
        let scope = doc.inspect(Query::Sheets { offset: 0 }).map_err(said)?.scope;
        if row.reads {
            return Ok(doc.measure(&scope, row.id, &asked.args).map_err(said)?.values);
        }
        let mut request = json!({ "id": row.id, "args": asked.args, "checks": asked.checks, "then": asked.then });
        if let Some(layer) = &asked.layer {
            request["layer"] = json!(layer);
        }
        let made = draw(doc, &scope, &request)?;
        eprintln!("{}", made.summary);
        Ok(made.record)
    })?;
    writeln!(io::stdout().lock(), "{record}").map_err(|e| format!("writing what was made: {e}"))
}

/// Proposes it, asks the person where it deletes, and saves it when every check is met.
pub(super) fn draw(doc: &mut dyn Document, scope: &Scope, request: &Value) -> Result<Proposed, String> {
    let made = doc.propose(scope, request).map_err(said)?;
    if !made.ok {
        return Err(format!("a check is not met, so nothing was saved: {}\n{}", made.summary, made.record["checks"]));
    }
    if made.deletes && !yes(&made.summary)? {
        return Err("nothing was saved".into());
    }
    doc.commit(scope, &made.id).map_err(said)?;
    Ok(made)
}

/// A deletion waits for a person: one at the keyboard, not a program that writes to this one.
fn yes(summary: &str) -> Result<bool, String> {
    if !io::stdin().is_terminal() {
        return Err(format!("{summary}\nIt deletes, so a person has to say yes: run it in a terminal"));
    }
    eprint!("{summary}\nDo it? y/N ");
    let mut answer = String::new();
    io::stdin().read_line(&mut answer).map_err(|e| format!("reading the answer: {e}"))?;
    Ok(matches!(answer.trim(), "y" | "Y" | "yes"))
}

fn said(why: Refusal) -> String {
    why.message
}
