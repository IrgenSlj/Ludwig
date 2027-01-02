//! What an open pad answers a program that works beside the hand (N3.7).
//!
//! The person draws here, so every change is made here: a program on the computer asks, and keeps at most a copy of the
//! book to read from. One question, one answer, each a JSON object:
//!
//! | Question | Answer |
//! |---|---|
//! | `{"ask":"read","known":{"session","revision"} or null,"on":SHEET or null,"person":true or left out}` | `AT`, and `"book"` when it is not the one known |
//! | `{"ask":"hand","step":N or left out}` | `{"waiting"}`: true where the person works together with the program and is in the middle of something: its next step waits. Else, with `"plan"`, why it may not draw step N of its plan: `"none"`, `"waits"` for Start, `"person"`, `"nobody"`, `"unknown"` ([`plan`](super::plan)) |
//! | `{"ask":"propose","at":AT,"request":{"id","args","checks"}}` | `{"record","summary"}`, with `"waits":true` where its commit will wait for the person |
//! | `{"ask":"commit","at":AT,"proposal":ID,"person":true or left out}` | `{"revision"}`; `{"waiting":true}` until the person says yes, where it waits for that ([`Ask`](super::agent::Ask)) |
//! | `{"ask":"receipt","proposal":ID}` | `{"revision"}`, null when this session never committed it |
//! | `{"ask":"views","shape":SHAPE or null,"show":[SHEET or a view's name] or null}` | the page's own, which knows what lies where (`windows.js`): `{"shape","show"}` as in sight, and a `"note"` |
//! | `{"ask":"settings","id":ID or null,"to":TEXT or null,"reset":true or left out}` | `{"settings":[ROW]}`, all of them or the one named, as it stands once it was set ([`Row`](super::cockpit::Row)) |
//! | `{"ask":"talk","say":TEXT or null,"steps":[TEXT] or left out,"waits":true or left out}` | `{"waiting"}`: true where the program waits for the person's word and has none yet |
//! | `{"ask":"look","space":whether 3D is in hand, or null,"sheet":SHEET or null}` | what the page asks before it lays those views out: `{"set":true}`, or `{"waiting":true}` while the person is in the middle of a command |
//!
//! Another program names itself with each question, `"program":{"name","heard":HEARD or null}`. What the person wrote to it since comes with the answer, whatever was
//! asked: `"words":{"heard":HEARD,"said":[TEXT]}`, which it sends back as what it has heard ([`Exchange`](super::exchange)).
//!
//! A read tells the person's `"hand"` too: `{"items":[ID],"count","solid":{"part","place"},"solids":[the same],"holds":COMMAND}`, what they have selected, the solid
//! picked last in 3D, all of them where they are several, and the command in their hand, each left out where there is none. Where the person wants to
//! work together with the program it has `"pace":"together"` ([`Pace`]).
//!
//! `AT` is where the book was read: `"session"`, `"revision"`, `"sheet"`, which is the program's to choose. A question that cannot be met is answered
//! `{"refused":{"code","message"}}`. `on` is the sheet the program works on, if it chose one: the window says so, and goes there where the
//! person asked to go along ([`Along`](super::agent::Along)); `AT` says which sheet is open. The person may answer a proposal in the page before the program asks to commit it:
//! a yes is then found as done, and a no is refused as `declined` with their words. A lost answer to a commit is
//! asked for again as a receipt, so nothing is made twice.

use super::agent::Pace;
use super::exchange::{Asker, Words};
use super::gather::Solid;
use super::record::InShort;
use super::{Effects, Pad, PadError, ProposalRefusal, Steps};
use ludwig_book::json::{self, Error, Fields, FromJson, Out, ToJson, Value};
use ludwig_book::model::ItemId;

/// The book a program has a copy of.
struct Known {
    session: String,
    revision: u64,
}

impl FromJson for Known {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Known { session: f.req("session")?, revision: f.req("revision")? })
    }
}

/// Where a program read the book.
struct At {
    book: Known,
    sheet: String,
}

impl FromJson for At {
    fn read(v: &Value) -> Result<Self, Error> {
        Ok(At { book: Known::read(v)?, sheet: Fields::of(v)?.req("sheet")? })
    }
}

/// An answer: an object of these fields, in this order.
struct Answer<'a>(&'a [(&'a str, &'a dyn ToJson)]);

impl ToJson for Answer<'_> {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        for (key, v) in self.0 {
            o.field(key, *v);
        }
    }
}

/// The most items told of a selection.
const TOLD: usize = 24;

/// What the person has selected and in hand: what they mean by "this".
struct Hand<'a> {
    items: Vec<ItemId>,
    solids: Vec<Solid>,
    holds: &'a str,
}

impl<'a> Hand<'a> {
    fn of(pad: &'a Pad) -> Self {
        Self { items: pad.tool.selection(), solids: pad.lit(), holds: pad.entry.cmd.id }
    }
}

impl ToJson for Hand<'_> {
    fn write(&self, out: &mut Out) {
        let ids: Vec<&str> = self.items.iter().take(TOLD).map(|id| id.0.as_str()).collect();
        let mut o = out.obj();
        o.field_if(!ids.is_empty(), "items", &ids).field_if(self.items.len() > TOLD, "count", &self.items.len());
        if let Some(last) = self.solids.last() {
            o.field("solid", &Answer(&[("part", &last.part.0), ("place", &last.place.unwrap_or(0))]));
        }
        let told = &self.solids[..self.solids.len().min(TOLD)];
        o.field_if(told.len() > 1, "solids", &told);
        o.field_if(self.holds != "select", "holds", &self.holds);
    }
}

/// An answer with what the program has not heard yet.
fn with(words: Option<&Words>, fields: &[(&str, &dyn ToJson)]) -> String {
    let mut fields = fields.to_vec();
    if let Some(words) = &words {
        fields.push(("words", words));
    }
    json::to_string(&Answer(&fields))
}

impl Pad {
    /// Answers one question, and says what to refresh: only a commit changes the book.
    pub fn answer(&mut self, question: &str) -> (String, Effects) {
        self.ask(question).unwrap_or_else(|e| {
            let refused = Answer(&[("code", &e.code()), ("message", &e.to_string())]);
            (json::to_string(&Answer(&[("refused", &refused)])), Effects::default())
        })
    }

    fn ask(&mut self, question: &str) -> Result<(String, Effects), PadError> {
        let bad = |e: Error| PadError::Question(e.to_string());
        let question = json::parse(question).map_err(bad)?;
        let f = Fields::of(&question).map_err(bad)?;
        let text = |key| f.req::<String>(key).map_err(bad);
        let at = || f.req::<At>("at").map_err(bad);
        let mut effects = Effects::default();
        let asker: Option<Asker> = f.opt("program").map_err(bad)?;
        let words = asker.and_then(|asker| self.words_for(&asker));
        let answer = |fields: &[(&str, &dyn ToJson)]| with(words.as_ref(), fields);
        let asked = text("ask")?;
        self.program_did(&asked);
        let said = match asked.as_str() {
            "read" => return self.read(&f, words.as_ref()).map_err(bad),
            "hand" => {
                let waiting = self.holds_back();
                let step = f.opt("step").map_err(bad)?;
                let plan = if waiting || self.pace() == Pace::Fast { None } else { self.plan_holds(step) };
                if waiting {
                    self.program_held();
                }
                effects = self.finish_call();
                let mut said: Vec<(&str, &dyn ToJson)> = vec![("waiting", &waiting)];
                if plan.is_some() {
                    said.push(("plan", &plan));
                }
                answer(&said)
            }
            "propose" => {
                let at = at()?;
                self.still(&at)?;
                self.exchange.in_sight = f.or("in_sight", Vec::new()).map_err(bad)?;
                let (summary, waits) = self.listed(&f.req("request").map_err(bad)?, &at.sheet)?;
                let record = InShort(self.proposal.as_ref().expect("the call just answered"));
                let mut said: Vec<(&str, &dyn ToJson)> = vec![("record", &record), ("summary", &summary)];
                if waits {
                    said.push(("waits", &true));
                }
                let said = answer(&said);
                effects = self.finish_call();
                said
            }
            "commit" => {
                let at = at()?;
                self.ours(&at)?;
                let id = text("proposal")?;
                self.hosted(f.or("person", false).map_err(bad)?);
                if self.asks(&id) {
                    if let Some(done) = self.receipt(&id) {
                        return Ok((answer(&[("revision", &done)]), effects));
                    }
                    if let Some(words) = self.declined(&id) {
                        return Err(PadError::Declined(words.to_owned()));
                    }
                    if self.waits(&id) {
                        return Ok((answer(&[("waiting", &true)]), effects));
                    }
                }
                self.still(&at)?;
                effects = self.commit_proposal(at.book.revision, &id)?;
                answer(&[("revision", &self.revision)])
            }
            "look" => {
                let sheet = f.opt::<String>("sheet").map_err(bad)?;
                let set = self.show_views(f.opt("space").map_err(bad)?, sheet.as_deref())?;
                effects = self.finish_call();
                answer(&[(if set { "set" } else { "waiting" }, &true)])
            }
            "talk" => {
                let waits = f.or("waits", false).map_err(bad)? && words.is_none();
                if let Some(say) = f.opt::<String>("say").map_err(bad)? {
                    self.program_says(&say);
                }
                self.program_offers(&f.or("choices", Vec::new()).map_err(bad)?);
                self.program_plans(f.or("steps", Vec::new()).map_err(bad)?);
                self.program_waits(waits);
                effects = self.finish_call();
                answer(&[("waiting", &waits)])
            }
            "settings" => {
                let part = |key| f.opt::<String>(key).map_err(bad);
                let reset = f.or("reset", false).map_err(bad)?;
                let rows = self.settings_for(part("id")?.as_deref(), part("to")?.as_deref(), reset)?;
                effects = self.finish_call();
                answer(&[("settings", &rows)])
            }
            "receipt" => answer(&[("revision", &self.receipt_in(f.opt("session").map_err(bad)?, &text("proposal")?)?)]),
            _ => return Err(PadError::Question("an unknown question".into())),
        };
        Ok((said, effects))
    }

    /// Where the book stands, what the person has in hand, and the book where the program's copy is another.
    fn read(&mut self, f: &Fields, words: Option<&Words>) -> Result<(String, Effects), Error> {
        let known: Option<Known> = f.opt("known")?;
        self.hosted(f.or("person", false)?);
        self.works_on(f.opt::<String>("on")?.as_deref());
        self.read_whole(true);
        let effects = self.finish_call();
        let (session, hand, pace) = (self.session(), Hand::of(self), self.pace());
        let mut said: Vec<(&str, &dyn ToJson)> =
            vec![("session", &session), ("revision", &self.revision), ("sheet", &self.sheet.0), ("hand", &hand)];
        if pace != Pace::Fast {
            said.push(("pace", &pace));
        }
        if known.is_none_or(|k| k.session != session || k.revision != self.revision) {
            said.push(("book", &self.book));
        }
        Ok((with(words, &said), effects))
    }

    /// The receipt of a proposal for a program that asks after a silence and knows the session it spoke to, which may be gone.
    fn receipt_in(&self, session: Option<String>, id: &str) -> Result<Option<u64>, PadError> {
        let made = self.receipt(id);
        if made.is_none() && session.is_some_and(|theirs| theirs != self.session()) {
            return Err(PadError::Proposal(ProposalRefusal::OtherSession));
        }
        Ok(made)
    }

    /// A program's steps tried on a sheet and listed in the window: what they do in words, and whether a commit will wait.
    fn listed(&mut self, request: &Steps, sheet: &str) -> Result<(String, bool), PadError> {
        self.works_on(Some(sheet));
        let row = request.rows(|id| id);
        let (p, asks) = self.propose_on(request, sheet)?;
        let (id, summary) = (p.id.clone(), p.summary(&row, sheet));
        self.list_proposal(request, sheet, asks);
        Ok((summary, self.asks(&id)))
    }

    /// Whether the book is as the program read it.
    fn still(&self, at: &At) -> Result<(), PadError> {
        self.ours(at)?;
        if at.book.revision == self.revision { Ok(()) } else { Err(PadError::Proposal(ProposalRefusal::Stale)) }
    }

    fn ours(&self, at: &At) -> Result<(), PadError> {
        let ours = at.book.session == self.session();
        if ours { Ok(()) } else { Err(PadError::Proposal(ProposalRefusal::OtherSession)) }
    }

    /// This session's name: another page has another, as has this one loaded again or with another book opened in it.
    pub(super) fn session(&self) -> String {
        format!("{:x}-{:x}", self.session_seed, self.epoch_ms.to_bits() + u64::from(self.opened))
    }
}
