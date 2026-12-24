//! The port over an open page: what can go wrong on the way to it.

use crate::pad::{Open, line, pad};
use ludwig_agent::page::{Page, PageDocument};
use ludwig_agent::port::{Document, Query, Refusal};
use ludwig_agent::tools::{CallError, Table};
use ludwig_sketchbook::pad::{Command, Config, Pad};
use serde_json::{Value, json};

/// What happens to the next question.
#[derive(Default, PartialEq)]
enum Way {
    #[default]
    Clear,
    /// No page is open.
    Shut,
    /// The page commits, and its answer is lost.
    Lost,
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
}

impl Page for Link {
    fn ask(&mut self, question: &str) -> Result<String, Refusal> {
        if self.way == Way::Shut {
            return Err(Refusal { code: "no_page", message: "no page is open".into() });
        }
        let answer = self.page.ask(question)?;
        let question: Value = serde_json::from_str(question).unwrap();
        let commit = question["ask"] == "commit";
        self.asked.push((question, answer.clone()));
        match self.way {
            Way::Lost if commit => Err(Refusal { code: "no_answer", message: "the page did not answer".into() }),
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
    PageDocument::new(Link { page: Open(pad()), way: Way::Clear, asked: Vec::new(), person: None }, pad())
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

/// Beside a person an agent stays on their sheet, so it is not offered a new one, and is told whom to ask.
#[test]
fn a_new_figure_beside_a_person_is_theirs_to_make() {
    let mut doc = open();
    assert!(doc.rows().iter().all(|r| r.id != "new_figure") && doc.rows().iter().any(|r| r.id == "extrude"));
    let base = read(&mut doc);
    let refused = doc.propose(&base, &json!({"id": "new_figure", "args": {"name": "Frame"}})).unwrap_err();
    assert_eq!(refused.code, "other_sheet");
    assert!(refused.message.contains("ask the person"), "{}", refused.message);
    assert!(doc.rows().iter().all(|r| r.id != "import_dxf"));
    let file = json!({"id": "import_dxf", "args": {"name": "Site", "dxf": "0\nEOF\n"}});
    assert_eq!(doc.propose(&base, &file).unwrap_err().code, "other_sheet");
    assert_eq!(live(&mut doc).book().sheets.len(), 1);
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

/// The person's sheet is the one worked on: a program beside them does not turn the page, nor work out of their sight.
#[test]
fn beside_a_person_the_sheet_is_theirs_to_choose() {
    let mut doc = open();
    let page = read(&mut doc).sheet;
    live(&mut doc).command(Command::NewFigure { name: "Frame".into() }).unwrap();
    let figure = read(&mut doc).sheet;
    doc.open(&figure).unwrap();
    let refused = doc.open(&page).unwrap_err();
    assert_eq!(refused.code, "other_sheet");
    assert!(refused.message.contains("works on Frame") && refused.message.contains("open Sheet 1"), "{refused:?}");
    assert_eq!(doc.open("attic").unwrap_err().code, "no_sheet");
    assert_eq!((live(&mut doc).active_sheet().0.clone(), read(&mut doc).sheet), (figure.clone(), figure));
    live(&mut doc).command(Command::Select { sheet: page.clone() }).unwrap();
    doc.open(&page).unwrap();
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
