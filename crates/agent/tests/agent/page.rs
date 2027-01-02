//! The port over an open page: what can go wrong on the way to it.

use crate::pad::{Open, line, pad};
use ludwig_agent::pad::PadDocument;
use ludwig_agent::page::{Page, PageDocument};
use ludwig_agent::port::{Document, Query, Refusal, Scope};
use ludwig_agent::tools::{CallError, Table};
use ludwig_book::edit::follower;
use ludwig_book::model::SheetKind;
use ludwig_book::section::Built;
use ludwig_sketchbook::pad::{Ask, Command, Config, Pad};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::rc::Rc;

/// What happens to the next question.
#[derive(Default, PartialEq)]
enum Way {
    #[default]
    Clear,
    /// No page is open.
    Shut,
    /// The page commits, and its answer is lost.
    Lost,
    /// It is gone before it hears of the commit.
    Gone,
    /// The page answers this instead.
    Says(&'static str),
}

/// A page whose link can fail, and which writes down what it was asked and what it answered.
struct Link {
    page: Open,
    way: Way,
    asked: Vec<(Value, String)>,
    /// What the person does, once the program has been told this often to wait.
    person: Option<(u32, bool)>,
    /// The views of 3D that the page has in sight.
    in_sight: Value,
}

impl Page for Link {
    fn ask(&mut self, question: &str) -> Result<String, Refusal> {
        if self.way == Way::Shut {
            return Err(Refusal { code: "no_page", message: "no page is open".into(), step: None });
        }
        let asked: Value = serde_json::from_str(question).unwrap();
        let commit = asked["ask"] == "commit";
        if self.way == Way::Gone && commit {
            return Err(Refusal { code: "no_answer", message: "the page did not answer".into(), step: None });
        }
        let question = match &asked {
            Value::Object(o) if asked["ask"] == "propose" => {
                let mut o = o.clone();
                o.insert("in_sight".into(), self.in_sight.clone());
                Value::Object(o)
            }
            _ => asked,
        };
        let answer = self.page.ask(&question.to_string())?;
        self.asked.push((question, answer.clone()));
        match self.way {
            Way::Lost if commit => {
                Err(Refusal { code: "no_answer", message: "the page did not answer".into(), step: None })
            }
            Way::Says(text) => Ok(text.into()),
            _ => Ok(answer),
        }
    }

    fn rest(&mut self, asked: u32) -> bool {
        if let Some((_, yes)) = self.person.take_if(|(after, _)| *after == asked) {
            let pad = &mut self.page.0;
            let proposal = pad.chrome().agent.last().unwrap().proposal.clone();
            pad.command(Command::Answer { proposal, yes, words: "make it 60".into() }).unwrap();
        }
        asked < 3
    }
}

fn open() -> PageDocument<Link> {
    let (page, in_sight) = (Open(pad()), json!([]));
    PageDocument::new(Link { page, way: Way::Clear, asked: Vec::new(), person: None, in_sight }, pad())
}

fn live(doc: &mut PageDocument<Link>) -> &mut Pad {
    &mut doc.page_mut().page.0
}

fn read(doc: &mut PageDocument<Link>) -> ludwig_agent::port::Scope {
    doc.inspect(Query::Sheets { offset: 0 }).unwrap().scope
}

/// With no page there is nothing to draw on: every call says so, and works once a page is open.
#[test]
fn with_no_page_open_every_call_is_refused_by_name() {
    let mut doc = open();
    let base = read(&mut doc);
    let p = doc.propose(&base, &line(10.0, 10.0)).unwrap();
    doc.page_mut().way = Way::Shut;
    assert_eq!(doc.inspect(Query::Items { offset: 0 }).unwrap_err().code, "no_page");
    assert_eq!(doc.measure(&base, "area", &json!({"at": [0, 0]})).unwrap_err().code, "no_page");
    assert_eq!(doc.propose(&base, &line(10.0, 10.0)).unwrap_err().code, "no_page");
    assert_eq!(doc.receipt(&p.id).unwrap_err().code, "no_page");
    assert_eq!(doc.commit(&base, &p.id).unwrap_err().code, "no_page");
    doc.page_mut().way = Way::Clear;
    assert_eq!(doc.commit(&base, &p.id).unwrap(), base.revision + 1);
}

/// A DXF file of one line, 3 long.
const FILE: &str = "0\nSECTION\n2\nENTITIES\n0\nLINE\n10\n0\n20\n0\n11\n3\n21\n0\n0\nENDSEC\n0\nEOF\n";

fn import(text: &str) -> Value {
    json!({"id": "import_dxf", "args": {"name": "Site", "unit": "m", "dxf": text}})
}

/// The page's own module has no reader for a DXF file, so it is asked for the drawing read from it, in any step.
#[test]
fn a_file_is_read_before_the_page_is_asked() {
    let steps = json!({"id": "new_figure", "args": {"name": "Frame"}, "then": [import(FILE)]});
    for (request, at) in [(import(FILE), "/request/args/dxf"), (steps, "/request/then/0/args/dxf")] {
        let mut doc = open();
        let base = read(&mut doc);
        doc.propose(&base, &request).unwrap();
        let (asked, _) = doc.page_mut().asked.last().unwrap();
        assert_eq!(asked.pointer(at).unwrap()["items"].as_array().map(Vec::len), Some(1), "{at}");
    }
    // One that does not read is refused in the reader's words, as in a book without a window.
    let mut doc = open();
    let base = read(&mut doc);
    let refused = doc.propose(&base, &import("0\nSECTION\n")).unwrap_err();
    let mut alone = pad();
    let mut alone = PadDocument::new(&mut alone);
    let base = alone.inspect(Query::Sheets { offset: 0 }).unwrap().scope;
    let same = alone.propose(&base, &import("0\nSECTION\n")).unwrap_err();
    assert_eq!((refused.code, refused.message), (same.code, same.message));
}

/// A new figure and a file read in are changes on a sheet the person does not have open: their yes makes them, whatever
/// the host allows.
#[test]
fn a_new_figure_beside_a_person_waits_for_their_yes() {
    for request in [json!({"id": "new_figure", "args": {"name": "Frame"}}), import(FILE)] {
        let mut doc = open();
        let base = read(&mut doc);
        let made = doc.propose(&base, &request).unwrap();
        assert_eq!(doc.commit(&base, &made.id).unwrap_err().code, "not_answered");
        assert_eq!(live(&mut doc).book().sheets.len(), 1);
        doc.page_mut().person = Some((1, true));
        doc.commit(&base, &made.id).unwrap();
        assert_eq!(live(&mut doc).book().sheets.len(), 2);
        assert_eq!(live(&mut doc).active_sheet().0, base.sheet, "the person stays where they are");
    }
}

/// A commit whose answer is lost has been made. Asked again it gives the receipt: one line, not two.
#[test]
fn a_commit_whose_answer_is_lost_is_not_made_twice() {
    let mut doc = open();
    let mut table = Table::new(&ludwig_drafting::ARGUMENTS);
    let mut call = |doc: &mut PageDocument<Link>, name: &str, args: Value| table.call(doc, name, &args);
    let read = call(&mut doc, "inspect", json!({"what": "sheets"})).unwrap();
    let args = json!({"revision": read["revision"], "sheet": read["sheet"], "row": "line",
        "args": {"refs": [[0, 0], [50, 0]]}, "checks": [{"item": 0, "length": 50}]});
    let id = call(&mut doc, "propose", args).unwrap()["proposal"].clone();
    doc.page_mut().way = Way::Lost;
    let lost = call(&mut doc, "commit", json!({"proposal": id})).unwrap_err();
    assert!(matches!(lost, CallError::Refused(r) if r.code == "no_answer"));
    let made = live(&mut doc).revision();
    assert_eq!(made, read["revision"].as_u64().unwrap() + 1);

    doc.page_mut().way = Way::Clear;
    assert_eq!(call(&mut doc, "commit", json!({"proposal": id})).unwrap()["revision"], made);
    assert_eq!(live(&mut doc).revision(), made, "nothing was made again");
    assert_eq!(doc.receipt("another").unwrap(), None);
}

/// A step in one call that was drawn while its answer was lost: the same call again tells what stands, and draws nothing more.
/// One the person said no to is over: the same call again is a new step for them to look at.
#[test]
fn a_step_in_one_call_goes_on_where_it_was_left() {
    let mut doc = open();
    let mut table = Table::new(&ludwig_drafting::ARGUMENTS).in_one();
    let mut call = |doc: &mut PageDocument<Link>, name: &str, args: &Value| match table.call(doc, name, args) {
        Err(CallError::Refused(r)) => Err((r.code, r.message)),
        other => Ok(other.unwrap()),
    };
    let read = call(&mut doc, "inspect", &json!({"what": "sheets"})).unwrap();
    let line = json!({"revision": read["revision"], "sheet": read["sheet"], "row": "line",
        "args": {"refs": [[0, 0], [50, 0]]}});
    doc.page_mut().way = Way::Lost;
    assert_eq!(call(&mut doc, "draw", &line).unwrap_err().0, "no_answer");
    doc.page_mut().way = Way::Clear;
    let drawn = call(&mut doc, "draw", &line).unwrap();
    assert_eq!((&drawn["drawn"], &drawn["made"][0]["length"]), (&json!(true), &json!(50.0)));
    assert_eq!(live(&mut doc).revision(), drawn["revision"], "one line, not two");

    let figure = json!({"revision": drawn["revision"], "sheet": drawn["sheet"], "row": "new_figure",
        "args": {"name": "Frame"}});
    doc.page_mut().person = Some((1, false));
    let (code, words) = call(&mut doc, "draw", &figure).unwrap_err();
    assert_eq!(code, "declined");
    assert!(words.ends_with("said: make it 60"), "{words}");
    assert_eq!(call(&mut doc, "draw", &figure).unwrap_err().0, "not_answered", "it is asked about anew");
    doc.page_mut().person = Some((1, true));
    assert_eq!(call(&mut doc, "draw", &figure).unwrap()["drawn"], true);
    assert_eq!(live(&mut doc).book().sheets.len(), 2);
}

/// The program goes on with another call after a silence of the page: with its answer, or why it is refused, it is told whether the
/// step before it was drawn. Once, and not of one that the person thinks about still.
#[test]
fn after_a_silence_the_next_call_tells_whether_the_step_was_drawn() {
    let mut doc = open();
    let mut table = Table::new(&ludwig_drafting::ARGUMENTS).in_one();
    let mut call = |doc: &mut PageDocument<Link>, name: &str, args: &Value| table.call(doc, name, args);
    let sheets = json!({"what": "sheets"});
    let read = call(&mut doc, "inspect", &sheets).unwrap();
    let line = |read: &Value, to: u32| json!({"revision": read["revision"], "sheet": read["sheet"], "row": "line", "args": {"refs": [[0, 0], [to, 0]]}});
    doc.page_mut().way = Way::Lost;
    assert!(call(&mut doc, "draw", &line(&read, 50)).is_err());
    doc.page_mut().way = Way::Clear;
    let next = call(&mut doc, "inspect", &sheets).unwrap();
    let told = next["before"].as_str().unwrap();
    assert!(told.starts_with("The step before this call was drawn, as revision ") && told.contains("line"), "{told}");
    assert_eq!(call(&mut doc, "inspect", &sheets).unwrap().get("before"), None, "once");

    // It is why the next step is refused, which was made for the drawing as it was.
    doc.page_mut().way = Way::Lost;
    assert!(call(&mut doc, "draw", &line(&next, 60)).is_err());
    doc.page_mut().way = Way::Clear;
    let Err(CallError::Refused(stale)) = call(&mut doc, "draw", &line(&next, 70)) else { panic!("it was drawn") };
    assert!(stale.code == "stale" && stale.message.contains("The step before this call was drawn"), "{stale:?}");

    // The page went before it was asked to draw.
    let read = call(&mut doc, "inspect", &sheets).unwrap();
    doc.page_mut().way = Way::Gone;
    assert!(call(&mut doc, "draw", &line(&read, 80)).is_err());
    doc.page_mut().way = Way::Clear;
    let next = call(&mut doc, "inspect", &sheets).unwrap();
    assert!(next["before"].as_str().unwrap().starts_with("The step before this call was not drawn: "), "{next}");

    // The person has not answered: nothing is over.
    let figure =
        json!({"revision": read["revision"], "sheet": read["sheet"], "row": "new_figure", "args": {"name": "Frame"}});
    assert!(call(&mut doc, "draw", &figure).is_err());
    assert_eq!(call(&mut doc, "inspect", &sheets).unwrap().get("before"), None);

    // A page loaded again has no receipts: it cannot say, and does not say no.
    doc.page_mut().way = Way::Lost;
    let read = call(&mut doc, "inspect", &sheets).unwrap();
    assert!(call(&mut doc, "draw", &line(&read, 90)).is_err());
    doc.page_mut().way = Way::Clear;
    let catalogue = live(&mut doc).catalogue().clone();
    doc.page_mut().page.0 = Pad::new(Config { project: "test".into(), seed: 7, epoch_ms: 1.1e12, catalogue });
    let next = call(&mut doc, "inspect", &sheets).unwrap();
    assert!(next["before"].as_str().unwrap().contains("may have been drawn"), "{next}");
}

/// A solid is given a colour while the person looks at it in White: the program is told that they do not see it, once for each view.
#[test]
fn a_colour_that_the_view_in_sight_does_not_show_is_told_once() {
    let mut doc = open();
    // The person has the figure open, so what is drawn on it needs no yes of theirs.
    live(&mut doc).command(Command::NewFigure { name: "Hut".into() }).unwrap();
    let mut table = Table::new(&ludwig_drafting::ARGUMENTS).in_one();
    let mut call = |doc: &mut PageDocument<Link>, name: &str, args: &Value| table.call(doc, name, args).unwrap();
    let mut now = call(&mut doc, "inspect", &json!({"what": "sheets"}));
    let mut draw = |doc: &mut PageDocument<Link>, row: &str, args: Value, then: Value| {
        let step = json!({"revision": now["revision"], "sheet": now["sheet"], "row": row, "args": args, "then": then});
        now = call(doc, "draw", &step);
        now.clone()
    };
    let solid = json!([{"row": "extrude", "args": {"outline": "step:0", "depth": 50, "name": "Box"}}]);
    let made = draw(&mut doc, "rectangle", json!({"corners": [[0, 0], [40, 40]]}), solid);
    let part = &made["parts"][0]["id"];
    let paint = |colour: &str| json!({"parts": [part], "colour": colour});
    doc.page_mut().in_sight = json!([{"name": "3D"}, {"name": "Perspective", "dress": {"style": "white"}}]);
    let mut notes =
        |colour: &str, doc: &mut PageDocument<Link>| draw(doc, "describe", paint(colour), json!([]))["notes"].clone();
    let why = "Perspective does not show this colour, as its look is white: the look model shows it";
    assert_eq!(notes("#aa3311", &mut doc), json!(["Box is #aa3311", why]));
    assert_eq!(notes("#1133aa", &mut doc), json!(["Box is #1133aa"]), "once");
    doc.page_mut().in_sight = json!([{"name": "3D"}]);
    assert_eq!(notes("#11aa33", &mut doc), json!(["Box is #11aa33"]), "paper shows it");
}

/// The page sends its book with the drawings of the solids in it. The program's copy has its engine cut none of them again but the one
/// it works on: of a large project all of them took four times the memory, and as long again (10.6).
#[test]
fn of_the_views_only_the_one_that_is_read_is_cut_in_the_copy() {
    let mut page = pad();
    page.command(Command::NewFigure { name: "Plan".into() }).unwrap();
    let mut draws = |row: &str, args: Value| {
        let made = page.call(row, &ludwig_book::json::parse(&args.to_string()).unwrap(), Vec::new()).unwrap();
        let (base, id) = (made.base, made.id.clone());
        page.commit_proposal(base, &id).unwrap();
        page.book().sheets.iter().flat_map(|s| &s.items).last().map(|i| i.meta.id.clone())
    };
    let outline = draws("rectangle", json!({"corners": [[10, -20], [50, 20]]}));
    draws("extrude", json!({"outline": outline, "depth": 50, "name": "Box"}));
    for name in ["A", "B"] {
        draws("section", json!({"from": [0, 0], "to": [100, 0], "name": name}));
    }
    let asked: Rc<RefCell<Vec<Option<Vec<String>>>>> = Rc::default();
    let (told, mut copy) = (asked.clone(), pad());
    copy.follow_with(follower(move |_, asked| {
        let views = asked.and_then(|a| a.views.as_ref());
        told.borrow_mut().push(views.map(|ids| ids.iter().map(|id| id.0.clone()).collect()));
        Some(Built::default())
    }));
    let link = Link { page: Open(page), way: Way::Clear, asked: Vec::new(), person: None, in_sight: json!([]) };
    let mut doc = PageDocument::new(link, copy);
    read(&mut doc);
    assert!(asked.take().iter().all(|views| views.as_ref().is_some_and(Vec::is_empty)), "the plan shows no solid");
    let view = live(&mut doc).book().sheets.iter().find(|s| s.head.name == "B").unwrap().head.meta.id.clone();
    let mut table = Table::new(&ludwig_drafting::ARGUMENTS).in_one();
    table.call(&mut doc, "inspect", &json!({"what": "items", "sheet": view})).unwrap();
    assert_eq!(asked.take().into_iter().flatten().flatten().collect::<Vec<_>>(), [view]);
}

/// Another book opened in the window is no change of the one that was read: it is another drawing, whose sheets may have
/// the same ids.
#[test]
fn a_book_opened_in_the_place_of_the_one_that_was_read_is_told_apart_from_a_change() {
    let mut doc = open();
    let base = read(&mut doc);
    let other = live(&mut doc).book().to_json();
    let p = doc.propose(&base, &line(10.0, 10.0)).unwrap();
    doc.commit(&base, &p.id).unwrap();
    let base = read(&mut doc);
    let p = doc.propose(&base, &line(20.0, 20.0)).unwrap();
    live(&mut doc).command(Command::Load { book: other }).unwrap();
    assert_eq!(doc.commit(&base, &p.id).unwrap_err().code, "wrong_session");
    let read = doc.inspect(Query::Sheets { offset: 0 }).unwrap();
    assert_ne!(read.scope.session, base.session);
    assert_eq!(read.record.get("since"), None, "the line is not told as taken away: {}", read.record);
}

/// A page loaded again is another session, even at the same revision: nothing read or proposed before holds.
#[test]
fn a_page_loaded_again_is_read_again() {
    let mut doc = open();
    let base = read(&mut doc);
    let p = doc.propose(&base, &line(10.0, 10.0)).unwrap();
    let catalogue = live(&mut doc).catalogue().clone();
    doc.page_mut().page.0 = Pad::new(Config { project: "test".into(), seed: 7, epoch_ms: 1.1e12, catalogue });
    assert_eq!(live(&mut doc).revision(), base.revision);
    assert_eq!(doc.commit(&base, &p.id).unwrap_err().code, "wrong_session");
    assert_eq!(doc.propose(&base, &line(10.0, 10.0)).unwrap_err().code, "wrong_session");
    assert_eq!(doc.measure(&base, "area", &json!({"at": [0, 0]})).unwrap_err().code, "wrong_session");
    let now = read(&mut doc);
    assert_ne!(now.session, base.session);
    assert_eq!(doc.commit(&now, &p.id).unwrap_err().code, "nothing_proposed");
    let p = doc.propose(&now, &line(10.0, 10.0)).unwrap();
    assert_eq!(doc.commit(&now, &p.id).unwrap(), now.revision + 1);
}

/// The person sees what the agent does: their window goes to its sheet, until their own hand is on the drawing. A change on a
/// sheet they did not open themselves waits for their yes, though they see it.
#[test]
fn the_window_goes_along_to_the_sheet_an_agent_works_on() {
    let mut doc = open();
    let page = read(&mut doc).sheet;
    live(&mut doc).command(Command::NewFigure { name: "Frame".into() }).unwrap();
    let figure = read(&mut doc).sheet;
    let follow = Command::Ai { open: None, tab: None, model: None, ask: None, pace: None, follow: Some(true) };
    live(&mut doc).command(follow).unwrap();
    doc.open(&page).unwrap();
    let there = doc.inspect(Query::Items { offset: 0 }).unwrap();
    assert_eq!((&live(&mut doc).active_sheet().0, there.record.get("person_on")), (&page, None));
    let made = doc.propose(&there.scope, &line(50.0, 50.0)).unwrap();
    assert_eq!(doc.commit(&there.scope, &made.id).unwrap_err().code, "not_answered");

    // They look at it closer: now it is their sheet, and the window stays there.
    live(&mut doc).command(Command::Zoom { k: 2.0 }).unwrap();
    let made = doc.propose(&there.scope, &line(50.0, 50.0)).unwrap();
    doc.commit(&there.scope, &made.id).unwrap();
    doc.open(&figure).unwrap();
    let there = doc.inspect(Query::Items { offset: 0 }).unwrap();
    assert_eq!((&live(&mut doc).active_sheet().0, &there.record["person_on"]), (&page, &json!(page)));
}

/// An agent opens any sheet to read and work on it (V157), and a window the person's hand was in stays where it is.
#[test]
fn an_agent_works_on_a_sheet_of_its_own_choice_and_the_person_stays_on_theirs() {
    let mut doc = open();
    let page = read(&mut doc).sheet;
    live(&mut doc).command(Command::NewFigure { name: "Frame".into() }).unwrap();
    let figure = read(&mut doc).sheet;
    assert_ne!(figure, page, "until it opens one, it is where the person is");
    doc.open(&page).unwrap();
    let there = doc.inspect(Query::Items { offset: 0 }).unwrap();
    assert_eq!((&there.scope.sheet, live(&mut doc).active_sheet().0.clone()), (&page, figure.clone()));
    assert_eq!(doc.open("attic").unwrap_err().code, "no_sheet");
    assert_eq!(read(&mut doc).sheet, page);
    // What it opened is gone: it is where the person is again.
    live(&mut doc).command(Command::DeleteSheet { sheet: page }).unwrap();
    assert_eq!(read(&mut doc).sheet, figure);
}

/// What was read is measured, though the person has turned to another sheet since.
#[test]
fn a_room_is_measured_on_the_sheet_it_was_read_on() {
    let mut doc = open();
    let base = read(&mut doc);
    let made = doc.propose(&base, &json!({"id": "rectangle", "args": {"corners": [[0, 0], [200, 100]]}})).unwrap();
    doc.commit(&base, &made.id).unwrap();
    let base = read(&mut doc);
    live(&mut doc).command(Command::NewSheet { kind: SheetKind::Paper, name: "Other".into() }).unwrap();
    let base = Scope { sheet: base.sheet, ..read(&mut doc) };
    let area = doc.measure(&base, "area", &json!({"at": [50, 50]})).unwrap();
    assert_eq!(area.values[0]["value"], 20_000.0);
}

/// What it changes on a sheet that is not open waits for a yes, though nobody told it to ask; on the open one it does not.
#[test]
fn a_change_on_a_sheet_that_is_not_open_waits_for_a_yes() {
    let mut doc = open();
    let page = read(&mut doc).sheet;
    live(&mut doc).command(Command::NewFigure { name: "Frame".into() }).unwrap();
    doc.open(&page).unwrap();
    let on = |doc: &mut PageDocument<Link>, id: &str| {
        live(doc).book().sheets.iter().find(|s| s.id().0 == id).unwrap().live().count()
    };
    let base = read(&mut doc);
    let made = doc.propose(&base, &line(50.0, 50.0)).unwrap();
    assert!(live(&mut doc).chrome().agent.last().unwrap().summary.starts_with("Line on Sheet 1"));
    assert_eq!(doc.commit(&base, &made.id).unwrap_err().code, "not_answered");
    // The person goes there to look: that is no yes.
    let figure = live(&mut doc).active_sheet().0.clone();
    live(&mut doc).command(Command::Select { sheet: page.clone() }).unwrap();
    assert_eq!(doc.commit(&base, &made.id).unwrap_err().code, "not_answered");
    live(&mut doc).command(Command::Select { sheet: figure.clone() }).unwrap();
    doc.page_mut().person = Some((1, true));
    doc.commit(&base, &made.id).unwrap();
    assert_eq!((on(&mut doc, &page), live(&mut doc).active_sheet().0.clone()), (1, figure.clone()));

    // Its own step there is taken back with a yes as well.
    let base = read(&mut doc);
    let back = doc.propose(&base, &json!({"id": "undo", "args": {}})).unwrap();
    doc.open(&figure).unwrap();
    let base = read(&mut doc);
    assert_eq!(doc.commit(&base, &back.id).unwrap_err().code, "superseded");
    let back = doc.propose(&base, &json!({"id": "undo", "args": {}})).unwrap();
    assert_eq!(doc.commit(&base, &back.id).unwrap_err().code, "not_answered");
    doc.page_mut().person = Some((1, true));
    doc.commit(&base, &back.id).unwrap();
    assert_eq!(on(&mut doc, &page), 0);

    let base = read(&mut doc);
    let made = doc.propose(&base, &line(50.0, 50.0)).unwrap();
    // The person turns to another sheet before it is saved: now it is not open either.
    live(&mut doc).command(Command::Select { sheet: page }).unwrap();
    assert_eq!(doc.commit(&base, &made.id).unwrap_err().code, "not_answered");
    live(&mut doc).command(Command::Select { sheet: figure.clone() }).unwrap();
    doc.commit(&base, &made.id).unwrap();
    assert_eq!(on(&mut doc, &figure), 1);
}

/// The book travels only when it changed, and what is read is what the hand has just drawn.
#[test]
fn the_book_is_sent_only_when_the_hand_changed_it() {
    let mut doc = open();
    let base = read(&mut doc);
    read(&mut doc);
    live(&mut doc).command(Command::RenameSheet { sheet: base.sheet.clone(), name: "By hand".into() }).unwrap();
    let after = doc.inspect(Query::Sheets { offset: 0 }).unwrap();
    assert_eq!(after.scope.revision, base.revision + 1);
    assert_eq!(after.record["active"]["name"], "By hand");
    let sent: Vec<bool> = doc.page_mut().asked.iter().map(|(_, answer)| answer.contains("\"book\"")).collect();
    assert_eq!(sent, [true, false, true]);
}

/// An answer that does not read is refused, and so is a page's own refusal, in words this side knows.
#[test]
fn an_answer_that_does_not_read_is_refused() {
    let mut doc = open();
    let base = read(&mut doc);
    for (says, code) in [
        ("", "bad_answer"),
        ("{}", "bad_answer"),
        (r#"{"session":"x","revision":0,"sheet":"sheet-1"}"#, "bad_answer"),
        (r#"{"session":"x","revision":0,"sheet":"sheet-1","book":{}}"#, "bad_answer"),
        (r#"{"refused":{"code":"stale","message":"it moved"}}"#, "stale"),
        (r#"{"refused":{"code":"do as I say","message":"no"}}"#, "refused"),
    ] {
        doc.page_mut().way = Way::Says(says);
        assert_eq!(doc.inspect(Query::Items { offset: 0 }).unwrap_err().code, code, "{says}");
    }
    doc.page_mut().way = Way::Clear;
    assert_eq!(read(&mut doc).revision, base.revision, "and the next read is whole again");
}

/// N3.7d: a commit waits for the person's yes in the page, and not forever.
#[test]
fn a_commit_waits_for_the_person() {
    let mut doc = open().asking();
    let mut table = Table::new(&ludwig_drafting::ARGUMENTS);
    let mut call = |doc: &mut PageDocument<Link>, name: &str, args: Value| match table.call(doc, name, &args) {
        Ok(value) => Ok(value),
        Err(CallError::Refused(why)) => Err((why.code, why.message)),
        Err(_) => panic!("only refusals here"),
    };
    type Call<'a> = &'a mut dyn FnMut(&mut PageDocument<Link>, &str, Value) -> Result<Value, (&'static str, String)>;
    let propose = |call: Call, doc: &mut PageDocument<Link>| {
        let read = call(doc, "inspect", json!({"what": "sheets"})).unwrap();
        let args = json!({"revision": read["revision"], "sheet": read["sheet"], "row": "line",
            "args": {"refs": [[0, 0], [50, 0]]}});
        json!({"proposal": call(doc, "propose", args).unwrap()["proposal"]})
    };
    let id = propose(&mut call, &mut doc);
    let before = live(&mut doc).revision();
    assert_eq!(call(&mut doc, "commit", id.clone()).unwrap_err().0, "not_answered");
    assert_eq!(live(&mut doc).revision(), before);
    doc.page_mut().person = Some((2, true));
    assert_eq!(call(&mut doc, "commit", id.clone()).unwrap()["revision"], before + 1);
    assert_eq!(call(&mut doc, "commit", id).unwrap()["revision"], before + 1, "asked again: the same one");

    let id = propose(&mut call, &mut doc);
    doc.page_mut().person = Some((1, false));
    let (code, words) = call(&mut doc, "commit", id).unwrap_err();
    assert_eq!(code, "declined");
    assert!(words.ends_with("said: make it 60"), "{words}");
    assert_eq!(live(&mut doc).revision(), before + 1);
}

/// The page of a host that lets every checked proposal through still holds a deletion until the person has answered it.
#[test]
fn a_deletion_waits_in_the_page_whatever_the_host_allows() {
    let mut doc = open();
    let mut table = Table::new(&ludwig_drafting::ARGUMENTS);
    let mut call = |doc: &mut PageDocument<Link>, name: &str, args: Value| match table.call(doc, name, &args) {
        Ok(value) => Ok(value),
        Err(CallError::Refused(why)) => Err(why.code),
        Err(_) => panic!("the page asks, not the host"),
    };
    let read = call(&mut doc, "inspect", json!({"what": "sheets"})).unwrap();
    let on = |revision: u64, row: &str, args: Value| json!({"revision": revision, "sheet": read["sheet"], "row": row, "args": args});
    let now = read["revision"].as_u64().unwrap();
    let made = call(&mut doc, "propose", on(now, "line", json!({"refs": [[0, 0], [50, 0]]}))).unwrap();
    call(&mut doc, "commit", json!({"proposal": made["proposal"]})).unwrap();
    let items = json!({"items": [made["record"]["made"][0]["id"]]});
    let id = json!({"proposal": call(&mut doc, "propose", on(now + 1, "delete", items)).unwrap()["proposal"]});
    assert_eq!(call(&mut doc, "commit", id.clone()), Err("not_answered"));
    assert_eq!(live(&mut doc).revision(), now + 1);
    doc.page_mut().person = Some((1, true));
    assert_eq!(call(&mut doc, "commit", id).unwrap()["revision"], now + 2);
}

/// Where the person will be asked, the answer to `propose` says so before; with their key Never ask nothing is, a deletion neither (V489).
#[test]
fn a_proposal_says_that_its_commit_will_wait() {
    let mut doc = open();
    let base = read(&mut doc);
    let made = doc.propose(&base, &line(50.0, 50.0)).unwrap();
    assert!(made.record.get("waits").is_none(), "on the sheet that is open it does not");
    doc.commit(&base, &made.id).unwrap();
    let gone = json!({"id": "delete", "args": {"items": [made.record["made"][0]["id"]]}});
    let base = read(&mut doc);
    assert_eq!(doc.propose(&base, &gone).unwrap().record["waits"], true);
    let never = Command::Ai { open: None, tab: None, model: None, ask: Some(Ask::Never), pace: None, follow: None };
    live(&mut doc).command(never).unwrap();
    let gone = doc.propose(&base, &gone).unwrap();
    assert!(gone.deletes && gone.record.get("waits").is_none());
    assert_eq!(doc.commit(&base, &gone.id).unwrap(), base.revision + 1);
}

/// An agent has the window show other views: the page lays them out, and says what is in sight.
#[test]
fn an_agent_sets_the_views_of_the_window() {
    let mut doc = open();
    let mut table = Table::new(&ludwig_drafting::ARGUMENTS).beside_window();
    let four = r#"{"shape":"four","show":["sheet-1","Top","Front","Home"]}"#;
    doc.page_mut().way = Way::Says(four);
    let mut call = |doc: &mut PageDocument<Link>, args: Value| table.call(doc, "views", &args);
    let asked = json!({"shape": "four", "show": ["sheet-1", "top"]});
    assert_eq!(call(&mut doc, asked).unwrap(), serde_json::from_str::<Value>(four).unwrap());
    let question = json!({"ask": "views", "shape": "four", "show": ["sheet-1", "top"]});
    assert_eq!(doc.page_mut().asked.last().unwrap().0, question);
    call(&mut doc, Value::Null).unwrap();
    assert_eq!(doc.page_mut().asked.last().unwrap().0, json!({"ask": "views", "shape": null, "show": null}));
    // "Orbit the house at eye level" is one call.
    let round = json!({"show": ["Eye level"], "orbit": 360, "about": "house", "seconds": 20});
    call(&mut doc, round).unwrap();
    let question = json!({"ask": "views", "shape": null, "show": ["Eye level"], "orbit": 360.0, "about": "house", "seconds": 20.0});
    assert_eq!(doc.page_mut().asked.last().unwrap().0, question);

    call(&mut doc, json!({"picture": "Top"})).unwrap();
    let question = json!({"ask": "views", "shape": null, "show": null, "picture": "Top", "size": [1200, 800]});
    assert_eq!(doc.page_mut().asked.last().unwrap().0, question);

    // The solids look so in the views it names, by each name that a look has (4.12) or had (V620).
    let named = <ludwig_book::dress::Style as ludwig_book::json::Named>::NAMES;
    for look in named.iter().chain(&["wireframe", "drawing", "see-through"]) {
        call(&mut doc, json!({"show": ["sheet-1"], "look": look})).unwrap();
        let question = json!({"ask": "views", "shape": null, "show": ["sheet-1"], "look": look});
        assert_eq!(doc.page_mut().asked.last().unwrap().0, question);
    }

    // Near a part or a box, in the window or in a picture.
    for near in [
        json!({"about": "Court"}),
        json!({"picture": "Top", "size": [800, 600], "within": [0.0, 0.0, 0.0, 9.0, 9.0, 3.0]}),
    ] {
        call(&mut doc, near.clone()).unwrap();
        let mut question = json!({"ask": "views", "shape": null, "show": null});
        question.as_object_mut().unwrap().extend(near.as_object().unwrap().clone());
        assert_eq!(doc.page_mut().asked.last().unwrap().0, question);
    }

    let code = |r: Result<Value, CallError>| match r {
        Err(CallError::Refused(refusal)) => refusal.code,
        other => panic!("{other:?}"),
    };
    let sent = doc.page_mut().asked.len();
    let many = json!({"shape": "beside", "show": ["sheet-1", "Top", "Front"]});
    let odd = [
        json!({"look": "glass"}),
        json!({"orbit": "round"}),
        json!({"orbit": 1e9}),
        json!({"orbit": 90, "seconds": -1}),
        json!({"about": 1}),
        json!({"about": "a", "within": [0, 0, 0, 1, 1, 1]}),
        json!({"within": [0, 0, 1, 1]}),
        json!({"within": [0, 0, 0, 1, 1]}),
        json!({"within": [0, 0, 0, 1, 1, 0]}),
        json!({"size": [800, 600]}),
        json!({"picture": "Top", "size": [800]}),
        json!({"picture": "Top", "size": [1, 9000]}),
    ];
    let shown = [json!({"shape": "five"}), json!({"show": "sheet-1"}), json!({"show": []}), json!({"show": [1]}), many];
    for args in odd.into_iter().chain(shown) {
        assert_eq!(code(call(&mut doc, args.clone())), "bad_arguments", "{args}");
    }
    assert_eq!(doc.page_mut().asked.len(), sent, "none of them reaches the page");
    doc.page_mut().way = Way::Says(r#"{"refused":{"code":"no_view","message":"no view `Left`"}}"#);
    assert_eq!(code(call(&mut doc, json!({"show": ["Left"]}))), "no_view");
    // A book without a window has none to set.
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    assert_eq!(code(table.call(&mut doc, "views", &json!({"shape": "one"}))), "no_window");
}

/// The person's settings are the page's: an agent reads them, sets one, and is told which are not its own to set.
#[test]
fn an_agent_sets_what_the_person_asked_for() {
    let mut doc = open();
    let mut table = Table::new(&ludwig_drafting::ARGUMENTS).beside_window();
    let code = |r: Result<Value, CallError>| match r {
        Err(CallError::Refused(r)) => r.code,
        other => panic!("not refused: {other:?}"),
    };
    let mut call = |doc: &mut PageDocument<Link>, args: Value| table.call(doc, "settings", &args);
    let all = call(&mut doc, Value::Null).unwrap();
    assert!(all["settings"].as_array().unwrap().iter().any(|s| s["id"] == "osnap" && s["is"] == "on"), "{all}");
    let one = call(&mut doc, json!({"id": "osnap", "to": "off"})).unwrap();
    assert_eq!((&one["settings"][0]["is"], &one["settings"][0]["changed"]), (&json!("off"), &json!(true)));
    assert!(!live(&mut doc).chrome().assist.now.osnap, "the hand draws by it");
    let one = call(&mut doc, json!({"id": "osnap", "reset": true})).unwrap();
    assert_eq!(one["settings"][0]["is"], "on");
    assert_eq!(code(call(&mut doc, json!({"id": "ask", "to": "never"}))), "refused");
    assert_eq!(code(call(&mut doc, json!({"to": "off"}))), "bad_arguments");
    let mut pad = pad();
    assert_eq!(code(table.call(&mut PadDocument::new(&mut pad), "settings", &Value::Null)), "no_window");
}

/// A step that need not wait shows in the page for a moment all the same, and the person may answer it there. The program
/// that commits it next hears their answer, not that the book has changed or that nothing was proposed.
#[test]
fn an_answer_given_before_the_program_commits_is_heard() {
    let mut doc = open();
    let answer = |doc: &mut PageDocument<Link>, proposal: &str, yes: bool| {
        let words = if yes { "" } else { "too long" };
        live(doc).command(Command::Answer { proposal: proposal.into(), yes, words: words.into() }).unwrap();
    };
    let base = read(&mut doc);
    let made = doc.propose(&base, &line(50.0, 50.0)).unwrap();
    answer(&mut doc, &made.id, true);
    let now = live(&mut doc).revision();
    assert_eq!(doc.commit(&base, &made.id), Ok(now));

    let base = read(&mut doc);
    let made = doc.propose(&base, &line(80.0, 50.0)).unwrap();
    answer(&mut doc, &made.id, false);
    let why = doc.commit(&base, &made.id).unwrap_err();
    assert!(why.code == "declined" && why.message.ends_with("said: too long"), "{why:?}");
    assert_eq!(live(&mut doc).revision(), now);
}

/// A step of many rows is told to the person by the names of its commands, each once, and many lengths are not listed.
#[test]
fn a_step_of_many_rows_is_told_in_one_line() {
    let mut doc = open();
    let base = read(&mut doc);
    let mut step = line(50.0, 50.0);
    let more = (1..8).map(|i| line(50.0, 50.0 + f64::from(i)));
    let room = json!({"id": "rectangle", "args": {"corners": [[0, 0], [200, 100]]}});
    step["then"] = more.chain([room]).collect();
    let made = doc.propose(&base, &step).unwrap();
    assert_eq!(
        live(&mut doc).chrome().agent.last().unwrap().summary,
        "Line ×8, Rectangle on Sheet 1: makes 9 items; 1 check passed."
    );
    assert!(made.summary.starts_with("line ×8, rectangle on "), "{}", made.summary);
}
