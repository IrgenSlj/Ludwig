//! A hand at random: every tool, dragged, tapped, typed and undone with no plan, on a sheet that holds what every row makes.
//! The tools were built one by one; this is where each meets what all the others leave.

use crate::rig::Rig;
use ludwig_book::cache::Derived;
use ludwig_book::dxf::dxf;
use ludwig_book::model::{Anchor, Book, Rect};
use ludwig_book::page::Page;
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::tool::catalogue::Catalogue;

const HELD: [&str; 12] = [
    "move",
    "copy",
    "rotate",
    "mirror",
    "scale",
    "align",
    "array",
    "stretch",
    "make_block",
    "take_apart",
    "join",
    "match",
];

struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() >> 20) as usize % n
    }

    fn of<'a, T>(&mut self, all: &'a [T]) -> &'a T {
        &all[self.below(all.len())]
    }
}

/// A page at 1:50 with what the example call of every row makes, moved apart by what lies there already.
fn table() -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    let mut book = r.pad.book().clone();
    for sheet in &mut book.sheets {
        sheet.head.anchor = Anchor::Page { scale: Some(50.0) };
        sheet.head.rect = Some(Rect { min: Point2::new(-300.0, -300.0), max: Point2::new(300.0, 300.0) });
    }
    r.pad.command(Command::Load { book: book.to_json() }).unwrap();
    let square = "[[-60,-40],[60,-40],[60,40],[-60,40]]";
    for (row, args) in [
        ("polyline", format!(r#"{{"refs":{square},"closed":true}}"#)),
        ("cut_paper", format!(r#"{{"refs":{square},"paper":"kraft","torn":true}}"#)),
        ("screen_print", r#"{"at":[0,0],"tone":[[-60,0],[60,0]]}"#.into()),
        ("laser", r#"{"at":[0,0],"job":"engrave"}"#.into()),
        ("laser", r#"{"refs":[[-90,70],[0,90],[80,60]],"job":"cut"}"#.into()),
        ("neon", r#"{"refs":[[-80,-70],[0,-90],[90,-60]],"glow":"pink"}"#.into()),
        ("leds", r#"{"refs":[[-90,-60],[-100,80]],"glow":"blue","apart":true}"#.into()),
        ("typewriter", r#"{"start":[-50,55],"text":"Dear Sir"}"#.into()),
        ("text", r#"{"start":[20,-60],"text":"Hall 12","height":10}"#.into()),
    ] {
        crate::pieces::call(&mut r, row, &args).unwrap_or_else(|why| panic!("{row}: {why}"));
    }
    // Opened again, so that undo ends here.
    let book = r.pad.book().to_json();
    r.pad.command(Command::Load { book }).unwrap();
    r
}

fn content(book: &Book) -> Vec<String> {
    let item =
        |s: &str, i: &ludwig_book::model::Item| format!("{s} {} {:?} {:?} {:?}", i.meta.id, i.pen(), i.place, i.body);
    book.sheets.iter().flat_map(|s| s.live().map(move |i| item(&s.head.meta.id, i))).collect()
}

/// The book holds: its file reads back the same, and everything on it is painted at places that are numbers.
fn sound(r: &Rig, did: &[String]) {
    let book = r.pad.book();
    assert!(Book::from_json(&book.to_json()).is_ok_and(|b| b == *book), "the file after {did:?}");
    for sheet in &book.sheets {
        for item in sheet.live() {
            let all = Derived::of(book, item).parts;
            let fine = all.iter().flat_map(|p| p.points()).all(|p| p.x.is_finite() && p.y.is_finite());
            assert!(fine, "{:?} after {did:?}", item.body);
        }
    }
}

fn play(seed: u64, steps: usize) {
    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut r = table();
    r.cmd(&format!(r#"{{"do":"program","program":"{}"}}"#, dice.of(&["ludwig", "pad"])));
    let start = content(r.pad.book());
    let mut did: Vec<String> = Vec::new();
    for _ in 0..steps {
        let spot = |d: &mut Dice| Point2::new(d.below(240) as f64 - 120.0, d.below(200) as f64 - 100.0);
        let what = match dice.below(14) {
            0..=2 => {
                let tool = dice.of(&ENTRIES);
                let _ = r.pad.command(Command::Pick { tool: tool.id.into() });
                format!("pick {}", tool.id)
            }
            3..=5 => {
                let line: Vec<Point2> = (0..2 + dice.below(3)).map(|_| spot(&mut dice)).collect();
                crate::paper::drag(&mut r, &line);
                format!("drag {line:?}")
            }
            6..=7 => {
                let at = spot(&mut dice);
                r.tap(at);
                format!("tap {at:?}")
            }
            8 => {
                let text = *dice.of(&["12", "3.5", "Wall", "", "漢", "90;45"]);
                let _ = r.pad.command(Command::Text { text: text.into(), width: Some(3.0) });
                format!("type {text}")
            }
            9 => {
                let _ = r.pad.command(Command::Finish);
                "enter".into()
            }
            10 => {
                let (name, cmd) = match dice.below(4) {
                    0 => ("tab", Command::Cycle),
                    1 => ("delete", Command::Delete),
                    2 => ("escape", Command::Cancel),
                    _ => ("redo", Command::Redo),
                };
                let _ = r.pad.command(cmd);
                name.into()
            }
            11 | 12 => {
                // What needs things in hand: some are taken first, then the tool gets its picks.
                let tool = *dice.of(&HELD);
                let _ = r.pad.command(Command::Pick { tool: "select".into() });
                let (from, to) = (spot(&mut dice), spot(&mut dice));
                r.drag(from, to);
                let _ = r.pad.command(Command::Pick { tool: tool.into() });
                let picks: Vec<Point2> = (0..3).map(|_| spot(&mut dice)).collect();
                picks.iter().for_each(|&at| {
                    r.tap(at);
                });
                format!("take {from:?} to {to:?}, {tool} at {picks:?}")
            }
            _ => {
                let _ = r.pad.command(Command::Undo);
                "undo".into()
            }
        };
        did.push(what);
        sound(&r, &did);
    }
    let book = r.pad.book();
    for sheet in &book.sheets {
        if let Ok(page) = Page::of(book, sheet) {
            assert!(!ludwig_book::page::svg::svg(&page).contains("NaN"), "{did:?}");
        }
        if let Ok(file) = dxf(book, sheet) {
            assert!(!String::from_utf8_lossy(&file.bytes).contains("NaN"), "{did:?}");
        }
    }
    let _ = r.pad.command(Command::Cancel);
    let _ = r.pad.command(Command::Pick { tool: "select".into() });
    for _ in 0..4 * steps {
        let _ = r.pad.command(Command::Undo);
    }
    let end = content(r.pad.book());
    let other = end.iter().zip(&start).find(|(a, b)| a != b);
    assert!(end.len() == start.len() && other.is_none(), "{} for {}, {other:?} after {did:?}", end.len(), start.len());
}

/// A few hands here; more by `HANDS=60 HAND_FROM=100`, whose number of steps is the same.
#[test]
fn a_hand_at_random_breaks_nothing_and_all_of_it_is_undone() {
    let of = |name: &str| std::env::var(name).ok().and_then(|n| n.parse::<u64>().ok());
    let (first, many) = (of("HAND_FROM").unwrap_or(1), of("HANDS").unwrap_or(4));
    (first..first + many).for_each(|seed| play(seed, 40));
}
