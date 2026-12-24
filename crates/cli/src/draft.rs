//! Inspect, issue and edit saved 2D documents.

mod agent;
mod book;
mod call;
mod disk;
mod import;
mod mcp;
mod open;
mod relay;

use ludwig_book::dxf::{Dxf, dxf};
use ludwig_book::inspect::{self, Missing};
use ludwig_book::json;
use ludwig_book::laser::{BEAM, laser};
use ludwig_book::model::{Book, SheetId};
use ludwig_book::page::{self, Page};
use ludwig_local::{Reply, Request, serve_api};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::process::ExitCode;

pub const USAGE: &str = "ludwig draft capabilities\n  ludwig draft new BOOK\n  ludwig draft call BOOK ROW [ARGS] [--sheet SHEET_ID] [--layer NAME] [--checks CHECKS] [--then ROWS]\n  ludwig draft normalize BOOK\n  ludwig draft sheets BOOK [OFFSET]\n  ludwig draft items BOOK SHEET_ID [OFFSET]\n  ludwig draft item BOOK SHEET_ID ITEM_ID\n  ludwig draft parts BOOK [OFFSET]\n  ludwig draft layers BOOK [OFFSET]\n  ludwig draft svg BOOK SHEET_ID\n  ludwig draft pdf BOOK SHEET_ID\n  ludwig draft dxf BOOK SHEET_ID\n  ludwig draft laser BOOK SHEET_ID [--beam MM]\n  ludwig draft step BOOK\n  ludwig draft import BOOK FILE.dxf [--unit mm|cm|m|in|ft] [--name NAME] [--weight COLOUR=N]...\n  ludwig draft serve BOOK [--port PORT]\n  ludwig draft open BOOK [--port PORT] [--new-token] [--approve window|checked|ask|propose] [--steps one|two] [--page FOLDER] [--models URL] [--until stdin-closes]\n  ludwig draft mcp BOOK [--approve checked|ask|propose] [--steps one|two]\n  ludwig draft agent BOOK --script TASK.json\n  ludwig draft agent BOOK --model NAME --url URL --task TEXT\n  BOOK is a Ludwig file, NAME.mies; one of before, NAME.json, still opens. Use - for it to read stdin with the read commands.";

pub fn run(args: Vec<String>) -> Result<ExitCode, (u8, String)> {
    match args.first().map(String::as_str) {
        Some("serve") => return serve(&args[1..]).map(|()| ExitCode::SUCCESS).map_err(|why| (2, why)),
        Some("open") => return open::run(&args[1..]).map(|()| ExitCode::SUCCESS).map_err(|why| (2, why)),
        Some("mcp") => return mcp::run(&args[1..]).map(|()| ExitCode::SUCCESS).map_err(|why| (2, why)),
        Some("agent") => return agent::run(&args[1..]).map_err(|why| (2, why)),
        Some(kind @ ("svg" | "pdf")) => {
            return issued(&args[1..], kind == "pdf").map(|()| ExitCode::SUCCESS).map_err(|why| (2, why));
        }
        Some("dxf") => {
            return exchanged(&args[1..]).map(|()| ExitCode::SUCCESS).map_err(|why| (2, why));
        }
        Some("laser") => return burnt(&args[1..]).map(|()| ExitCode::SUCCESS).map_err(|why| (2, why)),
        Some("step") => return stepped(&args[1..]).map(|()| ExitCode::SUCCESS).map_err(|why| (2, why)),
        Some("new") => return call::new(&args[1..]).map(|()| ExitCode::SUCCESS).map_err(|why| (2, why)),
        Some("call") => return call::run(&args[1..]).map(|()| ExitCode::SUCCESS).map_err(|why| (2, why)),
        Some("import") => return import::run(&args[1..]).map(|()| ExitCode::SUCCESS).map_err(|why| (2, why)),
        _ => {}
    }
    let output = report(&args).map_err(|why| (2, why))?;
    writeln!(io::stdout().lock(), "{output}").map_err(|e| (2, format!("writing draft output: {e}")))?;
    Ok(ExitCode::SUCCESS)
}

fn report(args: &[String]) -> Result<String, String> {
    let a: Vec<_> = args.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["capabilities"] => Ok(capabilities()),
        ["normalize", path] => Ok(read(path)?.to_json()),
        ["sheets", path, offset @ ..] if offset.len() <= 1 => {
            inspect(&read(path)?, Query::Sheets { offset: read_offset(offset)? })
        }
        ["items", path, sheet, offset @ ..] if offset.len() <= 1 => {
            inspect(&read(path)?, Query::Items { sheet: (*sheet).into(), offset: read_offset(offset)? })
        }
        ["parts", path, offset @ ..] if offset.len() <= 1 => {
            inspect(&read(path)?, Query::Parts { offset: read_offset(offset)? })
        }
        ["layers", path, offset @ ..] if offset.len() <= 1 => {
            inspect(&read(path)?, Query::Layers { offset: read_offset(offset)? })
        }
        ["item", path, sheet, id] => inspect(&read(path)?, Query::Item { sheet: (*sheet).into(), id: (*id).into() }),
        _ => Err(USAGE.to_owned()),
    }
}

fn capabilities() -> String {
    let catalogue = Catalogue::with(&ludwig_drafting::ENTRIES);
    let rows = || catalogue.entries().iter().filter_map(|e| e.call().map(|call| (e, call)));
    let callable = rows().map(|(e, _)| e.id).collect::<Vec<_>>();
    let details = rows()
        .map(|(e, call)| {
            let example: serde_json::Value = serde_json::from_str(call.example).expect("an example is a JSON object");
            serde_json::json!({"id": e.id, "name": e.name, "example": example})
        })
        .collect::<Vec<_>>();
    let references = ludwig_drafting::call::reference_kinds().collect::<Vec<_>>();
    serde_json::json!({
        "format": "ludwig.draft-capabilities/1",
        "callable": callable,
        "rows": details,
        "reference_kinds": references,
    })
    .to_string()
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Query {
    Sheets {
        #[serde(default)]
        offset: usize,
    },
    Items {
        sheet: String,
        #[serde(default)]
        offset: usize,
    },
    Item {
        sheet: String,
        id: String,
    },
    Parts {
        #[serde(default)]
        offset: usize,
    },
    Layers {
        #[serde(default)]
        offset: usize,
    },
}

fn inspect(book: &Book, query: Query) -> Result<String, String> {
    Ok(match query {
        Query::Sheets { offset } => json::to_string(&inspect::sheets(book, offset)),
        Query::Parts { offset } => json::to_string(&inspect::parts(book, None, offset)),
        Query::Layers { offset } => json::to_string(&inspect::layers(book, offset)),
        Query::Items { sheet, offset } => {
            let sheet = inspect::sheet(book, &sheet).ok_or_else(|| format!("no live sheet {sheet:?}"))?;
            json::to_string(&sheet.items(book, offset))
        }
        Query::Item { sheet, id } => {
            let detail = inspect::item(book, &sheet, &id).map_err(|missing| match missing {
                Missing::Sheet => format!("no live sheet {sheet:?}"),
                Missing::Item => format!("no live item {id:?} on this sheet"),
            })?;
            json::to_string(&detail)
        }
    })
}

fn serve(args: &[String]) -> Result<(), String> {
    let (path, port) = match args {
        [path] => (path, 0),
        [path, flag, value] if flag == "--port" => {
            (path, value.parse().map_err(|_| format!("--port needs 0..=65535, got {value:?}"))?)
        }
        _ => return Err(USAGE.to_owned()),
    };
    let book = read(path)?;
    serve_api(port, |url| eprintln!("{url}"), |req| route(&book, req)).map_err(|e| format!("draft serve: {e}"))
}

fn route(book: &Book, req: &Request) -> Reply {
    let body = match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/api/draft/capabilities") => capabilities(),
        ("POST", "/api/draft/inspect") => {
            let query = match serde_json::from_slice(&req.body) {
                Ok(query) => query,
                Err(e) => return Reply::error(400, "bad_request", &e.to_string()),
            };
            match inspect(book, query) {
                Ok(body) => body,
                Err(why) => return Reply::error(404, "not_found", &why),
            }
        }
        _ => return Reply::error(404, "not_found", &req.path),
    };
    Reply { status: 200, headers: vec![("Content-Type", "application/json".into())], body: body.into_bytes() }
}

/// A paper sheet's issued page as SVG, or PDF when `pdf`, on stdout byte for byte; what the page leaves out is named
/// on stderr.
/// The book and the live sheet a writer is asked for.
fn asked(args: &[String]) -> Result<(Book, SheetId), String> {
    let [path, sheet] = args else { return Err(USAGE.to_owned()) };
    let (book, id) = (read(path)?, SheetId(sheet.clone()));
    match book.sheet(&id).filter(|s| !s.head.meta.deleted) {
        Some(_) => Ok((book, id)),
        None => Err(format!("no live sheet {sheet:?}")),
    }
}

/// A figure or a page as DXF on standard output; what is lost on standard error, one line a kind with its items.
fn exchanged(args: &[String]) -> Result<(), String> {
    let (book, id) = asked(args)?;
    let sheet = book.sheet(&id).expect("asked for a live sheet");
    told(&dxf(&book, sheet).map_err(|why| why.to_string())?, "lost")
}

/// What of a sheet is to be cut, scored and engraved, as DXF for the machine; what is not as drawn on standard error.
fn burnt(args: &[String]) -> Result<(), String> {
    let (args, beam) = match args {
        [rest @ .., flag, beam] if flag == "--beam" => {
            (rest, beam.parse().map_err(|_| format!("a beam is a number of mm, not {beam:?}"))?)
        }
        _ => (args, BEAM),
    };
    let (book, id) = asked(args)?;
    let sheet = book.sheet(&id).expect("asked for a live sheet");
    told(&laser(&book, sheet, beam)?, "not as drawn")
}

fn told(file: &Dxf, how: &str) -> Result<(), String> {
    io::stdout().lock().write_all(&file.bytes).map_err(|e| format!("writing the DXF: {e}"))?;
    let mut kinds: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (item, what) in &file.lost {
        kinds.entry(what).or_default().push(&item.0);
    }
    for (what, items) in kinds {
        eprintln!("{how}: {what}: {}", items.join(" "));
    }
    Ok(())
}

/// The book's solids as STEP on standard output; why a part is left out on standard error, a line each.
fn stepped(args: &[String]) -> Result<(), String> {
    let [path] = args else { return Err(USAGE.to_owned()) };
    let book = read(path)?;
    let mut solids = ludwig_engine::solids::Solids::new(Box::new(ludwig_kernel::SolidKernel::default()));
    solids.follow(&book);
    let file = solids.step(&book, "").map_err(|why| why.detail)?;
    io::stdout().lock().write_all(file.text.as_bytes()).map_err(|e| format!("writing the STEP file: {e}"))?;
    for why in &file.left_out {
        eprintln!("left out: {why}");
    }
    Ok(())
}

fn issued(args: &[String], pdf: bool) -> Result<(), String> {
    let (book, id) = asked(args)?;
    let sheet = book.sheet(&id).expect("asked for a live sheet");
    let page = Page::of(&book, sheet).map_err(|why| why.to_string())?;
    let bytes = if pdf { page::pdf::pdf(&page) } else { page::svg::svg(&page).into_bytes() };
    io::stdout().lock().write_all(&bytes).map_err(|e| format!("writing the page: {e}"))?;
    let left: Vec<_> = page.left_out.iter().map(|id| id.0.as_str()).collect();
    if !left.is_empty() {
        eprintln!("left out (no ink on paper yet): {}", left.join(" "));
    }
    Ok(())
}

fn read(path: &str) -> Result<Book, String> {
    let mut bytes = Vec::new();
    let read =
        if path == "-" { io::stdin().lock().read_to_end(&mut bytes).map(|_| bytes) } else { std::fs::read(path) };
    disk::book(&read.map_err(|e| format!("reading {path:?}: {e}"))?).map_err(|e| format!("{path:?}: {e}"))
}

fn read_offset(args: &[&str]) -> Result<usize, String> {
    args.first().map_or(Ok(0), |value| value.parse().map_err(|_| format!("invalid offset {value:?}")))
}
