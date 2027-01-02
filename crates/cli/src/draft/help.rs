//! The commands of `ludwig draft`, how each is written and what it does; and the rows of `draft call`, one at a time.

use super::fail::{Done, Fail};
use ludwig_agent::pad::PadDocument;
use ludwig_agent::tools::{CallError, ROWS, Table};
use serde_json::json;

/// Name, what follows it, and what it does.
const COMMANDS: [(&str, &str, &str); 23] = [
    ("help", "[COMMAND | ROW]", "Shows the commands, or one command or row with what it takes."),
    ("capabilities", "", "Lists the rows of draft call as JSON, each with an example."),
    ("new", "BOOK", "Makes an empty drawing and prints its sheet's id."),
    (
        "call",
        "BOOK ROW [ARGS] [--sheet SHEET_ID] [--layer NAME] [--checks CHECKS] [--then ROWS]",
        "Draws or measures with one row, or several as one step, and saves. A refusal is JSON as well.",
    ),
    (
        "clean",
        "BOOK NEW",
        "Writes a copy to hand on: without what was deleted, and without the talks. BOOK stays as it is.",
    ),
    (
        "pack",
        "BOOK NEW",
        "Writes a small copy, for a huge project or to send. It opens as any other, takes longer to save, and stays packed.",
    ),
    ("unpack", "BOOK NEW", "Writes a copy that is not packed, as for daily use."),
    ("normalize", "BOOK", "Prints the book as it is written today."),
    ("sheets", "BOOK [OFFSET]", "Lists the sheets."),
    ("items", "BOOK SHEET_ID [OFFSET]", "Lists what lies on a sheet."),
    ("item", "BOOK SHEET_ID ITEM_ID", "Shows one item whole."),
    ("parts", "BOOK [OFFSET]", "Lists the parts of the model."),
    ("layers", "BOOK [OFFSET]", "Lists the layers."),
    ("svg", "BOOK SHEET_ID", "Writes a paper sheet as SVG."),
    ("pdf", "BOOK SHEET_ID", "Writes a paper sheet as PDF."),
    ("dxf", "BOOK SHEET_ID", "Writes a figure or a sheet as DXF, and says what is lost."),
    ("laser", "BOOK SHEET_ID [--beam MM]", "Writes what a laser cuts, scores and engraves, as DXF."),
    ("step", "BOOK", "Writes the solids as STEP."),
    (
        "issue",
        "BOOK [SHEET_ID...] [--partial]",
        "Writes all sheets, or these, as one zip: a PDF each and a receipt. It is refused where a drawing is not as the model has it.",
    ),
    (
        "import",
        "BOOK FILE.dxf [--unit mm|cm|m|in|ft] [--name NAME] [--weight COLOUR=N]...",
        "Reads a DXF file as a new figure and prints its id.",
    ),
    ("serve", "BOOK [--port PORT]", "Serves the book to read, on this computer."),
    (
        "open",
        "BOOK [--port PORT] [--new-token] [--approve window|checked|ask|propose] [--steps one|two] [--page FOLDER] [--models URL] [--show] [--idle SECONDS] [--until stdin-closes]",
        "Opens the drawing in a browser, and to agents.",
    ),
    (
        "mcp",
        "BOOK [--approve checked|ask|propose] [--steps one|two]",
        "Lets an agent draw, over standard input and output.",
    ),
];
/// The one command with two ways.
const AGENT: [&str; 2] = ["BOOK --script TASK.json", "BOOK --model NAME --url URL --task TEXT"];
const AGENT_DOES: &str = "Gives a model a task on the drawing.";

const BOOK: &str = "BOOK is a Ludwig file, NAME.mies; one of before, NAME.json, still opens. Use - for it to read stdin with the read commands.
Ends with 0 done, 1 refused by the drawing, 2 a wrong use, 3 a file that fails.";

/// Every way of every command, and what it does.
fn ways() -> impl Iterator<Item = (&'static str, String, &'static str)> {
    let agent = AGENT.map(|takes| ("agent", takes, AGENT_DOES));
    let way = |(name, takes, does)| (name, format!("ludwig draft {name} {takes}").trim_end().to_owned(), does);
    COMMANDS.into_iter().chain(agent).map(way)
}

/// The commands, a line each.
pub fn all() -> String {
    ways().map(|(_, way, _)| format!("  {way}\n")).collect::<String>() + "  " + &BOOK.replace('\n', "\n  ")
}

/// How the command `name` is written.
pub fn usage(name: &str) -> String {
    let ways: Vec<_> = ways().filter(|(of, ..)| *of == name).map(|(_, way, _)| way).collect();
    format!("usage: {}", ways.join("\n       "))
}

/// No command is called `name`: one that begins so, or that it begins with, is told.
pub fn unknown(name: &str) -> Fail {
    let near = |of: &&str| !name.is_empty() && (of.starts_with(name) || name.starts_with(*of));
    let near: Vec<_> = COMMANDS.iter().map(|(of, ..)| *of).chain(["agent"]).filter(near).collect();
    let near = if near.is_empty() { String::new() } else { format!("; near it: {}", near.join(", ")) };
    Fail::wrong(format!("no command {name:?}{near}. ludwig draft help lists them all"))
}

/// The answer to `draft help`.
pub fn run(args: &[String]) -> Done<String> {
    match args {
        [] => Ok(format!("usage:\n{}", all())),
        [name] => {
            let does = ways().find(|(of, ..)| of == name).map(|(_, _, does)| format!("{does}\n{}", usage(name)));
            match (does, row(name)) {
                (Some(command), Ok(row)) => Ok(format!("{command}\n\n{row}")),
                (Some(command), Err(_)) => Ok(command),
                (None, row) => row,
            }
        }
        _ => Err(Fail::usage("help")),
    }
}

/// What a row of `draft call` does, an example as a shell takes it, and its fields.
fn row(id: &str) -> Done<String> {
    let mut table = Table::new(&ludwig_drafting::ARGUMENTS);
    let does = ludwig_drafting::ARGUMENTS.rows.iter().find(|r| r.id == id).ok_or_else(|| no_row(&table, id))?.does;
    let mut pad = super::book::pad();
    let told =
        table.call(&mut PadDocument::new(&mut pad), ROWS.name, &json!({ "ids": [id] })).map_err(|e| match e {
            CallError::Refused(why) => why.into(),
            _ => Fail::wrong(format!("no help for {id:?}")),
        })?;
    let row = &told["rows"][0];
    let mut said =
        format!("{does}\nludwig draft call BOOK {id} '{}'", row["example"].to_string().replace('\'', "'\\''"));
    for (name, takes) in row["args"].as_object().into_iter().flatten() {
        said += &format!("\n  {name}: {}", takes.as_str().unwrap_or_default());
    }
    if let Some(references) = told["references"].as_str() {
        said += &format!("\n{references}");
    }
    Ok(said)
}

/// No row of `draft call` has this id.
pub fn no_row(table: &Table, id: &str) -> Fail {
    let mut fail = Fail::from(table.unknown(id));
    here(&mut fail);
    fail
}

/// An agent asks for the rows with a tool, a person with a command.
pub fn here(fail: &mut Fail) {
    let mine = "ludwig draft capabilities lists them all, ludwig draft help ROW tells of one";
    fail.message = fail.message.replace("rows without ids lists them all", mine);
}
