//! What the person and a program beside the hand write to each other in the AI window. Each answer to the program carries
//! the person's words that it has not said it heard ([`Pad::answer`](super::Pad::answer)): so a word whose answer was
//! lost on the way is given again, and none is given twice.

use super::Pad;
use super::hints::Worn;
use ludwig_book::json::{Error, Fields, FromJson, Out, ToJson, Value, names};

/// How many lines the window is told of. One that the program has not heard yet is kept beyond that.
const LISTED: usize = 20;
/// The longest line, in characters: what the window's field takes.
const LONGEST: usize = 4000;
/// The most answers to press, and the longest, in characters.
const CHOICES: usize = 4;
const CHOICE: usize = 90;
/// The longest name of a program, in characters.
const NAME: usize = 40;

/// Whose line it is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Voice {
    Person,
    Program,
}

names!(Voice { Person: "person", Program: "program" });

/// One line between them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Word {
    /// Counts up over the visit.
    pub n: u64,
    pub voice: Voice,
    pub text: String,
    /// The program said that it has heard it.
    pub read: bool,
}

impl ToJson for Word {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("n", &self.n)
            .field("who", &self.voice)
            .field("text", &self.text)
            .field_if(self.read, "read", &true);
    }
}

/// The program that reads what the person writes.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Reader {
    /// As it calls itself.
    pub name: String,
    /// It waits for a word now; else it hears one with the answer to its next question.
    pub waits: bool,
    /// What it did last, and the how manieth of its signs that is: the page keeps the clock.
    pub did: Option<(Did, u64)>,
}

/// What a question of a program is to the person beside it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Did {
    Looked,
    Proposed,
    Showed,
    /// It has a step ready, and waits until the person's hand is free.
    Held,
}

names!(Did { Looked: "looked", Proposed: "proposed", Showed: "showed", Held: "held" });

impl Did {
    /// `None` for what comes with another question, and for what it asks over and over while it waits: [`Pad::program_held`].
    fn of(asked: &str) -> Option<Self> {
        Some(match asked {
            "read" => Did::Looked,
            "propose" => Did::Proposed,
            "look" => Did::Showed,
            _ => return None,
        })
    }
}

impl ToJson for Reader {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("name", &self.name).field("waits", &self.waits);
        if let Some((did, n)) = &self.did {
            o.field("did", did).field("n", n);
        }
    }
}

/// How far a program has heard: the visit to the page and the last line of it. It is given this with the words, and says it
/// with its next question.
pub(super) struct Heard {
    visit: String,
    to: u64,
}

impl FromJson for Heard {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { visit: f.req("visit")?, to: f.req("to")? })
    }
}

impl ToJson for Heard {
    fn write(&self, out: &mut Out) {
        out.obj().field("visit", &self.visit).field("to", &self.to);
    }
}

/// What a program says of itself with a question.
pub(super) struct Asker {
    name: String,
    heard: Option<Heard>,
}

impl FromJson for Asker {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { name: f.req("name")?, heard: f.opt("heard")? })
    }
}

/// The person's words that a program has not heard, and how far it has heard with them.
pub(super) struct Words {
    heard: Heard,
    said: Vec<String>,
}

impl ToJson for Words {
    fn write(&self, out: &mut Out) {
        out.obj().field("heard", &self.heard).field("said", &self.said);
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Exchange {
    words: Vec<Word>,
    pub(super) last: u64,
    program: Option<Reader>,
    /// Answers to its last line that the person can press. One they press is their own line, so it is `Tell` like any other.
    pub(super) choices: Vec<String>,
    /// The views of 3D that the person had before them at the program's last step.
    pub(super) in_sight: Vec<Worn>,
    /// Its last question was to commit: it reads next what came of it.
    commits: bool,
}

impl Exchange {
    pub(super) fn add(&mut self, voice: Voice, text: &str) -> bool {
        let text: String = text.trim().chars().take(LONGEST).collect();
        // A program that lost the answer to what it said says it again.
        let twice = |w: &Word| voice == Voice::Program && w.voice == voice && w.text == text;
        if text.is_empty() || self.words.last().is_some_and(twice) {
            return false;
        }
        self.last += 1;
        self.choices.clear(); // they were to the line before
        self.words.push(Word { n: self.last, voice, text, read: false });
        self.trim();
        true
    }

    /// The oldest lines go, but for those the program has still to hear.
    fn trim(&mut self) {
        let mut over = self.words.len().saturating_sub(LISTED);
        self.words.retain(|w| {
            let goes = over > 0 && (w.read || w.voice == Voice::Program);
            over -= usize::from(goes);
            !goes
        });
    }

    /// Whether the program has read the person's line `n`.
    pub(super) fn was_read(&self, n: u64) -> bool {
        self.words.iter().find(|w| w.n == n).is_none_or(|w| w.read)
    }

    /// The program has heard all up to the line `to`. False when that was known.
    fn hears(&mut self, to: u64) -> bool {
        let mut news = false;
        for w in self.words.iter_mut().filter(|w| w.voice == Voice::Person && w.n <= to && !w.read) {
            (w.read, news) = (true, true);
        }
        if news {
            self.trim();
        }
        news
    }
}

impl Pad {
    /// The lines between the two, and who reads the person's.
    pub(super) fn exchanged(&self) -> (Option<Reader>, Vec<Word>) {
        (self.exchange.program.clone(), self.exchange.words.clone())
    }

    /// The person writes to the program.
    pub(super) fn write_to_program(&mut self, words: &str) {
        self.changed.chrome |= self.exchange.add(Voice::Person, words);
    }

    /// A program asks something: it is the one that reads, and here is what it has not heard, if there is any.
    pub(super) fn words_for(&mut self, asker: &Asker) -> Option<Words> {
        let visit = format!("{:x}-{:x}", self.session_seed, self.epoch_ms.to_bits());
        let name: String = asker.name.trim().chars().filter(|c| !c.is_control()).take(NAME).collect();
        if self.exchange.program.as_ref().is_none_or(|p| p.name != name) {
            self.exchange.program = Some(Reader { name, ..Reader::default() });
            self.planned = None; // it was another's
            self.exchange.choices.clear();
            self.changed.chrome = true;
        }
        if let Some(heard) = asker.heard.as_ref().filter(|h| h.visit == visit) {
            self.changed.chrome |= self.exchange.hears(heard.to);
        }
        let left = self.exchange.words.iter().filter(|w| w.voice == Voice::Person && !w.read);
        let said: Vec<String> = left.map(|w| w.text.clone()).collect();
        let heard = Heard { visit, to: self.exchange.last };
        (!said.is_empty()).then_some(Words { heard, said })
    }

    /// A sign of the program: it waits no more, and the line that says what goes on has it. The look right after a commit is the step's own,
    /// read back.
    pub(super) fn program_did(&mut self, asked: &str) {
        if asked != "talk" {
            self.program_waits(false);
        }
        let back = std::mem::replace(&mut self.exchange.commits, asked == "commit") && asked == "read";
        let Some((program, did)) = self.exchange.program.as_mut().zip(Did::of(asked).filter(|_| !back)) else { return };
        program.did = Some((did, program.did.map_or(1, |(_, n)| n + 1)));
        self.changed.chrome |= self.ai.open;
    }

    /// The program has a step ready and waits for the person's hand: one sign, however often it asks.
    pub(super) fn program_held(&mut self) {
        if let Some(program) = self.exchange.program.as_mut().filter(|p| p.did.is_none_or(|(did, _)| did != Did::Held))
        {
            program.did = Some((Did::Held, program.did.map_or(1, |(_, n)| n + 1)));
            self.changed.chrome = true;
        }
    }

    /// The program says something to the person.
    pub(super) fn program_says(&mut self, text: &str) {
        if self.exchange.add(Voice::Program, text) {
            self.changed.chrome = true;
            self.comes_to_person();
        }
    }

    /// The program gives answers to what it said last; to a line of the person's there are none.
    pub(super) fn program_offers(&mut self, choices: &[String]) {
        if self.exchange.words.last().is_none_or(|w| w.voice == Voice::Person) {
            return;
        }
        let mut all: Vec<String> = Vec::new();
        for choice in choices.iter().map(|c| c.trim().chars().take(CHOICE).collect::<String>()) {
            if !choice.is_empty() && !all.contains(&choice) && all.len() < CHOICES {
                all.push(choice);
            }
        }
        if !all.is_empty() && all != self.exchange.choices {
            self.exchange.choices = all;
            self.changed.chrome = true;
            self.comes_to_person();
        }
    }

    /// The program waits for a word of the person, or goes on with its work.
    pub(super) fn program_waits(&mut self, waits: bool) {
        if let Some(program) = self.exchange.program.as_mut().filter(|p| p.waits != waits) {
            program.waits = waits;
            self.changed.chrome = true;
        }
    }
}
