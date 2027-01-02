//! `ludwig draft new BOOK` and `ludwig draft call BOOK ROW ARGS`: a new drawing, and one command on a saved one, by the same
//! rows, checks and save as an agent's call (DECISIONS "Every change can be made by hand and by a program").

use super::book::{pad, with_book};
use super::disk::{encode, whole};
use super::fail::{Done, Fail};
use super::help;
use ludwig_agent::port::{Document, Proposed, Query, Scope};
use ludwig_agent::tools::Table;
use ludwig_book::file::{File, Handed};
use ludwig_book::format;
use ludwig_book::model::Book;
use ludwig_local::saved_file::{OpenedFile, SaveError};
use ludwig_sketchbook::pad::Command;
use serde_json::{Value, json};
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};

/// An empty project, as the page's: Top, the other views once they are asked for, and no solid. A file that is there stays as it is. A name with no ending gets Ludwig's own, `.mies`.
pub fn new(args: &[String]) -> Done {
    let [path] = args else { return Err(Fail::usage("new")) };
    if path == "-" {
        return Err(Fail::wrong("draft new needs a book file: it makes it"));
    }
    let mut path = PathBuf::from(path);
    let named = path.extension().is_some();
    if !named {
        path.set_extension("mies");
    }
    let mut pad = pad();
    pad.command(Command::Program { program: "ludwig".into() }).expect("a program of ours");
    make(&path, File { book: format!("{}\n", pad.book().to_json()).into(), parts: Vec::new(), packed: false })?;
    if !named {
        eprintln!("made {}", path.display());
    }
    writeln!(io::stdout().lock(), "{}", pad.active_sheet().0)
        .map_err(|e| Fail::file(format!("writing the sheet's id: {e}")))
}

/// Writes the copy of a book to hand on ([`File::clean`]), and says what is not in it.
pub fn clean(args: &[String]) -> Done {
    let [from, to] = args else { return Err(Fail::usage("clean")) };
    let bytes = std::fs::read(from).map_err(|e| Fail::file(format!("reading {from:?}: {e}")))?;
    let unread = |why: String| Fail::file(format!("{from:?}: {why}"));
    let handed = ludwig_book::file::read(&bytes).map_err(|e| unread(e.to_string()))?.clean();
    let Handed { file, told } = handed.map_err(|e| unread(e.to_string()))?;
    Book::from_json(&file.book).map_err(|e| unread(e.to_string()))?;
    make(Path::new(to), file)?;
    eprintln!("{told}");
    Ok(())
}

/// Writes a copy of a book that is `packed`, its strokes in steps then, or one that is not. All that is beside the book goes along.
pub fn pack(args: &[String], packed: bool) -> Done {
    let [from, to] = args else { return Err(Fail::usage(if packed { "pack" } else { "unpack" })) };
    let bytes = std::fs::read(from).map_err(|e| Fail::file(format!("reading {from:?}: {e}")))?;
    let unread = |why: String| Fail::file(format!("{from:?}: {why}"));
    let (file, _) = whole(&bytes).map_err(unread)?;
    let book = if packed { format::in_steps(&file.book).map_err(|e| unread(e.to_string()))?.into() } else { file.book };
    make(Path::new(to), File { packed, book, ..file })
}

/// Writes a file where none is.
fn make(path: &Path, file: File<'_>) -> Done {
    let there = || Fail::file(format!("{path:?} is there already: nothing was written"));
    let mut opened = OpenedFile::open(path).map_err(|e| Fail::file(format!("opening {path:?}: {e}")))?;
    if opened.bytes().is_some() {
        return Err(there());
    }
    opened.save(encode(path, file).map_err(Fail::file)?).map_err(|why| match why {
        SaveError::Changed => there(),
        SaveError::Io(e) => Fail::file(format!("writing {path:?}: {e}")),
        SaveError::Uncertain(e) => Fail::file(format!("{path:?} is written, but the disk did not say it is kept: {e}")),
    })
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
    fn read(args: &[String]) -> Done<Self> {
        let [book, row, rest @ ..] = args else { return Err(Fail::usage("call")) };
        if book == "-" {
            return Err(Fail::wrong("draft call needs a book file: it saves into it"));
        }
        let (text, options) = match rest {
            [text, options @ ..] if !text.starts_with("--") => (text.as_str(), options),
            options => ("{}", options),
        };
        let read = |what: &str, text: &str| {
            serde_json::from_str(text).map_err(|e| Fail::wrong(format!("{what} is no JSON: {e}")))
        };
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
                _ => return Err(Fail::usage("call")),
            }
        }
        Ok(asked)
    }
}

/// The rows of `--then`, `[{"row": "extrude", "args": {…}}]` as an agent sends them, as the drawing takes them.
fn rows(then: Value) -> Done<Value> {
    let shape =
        || Fail::wrong(r#"--then wants [{"row": ROW, "args": ARGS}], each with a "layer" or a "sheet" if need be"#);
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

/// The record of what was made, or what was read, goes to standard output, as does a refusal; the line for the person to
/// standard error.
pub fn run(args: &[String]) -> Done {
    let done = Asked::read(args).and_then(called);
    let record = done.as_ref().map_or_else(Fail::data, Value::clone);
    let told = writeln!(io::stdout().lock(), "{record}");
    done?;
    told.map_err(|e| Fail::file(format!("writing what was made: {e}")))
}

fn called(asked: Asked) -> Done<Value> {
    with_book(&asked.book, |doc| {
        let table = Table::new(&ludwig_drafting::ARGUMENTS);
        let row = doc.rows().into_iter().find(|r| r.id == asked.row);
        let row = row.ok_or_else(|| help::no_row(&table, &asked.row))?;
        table.fits(row.id, &asked.args, "")?;
        for (i, step) in asked.then.as_array().into_iter().flatten().enumerate() {
            let (id, args) = (step["id"].as_str().unwrap_or_default(), step.get("args").unwrap_or(&Value::Null));
            table.fits(id, args, &format!("then[{i}].")).map_err(|why| {
                let mut fail = Fail::from(why);
                fail.step = Some(i + 1);
                help::here(&mut fail);
                fail
            })?;
        }
        if let Some(sheet) = &asked.sheet {
            doc.open(sheet)?;
        }
        let scope = doc.inspect(Query::Sheets { offset: 0 })?.scope;
        if row.reads {
            return Ok(doc.measure(&scope, row.id, &asked.args)?.values);
        }
        let mut request = json!({ "id": row.id, "args": asked.args, "checks": asked.checks, "then": asked.then });
        if let Some(layer) = &asked.layer {
            request["layer"] = json!(layer);
        }
        let made = draw(doc, &scope, &request)?;
        eprintln!("{}", made.summary);
        Ok(made.record)
    })
}

/// Proposes it, asks the person where it deletes, and saves it when every check is met.
pub(super) fn draw(doc: &mut dyn Document, scope: &Scope, request: &Value) -> Done<Proposed> {
    let made = doc.propose(scope, request)?;
    if !made.ok {
        let why = format!("a check is not met, so nothing was saved: {}\n{}", made.summary, made.record["checks"]);
        return Err(Fail::refused("check_failed", why));
    }
    if made.deletes && !yes(&made.summary)? {
        return Err(Fail::refused("declined", "nothing was saved"));
    }
    doc.commit(scope, &made.id)?;
    Ok(made)
}

/// A deletion waits for a person: one at the keyboard, not a program that writes to this one.
fn yes(summary: &str) -> Done<bool> {
    if !io::stdin().is_terminal() {
        let why = format!("{summary}\nIt deletes, so a person has to say yes: run it in a terminal");
        return Err(Fail::refused("needs_a_person", why));
    }
    eprint!("{summary}\nDo it? y/N ");
    let mut answer = String::new();
    io::stdin().read_line(&mut answer).map_err(|e| Fail::file(format!("reading the answer: {e}")))?;
    Ok(matches!(answer.trim(), "y" | "Y" | "yes"))
}
