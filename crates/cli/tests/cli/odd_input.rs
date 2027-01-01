//! Odd input through the whole program: random calls of every row on books that grow, then those books and their DXF
//! files with places changed. Every one is answered or refused, in time; what is saved opens again and says the same.
//!
//! `ODD_CALLS` and `ODD_SEED` ask for more, or for others. The same two always make the same calls, so a failure comes
//! back by its seed. `ODD_ONLY` damages the same books and files but opens only the one of that number, writes it to the
//! folder for temporary files, and says how long each step took: run it with the test of the share that failed.
//! What a night finds joins [`KEPT`], the call with the book it was asked on, which the failure writes down: every night plays it again. A
//! seed of [`FOUND`] makes other calls as soon as a row is added.

use ludwig_agent::pad::PadDocument;
use ludwig_agent::tools::Table;
use ludwig_book::model::Book;
use ludwig_book::page::{self, Page};
use ludwig_engine::solids::Solids;
use ludwig_kernel::SolidKernel;
use ludwig_sketchbook::pad::{Command, Config, Pad};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use serde_json::{Map, Value, json};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::io::Write as _;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::Arc;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// Longer than any answer takes on a busy machine; a call without an end takes minutes. At 30 s a stair whose views took 26
/// passed on a fast one (X24).
const LIMIT: Duration = Duration::from_secs(15);
/// Seeds that once found a fault, with the share and how many of its calls it takes to come to it: the views of a stair (X24), and a
/// stretch of a path in thousands of pieces, then an inward offset of a polygon of 65,535 sides, then a union, then how far a column
/// stands from the leaning wall of a ring around it.
const FOUND: [(u64, u64, usize); 5] =
    [(259, 4, 13_200), (259, 2, 56_100), (292, 1, 51_960), (338, 2, 16_400), (357, 3, 2_400)];
/// The damaged books of a share are opened in so many tests side by side, each making the whole ones again: that takes a second or two,
/// opening one with heavy solids as long, 150 times over. One share took 36 of the 40 s of all native tests.
const PARTS: usize = 4;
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
/// The arguments that count, so that a number with a fraction is none.
const WHOLES: [&str; 6] = ["along", "columns", "count", "rows", "sides", "span"];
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

/// What a call can name in the book as it stands, and the points that the calls before it gave.
struct Names<'a> {
    items: Vec<String>,
    parts: Vec<String>,
    sheets: Vec<String>,
    layers: Vec<String>,
    levels: Vec<String>,
    points: &'a [[f64; 2]],
}

impl Names<'_> {
    /// Half of the time one of the last few: a call often goes on with what the one before it made.
    fn one(&self, r: &mut Random, key: &str) -> Option<Value> {
        let all = match key {
            "item" | "items" | "outline" | "holes" | "axis" | "by_line" | "boundaries" | "id" | "like" => {
                &self.items[..]
            }
            "part" => &self.parts,
            // Any but the newest, which is the part itself half of the time.
            "with" => &self.parts[..self.parts.len().saturating_sub(1)],
            "figure" | "figures" | "block" | "view" => &self.sheets,
            "layer" => &self.layers,
            "level" | "on_level" => &self.levels,
            _ => return None,
        };
        let last = if r.hit(50) { all.len().min(4) } else { all.len() };
        (last > 0).then(|| json!(all[all.len() - 1 - r.below(last)]))
    }

    /// A point that an earlier call gave.
    fn near(&self, r: &mut Random) -> Value {
        json!(r.of(self.points))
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
            Value::Array(_) if point(example).is_some() && !self.points.is_empty() && r.hit(40) => self.near(r),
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
            Value::Number(_) if WHOLES.contains(&key) => json!(r.below(6)),
            Value::Number(_) => json!(r.below(60) as f64 * 100.0),
            Value::Bool(b) => json!(b ^ r.hit(20)),
            Value::Null if r.hit(50) => json!([1, 20, 50][r.below(3)]),
            Value::Null => Value::Null,
        }
    }
}

fn point(v: &Value) -> Option<[f64; 2]> {
    let [x, y] = &v.as_array()?[..] else { return None };
    Some([x.as_f64()?, y.as_f64()?])
}

/// The points in the arguments of a call.
fn points(v: &Value, found: &mut Vec<[f64; 2]>) {
    match v {
        Value::Array(all) if point(v).is_none() => all.iter().for_each(|v| points(v, found)),
        Value::Object(all) => all.values().for_each(|v| points(v, found)),
        _ => found.extend(point(v)),
    }
}

/// What the rows say of their arguments, so that a call can give those too that its example leaves out.
struct Schemas<'a> {
    names: &'a Names<'a>,
    parts: &'a Value,
}

impl Schemas<'_> {
    /// Adds some of the fields that `schema` allows and `args` does not have.
    fn add(&self, r: &mut Random, args: &mut Value, schema: &Value) {
        let (Some(args), Some(all)) = (args.as_object_mut(), schema["properties"].as_object()) else { return };
        for (key, one) in all {
            if !args.contains_key(key) && r.hit(15) {
                args.insert(key.clone(), self.value(r, one, key));
            }
        }
    }

    /// A value that `schema` allows for `key`.
    fn value(&self, r: &mut Random, schema: &Value, key: &str) -> Value {
        if let Some(part) = schema["$ref"].as_str() {
            return self.value(r, &self.parts[part.trim_start_matches("#/$defs/")], key);
        }
        if let Some(forms) = schema["anyOf"].as_array() {
            let form = &forms[r.below(forms.len())];
            return self.value(r, form, key);
        }
        if let Some(words) = schema["enum"].as_array() {
            return words[r.below(words.len())].clone();
        }
        let kind = match &schema["type"] {
            Value::Array(kinds) => &kinds[r.below(kinds.len())],
            kind => kind,
        };
        match kind.as_str().unwrap_or_default() {
            "object" => {
                let must = schema["required"].as_array().cloned().unwrap_or_default();
                let all = schema["properties"].as_object().into_iter().flatten();
                let some = all.filter(|(key, _)| must.contains(&json!(key)) || r.hit(40)).collect::<Vec<_>>();
                some.into_iter().map(|(key, one)| (key.clone(), self.value(r, one, key))).collect()
            }
            "array" if schema == &self.parts["point"] && !self.names.points.is_empty() && r.hit(60) => {
                self.names.near(r)
            }
            "array" => {
                let count = |bound: &str| schema[bound].as_u64().map(|n| n as usize);
                let least = count("minItems").unwrap_or(0);
                let most = count("maxItems").unwrap_or(least + 3);
                (0..least + r.below(most - least + 1)).map(|_| self.value(r, &schema["items"], key)).collect()
            }
            "string" => self.names.one(r, key).unwrap_or_else(|| r.word()),
            "integer" => json!(r.below(6)),
            "number" => r.number(),
            "boolean" => json!(r.hit(50)),
            _ => Value::Null,
        }
    }
}

thread_local! {
    /// The slowest answers of this share, the slowest first.
    static SLOW: RefCell<Vec<(Duration, String)>> = const { RefCell::new(Vec::new()) };
}

/// Keeps the five slowest: a fault of time shows here before it reaches the limit.
fn slow(took: Duration, what: &str) {
    SLOW.with_borrow_mut(|all| {
        let at = all.partition_point(|(t, _)| *t >= took);
        if at < 5 {
            all.insert(at, (took, what.chars().take(300).collect()));
            all.truncate(5);
        }
    });
}

thread_local! {
    /// The book that the calls of this share stand on.
    static HELD: RefCell<Arc<str>> = RefCell::new("".into());
}

/// Writes the book that a call found a fault on, to play the call on it again: its seed makes other calls as soon as a row is added.
fn keep(what: &str, book: &str) {
    if let Some(name) = what.split(':').next().filter(|_| !book.is_empty()) {
        let path = std::env::temp_dir().join(format!("odd-{}.json", name.replace(", ", "-").replace(' ', "-")));
        let _ = std::fs::write(&path, book);
        let _ = writeln!(std::io::stderr(), "{} holds the book before it", path.display());
    }
}

/// Runs `f` within the limit; when it panics or doesn't end, says `what` it was. The same seed makes it again.
fn answered<T>(what: &dyn Fn() -> String, f: impl FnOnce() -> T) -> T {
    let (what, held) = (&what(), &HELD.with_borrow(Arc::clone));
    let began = Instant::now();
    let (done, wait) = channel::<()>();
    let out = std::thread::scope(|scope| {
        scope.spawn(move || {
            if wait.recv_timeout(LIMIT) == Err(RecvTimeoutError::Timeout) {
                // Written past the test harness, which drops what it caught when the process ends here.
                let _ = writeln!(std::io::stderr(), "no answer in {LIMIT:?}: {what}");
                keep(what, held);
                std::process::exit(3);
            }
        });
        let out = catch_unwind(AssertUnwindSafe(f));
        drop(done);
        out
    });
    slow(began.elapsed(), what);
    out.unwrap_or_else(|why| {
        eprintln!("ended the program: {what}");
        keep(what, held);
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
    let (mut made, mut done, mut taken, mut rows_taken) = (Vec::new(), 0, 0, BTreeSet::new());
    while done < calls {
        let mut pad = pad(r.below(1 << 30) as u32);
        let mut doc = PadDocument::new(&mut pad);
        let mut table = Table::new(&ludwig_drafting::ARGUMENTS);
        let all: Vec<_> = ludwig_drafting::ARGUMENTS.rows.iter().map(|r| r.id).collect();
        let told = table.call(&mut doc, "rows", &json!({ "ids": all })).ok().unwrap();
        let rows = told["rows"].as_array().unwrap();
        let mut on: Option<String> = None;
        let mut near = Vec::new();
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
            let names = Names {
                items: list("items"),
                parts: list("parts"),
                layers: list("layers"),
                levels: list("levels"),
                sheets: ids(&sheets),
                points: &near,
            };
            let first = FIRST.get(step).map(|id| rows.iter().find(|row| row["id"] == *id).unwrap());
            let row = first.unwrap_or_else(|| &rows[r.below(rows.len())]);
            let odd = if first.is_some() { 0 } else { r.of(&[0, 6, 15, 40]) };
            // Half as the example shows, the rest with what its schema allows besides, or with that alone.
            let schemas = Schemas { names: &names, parts: &told["$defs"] };
            let args = match r.below(4) {
                0 if first.is_none() => schemas.value(&mut r, &row["args"], ""),
                1 if first.is_none() => {
                    let mut args = names.call(&mut r, &row["example"], "", odd);
                    schemas.add(&mut r, &mut args, &row["args"]);
                    args
                }
                _ => names.call(&mut r, &row["example"], "", odd),
            };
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
            // A sheet that is locked or hidden takes nothing more, so that is mostly taken back at once.
            if row["id"] == "sheet" && r.hit(80) {
                doc.pad_mut().command(Command::Undo).unwrap();
            }
            taken += 1;
            rows_taken.insert(row["id"].as_str().unwrap().to_owned());
            points(&asked["args"], &mut near);
            if step == 0 || r.hit(12) {
                // Refused when a name is so long that the list of them is: then the sheet it is on stays.
                let Ok(sheets) = table.call(&mut doc, "inspect", &json!({"what": "sheets"})) else { continue };
                let sheets = ids(&sheets);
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
            HELD.set(text.into());
        }
        HELD.set("".into());
        made.push(doc.pad().book().to_json());
    }
    println!("{taken} of {calls} calls changed a book, of {} rows", rows_taken.len());
    assert!(taken * 8 > calls, "only {taken} of {calls} calls changed a book");
    // Most calls that are refused would leave most of what Ludwig can do untried.
    let all = ludwig_drafting::ARGUMENTS.rows.len();
    assert!(rows_taken.len() * 2 > all, "only {rows_taken:?} of {all} rows changed a book");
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

fn seed(of: u64, share: u64) -> u64 {
    of.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (share + 1)
}

/// Each takes its own share of the calls, side by side with the others, and opens one part of its damaged books. A long hunt makes
/// books for minutes, so there the first part opens them all.
fn odd(share: u64, part: usize) {
    let hunt = std::env::var("ODD_CALLS").is_ok() || std::env::var("ODD_ONLY").is_ok();
    if hunt && part > 0 {
        return;
    }
    let calls = asked("ODD_CALLS", 2400) as usize / 4;
    let seed = seed(asked("ODD_SEED", 2026), share);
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
        // Every sixteenth is drawn too: those go round the parts as well.
        let asked_for = only.map_or(hunt || (turn + turn / 16) % PARTS == part, |n| n == turn);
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
    SLOW.with_borrow(|all| all.iter().for_each(|(took, what)| println!("{took:?}: {what}")));
}

macro_rules! odd {
    ($($name:ident $share:literal $part:literal,)*) => {
        $(#[test]
        fn $name() {
            odd($share, $part);
        })*
    };
}

odd! {
    odd_input_is_answered_or_refused_1 1 0,
    odd_input_is_answered_or_refused_1b 1 1,
    odd_input_is_answered_or_refused_1c 1 2,
    odd_input_is_answered_or_refused_1d 1 3,
    odd_input_is_answered_or_refused_2 2 0,
    odd_input_is_answered_or_refused_2b 2 1,
    odd_input_is_answered_or_refused_2c 2 2,
    odd_input_is_answered_or_refused_2d 2 3,
    odd_input_is_answered_or_refused_3 3 0,
    odd_input_is_answered_or_refused_3b 3 1,
    odd_input_is_answered_or_refused_3c 3 2,
    odd_input_is_answered_or_refused_3d 3 3,
    odd_input_is_answered_or_refused_4 4 0,
    odd_input_is_answered_or_refused_4b 4 1,
    odd_input_is_answered_or_refused_4c 4 2,
    odd_input_is_answered_or_refused_4d 4 3,
}

/// By hand and at night, with optimisation: it takes minutes without.
#[test]
#[ignore = "plays every seed of FOUND again"]
fn what_was_found_stays_mended() {
    for (of, share, calls) in FOUND {
        books(calls, seed(of, share));
    }
    SLOW.with_borrow(|all| all.iter().for_each(|(took, what)| println!("{took:?}: {what}")));
}

/// A call and the book it was asked on, a line each: as `keep` left the book when a night found it.
const KEPT: [(&str, &str); 2] = [
    ("sixteen springs", include_str!("odd/sixteen-springs.json")),
    ("springs in one place", include_str!("odd/springs-in-one-place.json")),
];

#[test]
#[ignore = "takes minutes without optimisation"]
fn what_was_found_and_kept_is_answered() {
    for (name, kept) in KEPT {
        let (call, book) = kept.split_once('\n').unwrap();
        let call: Value = serde_json::from_str(call).unwrap();
        let mut pad = pad(7);
        pad.command(Command::Load { book: book.trim_end().into() }).unwrap();
        let mut doc = PadDocument::new(&mut pad);
        let mut table = Table::new(&ludwig_drafting::ARGUMENTS);
        table.call(&mut doc, "rows", &json!({ "ids": [call["row"]] })).ok().unwrap();
        let sheets = table.call(&mut doc, "inspect", &json!({"what": "sheets", "sheet": call["sheet"]})).ok().unwrap();
        let mut asked = call.clone();
        asked["revision"] = sheets["revision"].clone();
        let what = || format!("{name}: {call}");
        let answer = answered(&what, || table.call(&mut doc, "propose", &asked)).ok().unwrap();
        answered(&what, || table.call(&mut doc, "commit", &json!({"proposal": answer["proposal"]}))).ok().unwrap();
    }
    SLOW.with_borrow(|all| all.iter().for_each(|(took, what)| println!("{took:?}: {what}")));
}
