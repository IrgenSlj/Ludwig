//! An agent that draws while the person draws: a step is refused only where the two meet (3.21).

use crate::pad::{Open, pad};
use ludwig_agent::page::{Page, PageDocument};
use ludwig_agent::port::Refusal;
use ludwig_agent::tools::{CallError, Table};
use ludwig_sketchbook::pad::{Command, Pad};
use serde_json::{Value, json};

/// A page whose person does something right before each question of a kind reaches it.
struct Busy {
    page: Open,
    before: &'static str,
    does: Box<dyn FnMut(&mut Pad)>,
}

impl Page for Busy {
    fn ask(&mut self, question: &str) -> Result<String, Refusal> {
        let asked: Value = serde_json::from_str(question).unwrap();
        if asked["ask"] == self.before {
            (self.does)(&mut self.page.0);
        }
        self.page.ask(question)
    }

    fn rest(&mut self, _: u32) -> bool {
        false
    }
}

fn typed(pad: &mut Pad, text: &str) {
    pad.command(Command::Typed { text: text.into() }).unwrap();
}

/// The person draws a line of their own.
fn by_hand(pad: &mut Pad, [a, b]: [[i32; 2]; 2]) {
    let before = pad.revision();
    for text in ["line", &format!("{},{}", a[0], a[1]), &format!("{},{}", b[0], b[1])] {
        typed(pad, text);
    }
    pad.command(Command::Cancel).unwrap();
    pad.command(Command::Cancel).unwrap();
    assert!(pad.revision() > before, "the person's line is there");
}

struct Side {
    doc: PageDocument<Busy>,
    table: Table,
}

impl Side {
    fn new(mut page: Pad) -> Self {
        typed(&mut page, "line"); // the line field is used once, as a person does
        page.command(Command::Cancel).unwrap();
        let doc = PageDocument::new(Busy { page: Open(page), before: "", does: Box::new(|_| ()) }, pad());
        Self { doc, table: Table::new(&ludwig_drafting::ARGUMENTS).in_one() }
    }

    fn page(&mut self) -> &mut Pad {
        &mut self.doc.page_mut().page.0
    }

    fn look(&mut self) -> Value {
        self.table.call(&mut self.doc, "inspect", &json!({"what": "items"})).unwrap()
    }

    fn while_they(&mut self, before: &'static str, does: impl FnMut(&mut Pad) + 'static) {
        (self.doc.page_mut().before, self.doc.page_mut().does) = (before, Box::new(does));
    }

    fn draw(&mut self, read: &Value, row: &str, args: Value) -> Result<Value, &'static str> {
        let call = json!({"revision": read["revision"], "sheet": read["sheet"], "row": row, "args": args});
        self.table.call(&mut self.doc, "draw", &call).map_err(|e| match e {
            CallError::Refused(why) => why.code,
            _ => "no refusal",
        })
    }
}

fn line(y: i32) -> Value {
    json!({"refs": [[0, y], [50, y]]})
}

/// Forty steps in a row, and before each the person has drawn a line elsewhere on the same sheet: none is refused, all of both is
/// there, and each answer names what the person drew.
#[test]
fn forty_steps_go_on_while_the_person_draws_beside_them() {
    for before in ["propose", "commit"] {
        let mut side = Side::new(pad());
        let mut read = side.look();
        let mut n = 0;
        // Of the two times that a step is asked about, where it has to be made anew, the person draws before the first.
        let mut turn = 0;
        side.while_they(before, move |pad| {
            turn += 1;
            if turn % 2 == 1 {
                n += 1;
                by_hand(pad, [[200, 5 * n], [250, 5 * n]]);
            }
        });
        for y in 0..40 {
            read = side.draw(&read, "line", line(5 * y)).unwrap_or_else(|why| panic!("{before} {y}: {why}"));
            assert_eq!(read["since"]["drawn"].as_array().map(Vec::len), Some(1), "{before} {y}: {read}");
        }
        assert_eq!(side.page().book().sheets[0].live().count(), 80, "{before}");
    }
}

#[test]
fn a_step_that_meets_what_the_person_did_is_refused() {
    type Did = fn(&mut Pad);
    let cases: [(&str, Did, Result<(), &str>); 6] = [
        ("a line far off", |p| by_hand(p, [[200, 0], [250, 0]]), Ok(())),
        ("a line across the step's", |p| by_hand(p, [[25, 20], [25, 60]]), Err("stale")),
        ("a line that ends on it", |p| by_hand(p, [[50, 40], [90, 90]]), Err("stale")),
        ("a look closer", |p| assert!(p.command(Command::Zoom { k: 2.0 }).is_ok()), Ok(())),
        ("another name for the sheet", rename, Err("stale")),
        // They are on that one then, and a step elsewhere asks them, as ever.
        (
            "a new drawing",
            |p| assert!(p.command(Command::NewFigure { name: "Section".into() }).is_ok()),
            Err("not_answered"),
        ),
    ];
    for (what, did, want) in cases {
        for before in ["propose", "commit"] {
            let mut side = Side::new(pad());
            let read = side.look();
            let mut did = Some(did);
            side.while_they(before, move |pad| did.take().into_iter().for_each(|did| did(pad)));
            let got = side.draw(&read, "line", line(40)).map(|_| ());
            assert_eq!(got, want, "{what}, before the {before}");
        }
    }
}

fn rename(pad: &mut Pad) {
    let sheet = pad.active_sheet().0.clone();
    pad.command(Command::RenameSheet { sheet, name: "Ground floor".into() }).unwrap();
}

/// A thing the step names is theirs again once they changed it. Here they take the second of two lines back.
#[test]
fn a_step_on_a_thing_they_took_away_is_refused_and_on_another_is_drawn() {
    for (named, want) in [(0, "not_answered"), (1, "stale")] {
        let mut side = Side::new(pad());
        let mut read = side.look();
        for y in [0, 100] {
            read = side.draw(&read, "line", line(y)).unwrap();
        }
        let id = side.page().book().sheets[0].live().nth(named).unwrap().meta.id.clone();
        side.while_they("propose", |pad| {
            if pad.book().sheets[0].live().count() == 2 {
                pad.command(Command::Undo).unwrap();
            }
        });
        let got = side.draw(&read, "delete", json!({"items": [id]})).map(|_| ());
        assert_eq!(got, Err(want), "{named}: taking a thing away asks the person first, as ever");
    }
}
