//! `ludwig draft import BOOK FILE`: a DXF file as a figure of a saved book, by the same row, checks and save as an
//! agent's call.

use super::book::with_book;
use ludwig_agent::port::Query;
use ludwig_book::dxf::read;
use serde_json::json;
use std::io::{self, Write};
use std::path::Path;

/// The new figure's id goes to standard output; what was made and what was not read, to standard error.
pub fn run(args: &[String]) -> Result<(), String> {
    let [book, file, options @ ..] = args else { return Err(super::USAGE.to_owned()) };
    if book == "-" {
        return Err("draft import needs a book file: it saves into it".into());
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
                let (colour, weight) = value.split_once('=').ok_or("--weight COLOUR=HUNDREDTHS_OF_A_MM")?;
                let weight: u32 = weight.parse().map_err(|_| "--weight COLOUR=HUNDREDTHS_OF_A_MM")?;
                weights.push(json!({ "colour": colour, "weight": weight }));
            }
            _ => return Err(super::USAGE.to_owned()),
        }
    }
    let bytes = std::fs::read(file).map_err(|e| format!("reading {file:?}: {e}"))?;
    if !weights.is_empty() {
        call["weights"] = json!(weights);
    }
    call["dxf"] = json!(read::text(&bytes));
    let (id, summary) = with_book(book, |doc| {
        let scope = doc.inspect(Query::Sheets { offset: 0 }).map_err(|r| r.message)?.scope;
        let made = doc.propose(&scope, &json!({ "id": "import_dxf", "args": call })).map_err(|r| {
            match r.message.as_str() {
                why if why.contains("does not state its unit") => format!("{why} (--unit)"),
                why => why.to_owned(),
            }
        })?;
        doc.commit(&scope, &made.id).map_err(|r| r.message)?;
        let id = made.record["figures"][0]["id"].as_str().ok_or("the proposal names no figure")?.to_owned();
        Ok((id, made.summary))
    })?;
    eprintln!("{summary}");
    writeln!(io::stdout().lock(), "{id}").map_err(|e| format!("writing the figure's id: {e}"))
}
