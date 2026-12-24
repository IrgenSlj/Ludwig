//! Odd input through the whole program: random calls of every row on books that grow, then those books and their DXF
//! files with places changed. Every one is answered or refused, in time; what is saved opens again and says the same.
//!
//! `ODD_CALLS` and `ODD_SEED` ask for more, or for others. The same two always make the same calls, so a failure comes
//! back by its seed. `ODD_ONLY` damages the same books and files but opens only the one of that number, writes it to the
//! folder for temporary files, and says how long each step took: run it with the test of the share that failed.

use ludwig_agent::pad::PadDocument;
use ludwig_agent::tools::Table;
use ludwig_book::model::Book;
use ludwig_book::page::{self, Page};
use ludwig_engine::solids::Solids;
use ludwig_kernel::SolidKernel;
use ludwig_sketchbook::pad::{Command, Config, Pad};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use serde_json::{Map, Value, json};
use std::io::Write as _;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// Longer than any answer takes on a busy machine without optimisation; a call without an end takes minutes.
const LIMIT: Duration = Duration::from_secs(30);
/// Calls on one book, before the next starts empty.
const STEPS: usize = 160;
/// The rows a book starts with, so that the others have something to work on.
const FIRST: [&str; 13] = [
    "new_figure",
    "polyline",
    "rectangle",
    "circle",
    "extrude",
    "arc",
    "ellipse",
    "smooth_curve",
    "extrude",
    "polygon",
    "revolve",
    "section",
    "elevation",
];
const NUMBERS: [f64; 23] = [
    0.0,
    -0.0,
    1e-12,
    1e-6,
    5e-4,
    1e-3,
    0.01,
    0.5,
    1.0,
    -1.0,
    45.0,
    90.0,
    180.0,
    359.999999,
    360.0,
    361.0,
    1e6,
    1e9,
    1e15,
    1e300,
    f64::MAX,
    5e-324,
    -1e300,
];
const WHOLE: [i64; 12] = [0, 1, 2, 3, 7, 100, 10_000, 65_535, 4_294_967_295, i64::MAX, -1, i64::MIN];
const WORDS: [&str; 22] = [
    "",
    " ",
    "a",
    "É",
    "🙂",
    "\u{200d}",
    "\u{202e}abc",
    "A-101",
    "line\nline",
    "\0",
    "id",
    "solid",
    "null",
    "1e999",
    "../x",
    "#ff0000",
    "#xyz",
    "medium",
    "A4",
    "endless",
    "front",
    "end",
];

fn asked(name: &str, or: u64) -> u64 {
    std::env::var(name).map_or(or, |n| n.parse().unwrap_or_else(|_| panic!("{name} is a number, not {n}")))
}

/// Marsaglia's xorshift, 64 bits.
struct Random(u64);

impl Random {
    fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % end as u64) as usize
    }

    fn hit(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    fn of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())]
    }

    fn number(&mut self) -> Value {
        match self.below(10) {
            0..=2 => json!(self.of(&NUMBERS)),
            3 => json!(self.of(&WHOLE)),
            4 => json!(self.below(1_000_000) as f64 / 997.0),
            _ => json!(self.below(60) as f64 * 100.0),
        }
    }

    fn word(&mut self) -> Value {
        if self.hit(4) { json!("x".repeat(100_000)) } else { json!(self.of(&WORDS)) }
    }

    fn any(&mut self) -> Value {
        match self.below(8) {
            0 => Value::Null,
            1 => json!(self.hit(50)),
            2 => json!([]),
            3 => json!({}),
            4 => self.word(),
            5 => json!([self.number(), self.number()]),
            _ => self.number(),
        }
    }
}

/// What a call can name in the book as it stands.
struct Names {
    items: Vec<String>,
    parts: Vec<String>,
    sheets: Vec<String>,
    layers: Vec<String>,
}

impl Names {
    fn one(&self, r: &mut Random, key: &str) -> Option<Value> {
        let all = match key {
            "item" | "items" | "outline" | "holes" | "axis" | "by_line" | "boundaries" | "id" => &self.items,
            "part" | "with" => &self.parts,
            "figure" | "block" | "view" => &self.sheets,
            "layer" => &self.layers,
            _ => return None,
        };
        (!all.is_empty()).then(|| json!(all[r.below(all.len())]))
    }

    /// A row's example with the book's own names and plain sizes, and at `odd` percent something else.
    fn call(&self, r: &mut Random, example: &Value, key: &str, odd: usize) -> Value {
        if r.hit(odd / 3) {
            return r.any();
        }
        match example {
            Value::Object(fields) => {
                let mut out = Map::new();
                for (k, v) in fields {
                    if !r.hit(odd / 3) {
                        out.insert(k.clone(), self.call(r, v, k, odd));
                    }
                }
                Value::Object(out)
            }
            Value::Array(all) => {
                let mut out: Vec<Value> = all.iter().map(|v| self.call(r, v, key, odd)).collect();
                if !out.is_empty() && r.hit(odd / 2) {
                    let again = r.below(all.len());
                    let more = self.call(r, &all[again], key, odd);
                    out.insert(again, more);
                }
                if !out.is_empty() && r.hit(odd / 3) {
                    out.remove(r.below(out.len()));
                }
                Value::Array(out)
            }
            Value::String(_) => match self.one(r, key) {
                Some(name) if !r.hit(5) => name,
                _ if r.hit(odd) => r.word(),
                _ => example.clone(),
            },
            Value::Number(_) if r.hit(odd) => r.number(),
            Value::Number(_) if r.hit(60) => example.clone(),
            Value::Number(_) => json!(r.below(60) as f64 * 100.0),
            Value::Bool(b) => json!(b ^ r.hit(20)),
            Value::Null if r.hit(50) => json!([1, 20, 50][r.below(3)]),
            Value::Null => Value::Null,
        }
    }
}

/// Runs `f` within the limit; when it panics or doesn't end, says `what` it was. The same seed makes it again.
fn answered<T>(what: &dyn Fn() -> String, f: impl FnOnce() -> T) -> T {
    let what = &what();
    let (done, wait) = channel::<()>();
    let out = std::thread::scope(|scope| {
        scope.spawn(move || {
            if wait.recv_timeout(LIMIT) == Err(RecvTimeoutError::Timeout) {
                // Written past the test harness, which drops what it caught when the process ends here.
                let _ = writeln!(std::io::stderr(), "no answer in {LIMIT:?}: {what}");
                std::process::exit(3);
            }
        });
        let out = catch_unwind(AssertUnwindSafe(f));
        drop(done);
        out
    });
    out.unwrap_or_else(|why| {
        eprintln!("ended the program: {what}");
        resume_unwind(why)
    })
}

/// What `f` gives; says how long it took when `only` one book is asked for.
fn timed<T>(only: Option<usize>, step: &str, f: impl FnOnce() -> T) -> T {
    let began = Instant::now();
    let out = f();
    if only.is_some() {
        eprintln!("{step} in {:?}", began.elapsed());
    }
    out
}

fn pad(seed: u32) -> Pad {
    let catalogue = Catalogue::with(&ludwig_drafting::ENTRIES);
    let mut pad = Pad::new(Config { project: String::new(), seed, epoch_ms: 1.7e12, catalogue });
    pad.follow_with(ludwig_engine::cut::follower(Box::new(SolidKernel::default())));
    pad.command(Command::Resize { width: 800.0, height: 600.0, from: None }).unwrap();
    pad
}

/// Everything a book is drawn as and written to.
fn drawn(book: &Book) {
    for sheet in book.sheets.iter().filter(|s| !s.head.meta.deleted) {
        if let Ok(page) = Page::of(book, sheet) {
            page::svg::svg(&page);
            page::pdf::pdf(&page);
        }
        let _ = ludwig_book::dxf::dxf(book, sheet);
        let _ = ludwig_book::laser::laser(book, sheet, 0.2);
    }
    let mut solids = Solids::new(Box::new(SolidKernel::default()));
    solids.follow(book);
    solids.cuts(book);
    let _ = solids.step(book, "2026-12-23T00:00:00");
}

fn ids(found: &Value) -> Vec<String> {
    let rows = found["record"]["rows"].as_array();
    rows.into_iter().flatten().filter_map(|r| r["id"].as_str().map(str::to_owned)).collect()
}

/// The books that `calls` random calls make, one text for each.
fn books(calls: usize, seed: u64) -> Vec<String> {
    let mut r = Random(seed);
    let (mut made, mut done, mut taken) = (Vec::new(), 0, 0);
    while done < calls {
        let mut pad = pad(r.below(1 << 30) as u32);
        let mut doc = PadDocument::new(&mut pad);
        let mut table = Table::new(&ludwig_drafting::ARGUMENTS);
        let all: Vec<_> = ludwig_drafting::ARGUMENTS.rows.iter().map(|r| r.id).collect();
        let rows = table.call(&mut doc, "rows", &json!({ "ids": all })).ok().unwrap()["rows"].clone();
        let rows = rows.as_array().unwrap();
        let mut on: Option<String> = None;
        for step in 0..STEPS.min(calls - done) {
            done += 1;
            let mut look = |what: &str| {
                let mut asked = json!({"what": what});
                if let Some(sheet) = &on {
                    asked["sheet"] = json!(sheet);
                }
                table.call(&mut doc, "inspect", &asked).ok()
            };
            let Some(sheets) = look("sheets") else {
                // The sheet it worked on is gone.
                on = None;
                continue;
            };
            let mut list = |what| look(what).as_ref().map(ids).unwrap_or_default();
            let names =
                Names { items: list("items"), parts: list("parts"), layers: list("layers"), sheets: ids(&sheets) };
            let first = FIRST.get(step).map(|id| rows.iter().find(|row| row["id"] == *id).unwrap());
            let row = first.unwrap_or_else(|| &rows[r.below(rows.len())]);
            let odd = if first.is_some() { 0 } else { r.of(&[0, 6, 15, 40]) };
            let args = names.call(&mut r, &row["example"], "", odd);
            let asked =
                json!({"revision": sheets["revision"], "sheet": sheets["sheet"], "row": row["id"], "args": args});
            let what =
                || format!("seed {seed}, call {done}: {}", asked.to_string().chars().take(2000).collect::<String>());
            let tool = row["tool"].as_str().unwrap();
            let answer = answered(&what, || table.call(&mut doc, tool, &asked));
            let Ok(answer) = answer else { continue };
            if tool != "propose" || answer["ok"] != true {
                continue;
            }
            let yes = json!({"proposal": answer["proposal"]});
            if answered(&what, || table.call(&mut doc, "commit", &yes)).is_err() {
                continue;
            }
            taken += 1;
            if step == 0 || r.hit(6) {
                let sheets = ids(&table.call(&mut doc, "inspect", &json!({"what": "sheets"})).ok().unwrap());
                let figure = if step == 0 { sheets.iter().find(|s| *s != "sheet-1").cloned() } else { None };
                on = Some(figure.unwrap_or_else(|| sheets[r.below(sheets.len())].clone()));
            }
            let book = doc.pad().book();
            if r.hit(4) {
                answered(&what, || drawn(book));
            }
            let text = book.to_json();
            let again = answered(&what, || Book::from_json(&text)).unwrap_or_else(|e| panic!("{}: {e}", what()));
            assert!(again.to_json() == text, "saved and opened it says something else: {}", what());
        }
        made.push(doc.pad().book().to_json());
    }
    assert!(taken * 8 > calls, "only {taken} of {calls} calls changed a book");
    made
}

/// Changes one place of a tree.
fn harm(r: &mut Random, v: &mut Value, deep: usize) {
    let inside = deep < 2 || !r.hit(18);
    match v {
        Value::Object(fields) if !fields.is_empty() && inside => {
            let key = fields.keys().nth(r.below(fields.len())).unwrap().clone();
            match r.below(24) {
                0 => drop(fields.remove(&key)),
                1 => drop(fields.insert(key, r.any())),
                _ => harm(r, &mut fields[&key], deep + 1),
            }
        }
        Value::Array(all) if !all.is_empty() && inside => {
            let (i, j) = (r.below(all.len()), r.below(all.len()));
            match r.below(24) {
                0 => drop(all.remove(i)),
                1 => all.insert(i, all[i].clone()),
                2 => all.swap(i, j),
                _ => harm(r, &mut all[i], deep + 1),
            }
        }
        Value::Number(_) => *v = r.number(),
        Value::String(_) => *v = r.word(),
        _ => *v = r.any(),
    }
}

/// Changes one line of a DXF file.
fn harm_line(r: &mut Random, lines: &mut Vec<String>) {
    const KINDS: [&str; 17] = [
        "LINE",
        "ARC",
        "CIRCLE",
        "LWPOLYLINE",
        "SPLINE",
        "ELLIPSE",
        "INSERT",
        "TEXT",
        "MTEXT",
        "HATCH",
        "POLYLINE",
        "VERTEX",
        "SEQEND",
        "ENDSEC",
        "EOF",
        "BLOCK",
        "ENDBLK",
    ];
    const CODES: [&str; 14] = ["10", "20", "11", "40", "41", "42", "50", "70", "72", "90", "0", "8", "210", "230"];
    if lines.is_empty() {
        return;
    }
    let (i, j) = (r.below(lines.len()), r.below(lines.len()));
    match r.below(8) {
        0 => drop(lines.remove(i)),
        1 => lines.insert(i, lines[i].clone()),
        2 => lines.swap(i, j),
        3 => lines[i] = r.of(&KINDS).into(),
        4 => lines[i] = r.of(&CODES).into(),
        _ => lines[i] = r.number().to_string(),
    }
}

/// Each takes its own share of the calls, side by side with the others.
fn odd(share: u64) {
    let calls = asked("ODD_CALLS", 1200) as usize / 4;
    let seed = asked("ODD_SEED", 2026).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (share + 1);
    let books = books(calls, seed);
    let mut r = Random(seed);
    let trees: Vec<Value> = books.iter().map(|b| serde_json::from_str(b).unwrap()).collect();
    let files: Vec<String> = books
        .iter()
        .flat_map(|b| {
            let book = Book::from_json(b).unwrap();
            let files = book.sheets.iter().filter_map(|s| ludwig_book::dxf::dxf(&book, s).ok());
            files.map(|f| f.bytes.iter().map(|b| char::from(*b)).collect()).collect::<Vec<String>>()
        })
        .collect();
    let only = std::env::var("ODD_ONLY").is_ok().then(|| asked("ODD_ONLY", 0) as usize);
    for turn in 0..calls {
        let asked_for = only.is_none_or(|n| n == turn);
        let mut tree = trees[r.below(trees.len())].clone();
        for _ in 0..=r.below(3) {
            harm(&mut r, &mut tree, 0);
        }
        let mut text = tree.to_string();
        if r.hit(5) {
            text.truncate(text.floor_char_boundary(r.below(text.len())));
        }
        let what = || format!("seed {seed}, damaged book {turn}");
        if asked_for && only.is_some() {
            let path = std::env::temp_dir().join(format!("odd-{seed}-{turn}.json"));
            std::fs::write(&path, &text).unwrap();
            eprintln!("{} holds {}", path.display(), what());
        }
        if asked_for && let Ok(book) = timed(only, "read", || answered(&what, || Book::from_json(&text))) {
            if turn % 16 == 0 {
                timed(only, "drawn", || answered(&what, || drawn(&book)));
            }
            let _ = timed(only, "loaded", || answered(&what, || self::pad(7).command(Command::Load { book: text })));
        }
        let mut lines: Vec<String> = files[r.below(files.len())].lines().map(str::to_owned).collect();
        for _ in 0..=r.below(6) {
            harm_line(&mut r, &mut lines);
        }
        if !asked_for {
            continue;
        }
        let _ = timed(only, "DXF read", || {
            answered(&|| format!("seed {seed}, damaged DXF {turn}"), || {
                ludwig_book::dxf::read::read(&lines.join("\n"), Some(1.0))
            })
        });
    }
}

#[test]
fn odd_input_is_answered_or_refused_1() {
    odd(1);
}

#[test]
fn odd_input_is_answered_or_refused_2() {
    odd(2);
}

#[test]
fn odd_input_is_answered_or_refused_3() {
    odd(3);
}

#[test]
fn odd_input_is_answered_or_refused_4() {
    odd(4);
}
