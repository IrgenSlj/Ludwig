//! Inspect, issue and edit saved 2D documents.

mod agent;
mod book;
mod call;
mod disk;
mod fail;
mod help;
mod import;
mod issue;
mod mcp;
mod open;
mod relay;
mod show;

use fail::{Done, Fail};
use ludwig_book::dxf::{Dxf, dxf};
use ludwig_book::edit::{Stamp, Views};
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

pub use help::all as usage;

pub fn run(args: Vec<String>) -> ExitCode {
    let Some((name, args)) = args.split_first() else { return ended(Err(Fail::wrong(format!("usage:\n{}", usage())))) };
    if name == "agent" {
        return agent::run(args).unwrap_or_else(|why| ended(Err(why)));
    }
    ended(match name.as_str() {
        "help" | "--help" | "-h" => help::run(args).and_then(print),
        "serve" => serve(args),
        "open" => open::run(args),
        "mcp" => mcp::run(args),
        "svg" => issued("svg", args),
        "pdf" => issued("pdf", args),
        "dxf" => exchanged(args),
        "laser" => burnt(args),
        "step" => stepped(args),
        "issue" => issue::run(args),
        "new" => call::new(args),
        "clean" => call::clean(args),
        "pack" => call::pack(args, true),
        "unpack" => call::pack(args, false),
        "call" => call::run(args),
        "import" => import::run(args),
        name => report(name, args).and_then(print),
    })
}

/// Why it did nothing goes to standard error.
fn ended(done: Done) -> ExitCode {
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("ludwig: {}", why.message);
            why.exit()
        }
    }
}

fn print(output: String) -> Done {
    writeln!(io::stdout().lock(), "{output}").map_err(|e| Fail::file(format!("writing the answer: {e}")))
}

fn report(name: &str, args: &[String]) -> Done<String> {
    let a: Vec<_> = args.iter().map(String::as_str).collect();
    match (name, a.as_slice()) {
        ("capabilities", []) => Ok(capabilities()),
        ("normalize", [path]) => Ok(read(path)?.to_json()),
        ("sheets", [path, offset @ ..]) if offset.len() <= 1 => {
            let offset = read_offset(offset)?;
            inspect(&read(path)?, Query::Sheets { offset })
        }
        ("items", [path, sheet, offset @ ..]) if offset.len() <= 1 => {
            let offset = read_offset(offset)?;
            let book = cut(read(path)?, &[SheetId((*sheet).into())]);
            inspect(&book, Query::Items { sheet: (*sheet).into(), offset })
        }
        ("parts", [path, offset @ ..]) if offset.len() <= 1 => {
            let offset = read_offset(offset)?;
            inspect(&read(path)?, Query::Parts { offset })
        }
        ("layers", [path, offset @ ..]) if offset.len() <= 1 => {
            let offset = read_offset(offset)?;
            inspect(&read(path)?, Query::Layers { offset })
        }
        ("item", [path, sheet, id]) => {
            let book = cut(read(path)?, &[SheetId((*sheet).into())]);
            inspect(&book, Query::Item { sheet: (*sheet).into(), id: (*id).into() })
        }
        ("capabilities" | "normalize" | "sheets" | "items" | "parts" | "layers" | "item", _) => Err(Fail::usage(name)),
        _ => Err(help::unknown(name)),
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

fn inspect(book: &Book, query: Query) -> Done<String> {
    let no_sheet = |sheet: &str| Fail::refused("no_sheet", format!("no live sheet {sheet:?}"));
    Ok(match query {
        Query::Sheets { offset } => json::to_string(&inspect::sheets(book, offset)),
        Query::Parts { offset } => json::to_string(&inspect::parts(book, None, offset)),
        Query::Layers { offset } => json::to_string(&inspect::layers(book, offset)),
        Query::Items { sheet, offset } => {
            let sheet = inspect::sheet(book, &sheet).ok_or_else(|| no_sheet(&sheet))?;
            json::to_string(&sheet.items(book, offset))
        }
        Query::Item { sheet, id } => {
            let detail = inspect::item(book, &sheet, &id).map_err(|missing| match missing {
                Missing::Sheet => no_sheet(&sheet),
                Missing::Item => Fail::refused("no_item", format!("no live item {id:?} on this sheet")),
            })?;
            json::to_string(&detail)
        }
    })
}

fn serve(args: &[String]) -> Done {
    let (path, port) = match args {
        [path] => (path, 0),
        [path, flag, value] if flag == "--port" => {
            (path, value.parse().map_err(|_| Fail::wrong(format!("--port needs 0..=65535, got {value:?}")))?)
        }
        _ => return Err(Fail::usage("serve")),
    };
    let book = read(path)?;
    let all: Vec<SheetId> = book.sheets.iter().map(|sheet| sheet.id()).collect();
    let book = cut(book, &all);
    serve_api(port, |url| eprintln!("{url}"), |req| route(&book, req))
        .map_err(|e| Fail::file(format!("draft serve: {e}")))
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
                Err(why) => return Reply::error(404, "not_found", &why.message),
            }
        }
        _ => return Reply::error(404, "not_found", &req.path),
    };
    Reply { status: 200, headers: vec![("Content-Type", "application/json".into())], body: body.into_bytes() }
}

/// The book with the views cut that show on these sheets: a file has what a view shows only where that view was open. Why one stays
/// empty goes to standard error.
fn cut(mut book: Book, sheets: &[SheetId]) -> Book {
    let views = ludwig_book::sight::views(&book, sheets);
    let done = book::follower().follow(&mut book, None, Views::These(&views, None), Stamp { nonce: 0, at_ms: 0 });
    if let Some(why) = done.notice {
        eprintln!("{why}");
    }
    book
}

/// The book and the live sheet that the writer `name` is asked for.
fn asked(name: &str, args: &[String]) -> Done<(Book, SheetId)> {
    let [path, sheet] = args else { return Err(Fail::usage(name)) };
    let id = SheetId(sheet.clone());
    let book = cut(read(path)?, std::slice::from_ref(&id));
    match book.sheet(&id).filter(|s| !s.head.meta.deleted) {
        Some(_) => Ok((book, id)),
        None => Err(Fail::refused("no_sheet", format!("no live sheet {sheet:?}"))),
    }
}

/// A figure or a page as DXF on standard output; what is lost on standard error, one line a kind with its items.
fn exchanged(args: &[String]) -> Done {
    let (book, id) = asked("dxf", args)?;
    let sheet = book.sheet(&id).expect("asked for a live sheet");
    told(&dxf(&book, sheet).map_err(|why| unwritten(why.to_string()))?, "lost")
}

/// What of a sheet is to be cut, scored and engraved, as DXF for the machine; what is not as drawn on standard error.
fn burnt(args: &[String]) -> Done {
    let (args, beam) = match args {
        [rest @ .., flag, beam] if flag == "--beam" => {
            (rest, beam.parse().map_err(|_| Fail::wrong(format!("a beam is a number of mm, not {beam:?}")))?)
        }
        _ => (args, BEAM),
    };
    let (book, id) = asked("laser", args)?;
    let sheet = book.sheet(&id).expect("asked for a live sheet");
    told(&laser(&book, sheet, beam).map_err(unwritten)?, "not as drawn")
}

/// The drawing holds nothing that such a file can say.
fn unwritten(why: impl Into<String>) -> Fail {
    Fail::refused("nothing_to_write", why)
}

fn told(file: &Dxf, how: &str) -> Done {
    io::stdout().lock().write_all(&file.bytes).map_err(|e| Fail::file(format!("writing the DXF: {e}")))?;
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
fn stepped(args: &[String]) -> Done {
    let [path] = args else { return Err(Fail::usage("step")) };
    let book = read(path)?;
    let mut solids = ludwig_engine::solids::Solids::new(Box::new(ludwig_kernel::SolidKernel::default()));
    solids.follow(&book);
    let file = solids.step(&book, "").map_err(|why| unwritten(why.detail))?;
    io::stdout()
        .lock()
        .write_all(file.text.as_bytes())
        .map_err(|e| Fail::file(format!("writing the STEP file: {e}")))?;
    for why in &file.left_out {
        eprintln!("left out: {why}");
    }
    Ok(())
}

/// A paper sheet's issued page as SVG or PDF on stdout byte for byte; what the page leaves out is named on stderr.
fn issued(kind: &str, args: &[String]) -> Done {
    let (book, id) = asked(kind, args)?;
    let sheet = book.sheet(&id).expect("asked for a live sheet");
    let page = Page::of(&book, sheet).map_err(|why| unwritten(why.to_string()))?;
    let bytes = if kind == "pdf" { page::pdf::pdf(&page) } else { page::svg::svg(&page).into_bytes() };
    io::stdout().lock().write_all(&bytes).map_err(|e| Fail::file(format!("writing the page: {e}")))?;
    let left: Vec<_> = page.left_out.iter().map(|id| id.0.as_str()).collect();
    if !left.is_empty() {
        eprintln!("left out (no ink on paper yet): {}", left.join(" "));
    }
    if page.short > 0 {
        eprintln!("too short to print at this scale: {}", page.short);
    }
    Ok(())
}

fn read(path: &str) -> Done<Book> {
    let mut bytes = Vec::new();
    let read =
        if path == "-" { io::stdin().lock().read_to_end(&mut bytes).map(|_| bytes) } else { std::fs::read(path) };
    let bytes = read.map_err(|e| Fail::file(format!("reading {path:?}: {e}")))?;
    disk::whole(&bytes).map(|(_, book)| book).map_err(|e| Fail::file(format!("{path:?}: {e}")))
}

fn read_offset(args: &[&str]) -> Done<usize> {
    args.first().map_or(Ok(0), |value| value.parse().map_err(|_| Fail::wrong(format!("invalid offset {value:?}"))))
}
