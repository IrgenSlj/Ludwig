//! Inspect and validate saved 2D documents through the shared Rust reader.

use ludwig_preview::{Reply, Request, serve_api};
use ludwig_sketchbook::json::{Out, ToJson};
use ludwig_sketchbook::model::{Body, Book, Item, ItemId, Sheet, SheetId};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use serde::Deserialize;
use std::io::{self, Write};
use std::process::ExitCode;

pub const USAGE: &str = "ludwig draft capabilities\n  ludwig draft normalize BOOK\n  ludwig draft sheets BOOK [OFFSET]\n  ludwig draft items BOOK SHEET_ID [OFFSET]\n  ludwig draft item BOOK SHEET_ID ITEM_ID\n  ludwig draft serve BOOK [--port PORT]\n  Use - for BOOK to read stdin.";

const PAGE_SIZE: usize = 64;

pub fn run(args: Vec<String>) -> Result<ExitCode, (u8, String)> {
    if let Some("serve") = args.first().map(String::as_str) {
        return serve(&args[1..]).map(|()| ExitCode::SUCCESS).map_err(|why| (2, why));
    }
    let output = report(&args).map_err(|why| (2, why))?;
    writeln!(io::stdout().lock(), "{output}").map_err(|e| (2, format!("writing draft output: {e}")))?;
    Ok(ExitCode::SUCCESS)
}

fn report(args: &[String]) -> Result<String, String> {
    let a: Vec<_> = args.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["capabilities"] => Ok(capabilities()),
        ["normalize", path] => Ok(open(path)?.to_json()),
        ["sheets", path, offset @ ..] if offset.len() <= 1 => {
            inspect(&open(path)?, Query::Sheets { offset: read_offset(offset)? })
        }
        ["items", path, sheet, offset @ ..] if offset.len() <= 1 => {
            inspect(&open(path)?, Query::Items { sheet: (*sheet).into(), offset: read_offset(offset)? })
        }
        ["item", path, sheet, id] => inspect(&open(path)?, Query::Item { sheet: (*sheet).into(), id: (*id).into() }),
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
}

fn inspect(book: &Book, query: Query) -> Result<String, String> {
    let mut out = Out::default();
    match query {
        Query::Sheets { offset } => {
            let sheets = book.sheets.iter().filter(|s| !s.head.meta.deleted).map(SheetSummary);
            page(&mut out, "ludwig.draft-sheets/1", offset, sheets);
        }
        Query::Items { sheet, offset } => {
            let sheet = live_sheet(book, &sheet)?;
            page(&mut out, "ludwig.draft-items/1", offset, sheet.live().map(ItemSummary));
        }
        Query::Item { sheet, id } => {
            let sheet = live_sheet(book, &sheet)?;
            let id = ItemId(id);
            let item = sheet
                .item(&id)
                .filter(|item| !item.meta.deleted)
                .ok_or_else(|| format!("no live item {:?} on this sheet", id.0))?;
            out.obj().field("format", &"ludwig.draft-item/1").field("sheet", &SheetSummary(sheet)).field("item", item);
        }
    }
    Ok(out.into_string())
}

fn serve(args: &[String]) -> Result<(), String> {
    let (path, port) = match args {
        [path] => (path, 0),
        [path, flag, value] if flag == "--port" => {
            (path, value.parse().map_err(|_| format!("--port needs 0..=65535, got {value:?}"))?)
        }
        _ => return Err(USAGE.to_owned()),
    };
    let book = open(path)?;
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

fn open(path: &str) -> Result<Book, String> {
    let text = if path == "-" { io::read_to_string(io::stdin().lock()) } else { std::fs::read_to_string(path) }
        .map_err(|e| format!("reading {path:?}: {e}"))?;
    Book::from_json(&text).map_err(|e| format!("{path:?}: {e}"))
}

fn live_sheet<'a>(book: &'a Book, id: &str) -> Result<&'a Sheet, String> {
    book.sheet(&SheetId(id.into())).filter(|s| !s.head.meta.deleted).ok_or_else(|| format!("no live sheet {id:?}"))
}

fn read_offset(args: &[&str]) -> Result<usize, String> {
    args.first().map_or(Ok(0), |value| value.parse().map_err(|_| format!("invalid offset {value:?}")))
}

fn page<T: ToJson>(out: &mut Out, format: &str, offset: usize, rows: impl Iterator<Item = T>) {
    let mut rows = rows.skip(offset).take(PAGE_SIZE + 1).collect::<Vec<_>>();
    let next = if rows.len() > PAGE_SIZE {
        rows.pop();
        Some(offset + PAGE_SIZE)
    } else {
        None
    };
    out.obj().field("format", &format).field("rows", &rows).field("next_offset", &next);
}

struct SheetSummary<'a>(&'a Sheet);

impl ToJson for SheetSummary<'_> {
    fn write(&self, out: &mut Out) {
        let s = &self.0.head;
        out.obj()
            .field("id", &s.meta.id)
            .field("name", &s.name)
            .field("anchor", &s.anchor)
            .field("hidden", &s.hidden)
            .field("locked", &s.locked);
    }
}

struct ItemSummary<'a>(&'a Item);

impl ToJson for ItemSummary<'_> {
    fn write(&self, out: &mut Out) {
        let kind = match self.0.body {
            Body::Stroke(_) => "stroke",
            Body::Line(_) => "line",
            Body::Path(_) => "path",
            Body::Hatch(_) => "hatch",
            Body::Note(_) => "note",
            Body::Dimension(_) => "dimension",
        };
        out.obj().field("id", &self.0.meta.id).field("kind", &kind);
    }
}
