//! `ludwig draft import BOOK FILE`: a DXF file as a figure of a saved book, by the same row, checks and save as an
//! agent's call.

use super::book::with_book;
use super::call::draw;
use super::fail::{Done, Fail};
use ludwig_agent::port::Query;
use ludwig_book::dxf::read;
use serde_json::json;
use std::io::{self, Write};
use std::path::Path;

/// The new figure's id goes to standard output; what was made and what was not read, to standard error.
pub fn run(args: &[String]) -> Done {
    let [book, file, options @ ..] = args else { return Err(Fail::usage("import")) };
    let weigh = || Fail::wrong("--weight COLOUR=HUNDREDTHS_OF_A_MM");
    if book == "-" {
        return Err(Fail::wrong("draft import needs a book file: it saves into it"));
    }
    let stem = Path::new(file).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut call = json!({ "name": stem });
    let mut weights = Vec::new();
    for option in options.chunks(2) {
        match option {
            [flag, value] if flag == "--unit" => call["unit"] = json!(value),
            [flag, value] if flag == "--name" => call["name"] = json!(value),
            // `#ff0000=35`, or `medium=50` for black.
            [flag, value] if flag == "--weight" => {
                let (colour, weight) = value.split_once('=').ok_or_else(weigh)?;
                let weight: u32 = weight.parse().map_err(|_| weigh())?;
                weights.push(json!({ "colour": colour, "weight": weight }));
            }
            _ => return Err(Fail::usage("import")),
        }
    }
    let bytes = std::fs::read(file).map_err(|e| Fail::file(format!("reading {file:?}: {e}")))?;
    if !weights.is_empty() {
        call["weights"] = json!(weights);
    }
    call["dxf"] = json!(read::text(&bytes));
    let (id, summary) = with_book(book, |doc| {
        let scope = doc.inspect(Query::Sheets { offset: 0 })?.scope;
        let made = draw(doc, &scope, &json!({ "id": "import_dxf", "args": call })).map_err(|mut why| {
            if why.message.contains("does not state its unit") {
                why.message += " (--unit)";
            }
            why
        })?;
        let id = made.record["figures"][0]["id"].as_str().expect("an import makes a figure").to_owned();
        Ok((id, made.summary))
    })?;
    eprintln!("{summary}");
    writeln!(io::stdout().lock(), "{id}").map_err(|e| Fail::file(format!("writing the figure's id: {e}")))
}
