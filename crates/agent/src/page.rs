//! The document port for a drawing open in a page (N3.7).
//!
//! The page holds the one writer, the session the hand draws in. This side asks it
//! ([`Pad::answer`](ludwig_sketchbook::pad::Pad::answer) has the questions) and keeps a copy of the book, only to read
//! from. Nothing here ever edits that copy, so the two cannot drift: a copy of another revision is replaced whole.

use crate::beside::still_holds;
use crate::open::Open;
use crate::pad::{RULES, inspected, measured, next_session, no_sheet, proposed, refusal, refuse, rows, turned_down};
use crate::person;
use crate::port::{Document, Inspection, Measured, Proposed, Query, Refusal, Row, Scope, Views};
use crate::rules::{self, Pace, Rules};
use crate::since::Told;
use ludwig_book::{inspect, json as own};
use ludwig_sketchbook::pad::{Command, Pad, PadError, ProposalRefusal};
use ludwig_sketchbook::tool::catalogue::FileText;
use serde_json::value::RawValue;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// The way to the open page.
pub trait Page {
    /// Carries one question to the page and brings its answer back. Refused when no page is open (`no_page`) or none
    /// answers in time (`no_answer`): then the question may still have been met.
    fn ask(&mut self, question: &str) -> Result<String, Refusal>;

    /// Rests before the page is asked again whether the person has answered, which it was `asked` times. False when the
    /// program has waited long enough and should be told so.
    fn rest(&mut self, asked: u32) -> bool;

    /// Whether the program has asked for something else meanwhile: then it is not kept waiting for a word of the person.
    fn wanted(&self) -> bool {
        false
    }
}

/// What a page may refuse with. A code goes on to the model, so a word not in this list does not.
const CODES: [&str; 21] = [
    "bad_request",
    "check_failed",
    "declined",
    "empty_proposal",
    "invalid",
    "no_layer",
    "no_sheet",
    "no_view",
    "nothing_proposed",
    "out_of_scope",
    "proposal_ids_exhausted",
    "refused",
    "refused_by_book",
    "row_not_callable",
    "row_not_reading",
    "row_reads",
    "sheet_changed",
    "stale",
    "superseded",
    "unknown_row",
    "wrong_session",
];

/// How many parts a step has at most where the person follows each.
const MOST: usize = 5;
/// How often a step is sent anew while the person goes on drawing elsewhere.
const ANEW: usize = 5;
/// For how many rests of the page (0.4 s each) they see it as a proposal before it is drawn.
const SEEN: u32 = 2;

/// Hold one for the lifetime of the host's document connection.
pub struct PageDocument<P> {
    page: P,
    /// The page's book as last read, to read from.
    copy: Pad,
    /// Which page session and revision `copy` is.
    known: Option<Known>,
    /// This connection's number for the page session `known`.
    session: u64,
    proposed: Option<(Scope, String)>,
    told: Told,
    rules: Rules,
    open: Open,
    pace: Pace,
    /// The person says yes to each commit in the page.
    person: bool,
    /// The sheet the agent opened to work on (V157); else it is where the person is.
    on: Option<String>,
    /// The program the agent is, which the person can write to. The model in the page is none: they talk to it there.
    program: Option<String>,
    /// How far it has heard them, as the page said it last.
    heard: Value,
    /// What they wrote that no answer has carried yet.
    words: Vec<String>,
}

struct Known {
    session: String,
    revision: u64,
}

impl<P: Page> PageDocument<P> {
    /// `copy` is a pad with the rows the page has; its book is replaced at the first read.
    pub fn new(page: P, mut copy: Pad) -> Self {
        copy.cuts_what_shows(); // the page sends its own up to date
        let session = next_session();
        Self {
            page,
            copy,
            known: None,
            session,
            proposed: None,
            told: Told::default(),
            rules: Rules::default(),
            open: Open::default(),
            pace: Pace::default(),
            person: false,
            on: None,
            program: None,
            heard: Value::Null,
            words: Vec::new(),
        }
    }

    /// A commit waits until the person says yes in the page.
    #[must_use]
    pub fn asking(self) -> Self {
        Self { person: true, ..self }
    }

    /// Another agent begins: it has read nothing and proposed nothing yet.
    pub fn begin(&mut self) {
        (self.session, self.proposed, self.told, self.on) = (next_session(), None, Told::default(), None);
        self.rules.forget();
        self.open.forget();
        self.pace.forget();
    }

    pub fn page_mut(&mut self) -> &mut P {
        &mut self.page
    }

    fn ask(&mut self, question: &Value) -> Result<Value, Refusal> {
        self.asks(question).map(|(answer, _)| answer)
    }

    /// The same, and apart from it the book, where the answer has one: a large one is read once alone, and by nobody twice.
    fn asks(&mut self, question: &Value) -> Result<(Value, Option<String>), Refusal> {
        let mut question = question.clone();
        if let Some(name) = &self.program {
            question["program"] = json!({"name": name, "heard": self.heard});
        }
        let answer = self.page.ask(&question.to_string())?;
        let (mut answer, book) = apart(&answer).map_err(|e| garbled(&e.to_string()))?;
        if let Some(mut words) = answer.as_object_mut().and_then(|a| a.remove("words")) {
            self.heard = words["heard"].take();
            self.words
                .extend(words["said"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned));
        }
        let Some(refused) = answer.get("refused") else { return Ok((answer, book)) };
        let code = CODES.into_iter().find(|&c| refused["code"] == c).unwrap_or("refused");
        Err(refuse(code, refused["message"].as_str().unwrap_or("the page refused")))
    }

    /// Has the copy show another book or sheet, with all of a drawing of the solids that is then in hand.
    fn shows(&mut self, what: Command) -> Result<(), PadError> {
        self.copy.command(what)?;
        while self.copy.has_more() {
            self.copy.follow();
        }
        Ok(())
    }

    /// Where the agent works now, with the copy brought up to the page.
    fn read(&mut self) -> Result<Scope, Refusal> {
        self.read_both().map(|(scope, _)| scope)
    }

    /// The same, with the sheet the person has open and what their hand holds there.
    fn read_both(&mut self) -> Result<(Scope, (String, Value)), Refusal> {
        let known = self.known.as_ref().map(|k| json!({"session": k.session, "revision": k.revision}));
        let (mut now, book) =
            self.asks(&json!({"ask": "read", "known": known, "on": self.on, "person": self.person}))?;
        let text = |key: &str| now[key].as_str().map(str::to_owned).ok_or_else(|| garbled(key));
        let (session, open) = (text("session")?, text("sheet")?);
        let revision = now["revision"].as_u64().ok_or_else(|| garbled("revision"))?;
        if self.known.as_ref().is_some_and(|k| k.session != session) {
            // Another page, this one loaded again, or another book opened in it: nothing read or proposed before holds.
            (self.session, self.proposed, self.told, self.on) = (next_session(), None, Told::default(), None);
            self.rules.forget();
            self.open.forget();
            self.pace.forget();
        }
        self.rules.hold(rules::lines(&now["rules"]));
        self.open.hold(now["faults"].take());
        self.pace.hold(&now["pace"]);
        if let Some(book) = book {
            self.known = None;
            self.shows(Command::Load { book }).map_err(|e| garbled(&e.to_string()))?;
            self.known = Some(Known { session, revision });
        } else if self.known.as_ref().is_none_or(|k| k.session != session || k.revision != revision) {
            return Err(garbled("no book"));
        }
        self.on = self.on.take().filter(|on| inspect::sheet(self.copy.book(), on).is_some());
        let sheet = self.on.clone().unwrap_or_else(|| open.clone());
        if self.copy.active_sheet().0 != sheet {
            self.shows(Command::Select { sheet: sheet.clone() }).map_err(|e| garbled(&e.to_string()))?;
        }
        Ok((Scope { session: self.session, revision, sheet }, (open, now["hand"].take())))
    }

    /// The step with what its file holds in place of the text ([`FileText`]), which the page cannot read.
    fn read_file(&self, step: &mut Value) -> Result<(), Refusal> {
        let row = step["id"].as_str().and_then(|id| self.copy.catalogue().find(id));
        let Some(FileText { argument, read }) = row.and_then(|row| row.call()?.file) else { return Ok(()) };
        let Some(text) = step["args"][argument].as_str() else { return Ok(()) };
        let args = own::parse(&step["args"].to_string()).map_err(|e| refuse("bad_request", e.to_string()))?;
        let drawn = read(text, &args).map_err(|why| refusal(PadError::Call(why)))?;
        step["args"][argument] = serde_json::from_str(&drawn).map_err(|e| garbled(&e.to_string()))?;
        Ok(())
    }

    /// Together with the person a step is small enough to follow, is of the plan they started, and comes when their hand is free.
    fn hand_free(&mut self, request: &Value, step: &Value) -> Result<(), Refusal> {
        let things = 1 + request["then"].as_array().map_or(0, Vec::len);
        if things > MOST {
            let why = format!(
                "the person follows each step (Together), and this one has {things} parts: send at most {MOST}, one named thing of the \
                 drawing, and the rest with the next calls. Nothing is drawn"
            );
            return Err(refuse("bad_request", why));
        }
        let question = json!({"ask": "hand", "step": step});
        let mut asked = 1;
        let free = loop {
            let now = self.ask(&question)?;
            if now["waiting"] != true {
                break now;
            }
            if !self.page.rest(asked) {
                let why = "the person is in the middle of drawing something themselves, so nothing is drawn yet: make the same call again to go \
                           on waiting";
                return Err(refuse("not_answered", why));
            }
            asked += 1;
        };
        let (code, why) = match free["plan"].as_str() {
            None => return Ok(()),
            Some("none") => (
                "no_plan",
                "the person wants to hear first what you will do: send 1 to 8 `steps` with `talk`, and wait for Start",
            ),
            Some("waits") => (
                "no_plan",
                "the person has not started your plan: call `talk` with wait until they do, or say what to change",
            ),
            Some("person") => {
                ("not_yours", "the person does this step of the plan themselves: go on with the next one")
            }
            Some("nobody") => ("not_yours", "the person left this step out of the plan: go on with the next one"),
            Some(_) => ("bad_request", "`plan`: the plan that was started has no step of this number"),
        };
        Err(refuse(code, format!("{why}. Nothing is drawn")))
    }

    /// The same step for the book as it is now, and its answer, where the person changed only what it has nothing to do with. Else
    /// it is refused as before, with `why`.
    fn beside(&mut self, scope: &Scope, step: &Value, why: Refusal) -> Result<(Scope, Value), Refusal> {
        for _ in 0..ANEW {
            let now = Scope { sheet: scope.sheet.clone(), ..self.read()? };
            let holds = now.session == scope.session
                && self.told.then(scope).is_some_and(|then| still_holds(then, &mut self.copy, &scope.sheet, step));
            if !holds {
                break;
            }
            match self.ask(&json!({"ask": "propose", "at": self.at(&now)?, "request": step})) {
                Err(why) if why.code == "stale" => {}
                answer => return answer.map(|answer| (now, answer)),
            }
        }
        Err(why)
    }

    /// The scope as the page knows it, or a refusal when it is of another connection or page session.
    fn at(&self, scope: &Scope) -> Result<Value, Refusal> {
        match &self.known {
            Some(k) if scope.session == self.session => {
                Ok(json!({"session": k.session, "revision": scope.revision, "sheet": scope.sheet}))
            }
            _ => Err(turned_down(ProposalRefusal::OtherSession)),
        }
    }
}

impl<P: Page> Document for PageDocument<P> {
    fn rows(&self) -> Vec<Row> {
        rows(&self.copy)
    }

    fn sheet(&self) -> String {
        self.copy.active_sheet().0.clone()
    }

    /// The next question tells the page, whose window says so, and goes along where the person asked it to.
    fn open(&mut self, sheet: &str) -> Result<(), Refusal> {
        self.read()?;
        inspect::sheet(self.copy.book(), sheet).ok_or_else(|| no_sheet(sheet))?;
        self.on = Some(sheet.to_owned());
        Ok(())
    }

    fn inspect(&mut self, query: Query<'_>) -> Result<Inspection, Refusal> {
        let (scope, (open, hand)) = self.read_both()?;
        let mut record = inspected(&self.copy, query, &scope, &mut self.told)?;
        let person = person::told(self.copy.book(), &open, &hand)?;
        if !person.is_null() {
            record["person"] = person;
        }
        if let Some(rules) = self.rules.news() {
            record[RULES] = rules;
        }
        if let Some(points) = self.open.news(self.copy.book()) {
            record["open"] = points;
        }
        if open != scope.sheet {
            record["person_on"] = open.into();
        }
        Ok(Inspection { scope, record })
    }

    fn measure(&mut self, scope: &Scope, row: &str, args: &Value) -> Result<Measured, Refusal> {
        self.at(scope)?;
        let now = self.read()?;
        let changed = [
            (now.session != scope.session, ProposalRefusal::OtherSession),
            (now.revision != scope.revision, ProposalRefusal::Stale),
        ];
        if let Some((_, why)) = changed.into_iter().find(|(is, _)| *is) {
            return Err(turned_down(why));
        }
        // The person may have turned to another sheet since: what was read is measured all the same.
        if now.sheet != scope.sheet {
            let there = Command::Select { sheet: scope.sheet.clone() };
            self.shows(there).map_err(|_| no_sheet(&scope.sheet))?;
        }
        measured(&mut self.copy, scope, row, args)
    }

    fn propose(&mut self, scope: &Scope, request: &Value) -> Result<Proposed, Refusal> {
        let at = self.at(scope)?;
        let mut request = request.clone();
        let step = request.as_object_mut().and_then(|r| r.remove("plan")).unwrap_or_default();
        self.read_file(&mut request)?;
        for step in request.get_mut("then").and_then(Value::as_array_mut).into_iter().flatten() {
            self.read_file(step)?;
        }
        if self.pace.together() {
            self.hand_free(&request, &step)?;
        }
        let (scope, mut answer) = match self.ask(&json!({"ask": "propose", "at": at, "request": request})) {
            Err(why) if why.code == "stale" => self.beside(scope, &request, why)?,
            answer => (scope.clone(), answer?),
        };
        let scope = &scope;
        self.proposed = None;
        let summary = answer["summary"].as_str().ok_or_else(|| garbled("summary"))?.to_owned();
        let mut record = answer["record"].take();
        if answer["waits"] == true {
            record["waits"] = true.into();
        }
        if let Some(since) = self.told.since(scope, self.copy.book()) {
            record["since"] = since;
        }
        let answer = proposed(scope, record, summary)?;
        self.proposed = Some((scope.clone(), answer.id.clone()));
        Ok(answer)
    }

    fn asks(&self) -> bool {
        true
    }

    fn views(&mut self, asked: &Views) -> Result<Value, Refusal> {
        let mut question = json!({"ask": "views", "shape": asked.shape, "show": asked.show});
        for (key, v) in [
            ("look", json!(asked.look)),
            ("orbit", json!(asked.orbit)),
            ("about", json!(asked.about)),
            ("seconds", json!(asked.seconds)),
        ] {
            if !v.is_null() {
                question[key] = v;
            }
        }
        if let Some((name, size)) = asked.picture {
            (question["picture"], question["size"]) = (json!(name), json!(size));
        }
        if let Some(part) = &asked.within {
            question["within"] = json!(part);
        }
        let seen = self.ask(&question)?;
        if seen["shape"].is_string() && seen["show"].is_array() { Ok(seen) } else { Err(garbled("views")) }
    }

    fn settings(&mut self, id: Option<&str>, to: Option<&str>, reset: bool) -> Result<Value, Refusal> {
        let said = self.ask(&json!({"ask": "settings", "id": id, "to": to, "reset": reset}))?;
        if said["settings"].is_array() { Ok(said) } else { Err(garbled("settings")) }
    }

    fn called_by(&mut self, program: &str) {
        if self.program.as_deref() != Some(program) {
            self.program = Some(program.to_owned());
        }
    }

    fn person_says(&mut self) -> Vec<String> {
        if !self.words.is_empty() {
            // The person sees at once that it was read. Failing that, the next question says so.
            let _ = self.ask(&json!({"ask": "talk"}));
        }
        let mut words = std::mem::take(&mut self.words);
        words.extend(self.pace.news());
        words
    }

    fn talk(&mut self, say: Option<&str>, steps: &[String], choices: &[String], wait: bool) -> Result<bool, Refusal> {
        let mut waits = wait && self.words.is_empty();
        let mut now =
            self.ask(&json!({"ask": "talk", "say": say, "steps": steps, "choices": choices, "waits": waits}))?;
        let mut asked = 1;
        while now["waiting"] == true {
            // The last question says that it waits no more.
            waits = self.page.rest(asked) && !self.page.wanted();
            asked += 1;
            now = self.ask(&json!({"ask": "talk", "waits": waits}))?;
        }
        Ok(wait && self.words.is_empty())
    }

    /// The page remembers what it committed, so an answer lost on the way is found again here. One that was loaded again has
    /// forgotten, and says that it is another.
    fn receipt(&mut self, id: &str) -> Result<Option<u64>, Refusal> {
        let session = self.known.as_ref().map(|k| &k.session);
        Ok(self.ask(&json!({"ask": "receipt", "proposal": id, "session": session}))?["revision"].as_u64())
    }

    fn commit(&mut self, scope: &Scope, id: &str) -> Result<u64, Refusal> {
        let at = self.at(scope)?;
        let (expected_scope, expected_id) =
            self.proposed.as_ref().ok_or_else(|| refuse("nothing_proposed", "nothing proposed on this connection"))?;
        if expected_scope != scope || expected_id != id {
            return Err(Refusal::superseded(expected_id));
        }
        let question = json!({"ask": "commit", "at": at, "proposal": id, "person": self.person});
        let mut asked = 1;
        // The person sees it in the colour of a proposal before it is drawn: about a second is followed best.
        while self.pace.together() && asked <= SEEN && self.page.rest(asked) {
            asked += 1;
        }
        let mut made = self.ask(&question)?;
        while made["waiting"] == true {
            if !self.page.rest(asked) {
                let why = "the person has not answered yet, and still sees the proposal: make the same call again to go on waiting";
                return Err(refuse("not_answered", why));
            }
            asked += 1;
            made = self.ask(&question)?;
        }
        let made = made["revision"].as_u64().ok_or_else(|| garbled("revision"))?;
        // Read it back at once, while it holds nothing but this commit. Failing that, the next read tells it all.
        let before = self.copy.book().clone();
        if let Ok(now) = self.read()
            && now.revision == made
        {
            self.told.committed(&now, before, self.copy.book());
        }
        Ok(made)
    }

    fn effects(&mut self, asked: &str) -> Map<String, Value> {
        self.told.effects(asked)
    }
}

/// An answer of the page without its book, and that as the text it is.
fn apart(answer: &str) -> serde_json::Result<(Value, Option<String>)> {
    let mut parts: BTreeMap<String, &RawValue> = serde_json::from_str(answer)?;
    let book = parts.remove("book").map(|book| book.get().to_owned()).filter(|book| book != "null");
    let rest = parts.into_iter().map(|(key, part)| Ok((key, serde_json::from_str(part.get())?)));
    Ok((Value::Object(rest.collect::<serde_json::Result<_>>()?), book))
}

fn garbled(what: &str) -> Refusal {
    refuse("bad_answer", format!("the page's answer does not read: {what}"))
}
