//! A drawing made before one's eyes, one command at a time (PLAN FH6): chapters of calls, kept as a file.
//!
//! Each step goes the way of a program's call, so it is checked as one and one undo takes it back. The drawing is an
//! ordinary one throughout: whoever stops the play has what was made so far, and draws on.

use super::steps::{Step, filled, made};
use super::{Command, Effects, Pad, PadError, Request, Steps};
use ludwig_book::edit::{self, Edit, History};
use ludwig_book::json::{self, Error, Fields, FromJson, Out, ToJson, Value};
use ludwig_book::model::{Anchor, Book, SheetId, SheetKind};
use ludwig_book::placed::listed;

/// `{"project": "Steel house", "chapters": [{"title": "The steel", "steps": [{"id": "circle", "args": {...}, "sheet": "Column"}]}]}`. A step names
/// what an earlier one made as in a call of several rows, `"step:12.1"`, counted from the first step of all; `"sheet"` is
/// the name of the figure it draws on, and left out where that is the one of the step before.
struct Script {
    project: String,
    chapters: Vec<Chapter>,
}

struct Chapter {
    title: String,
    steps: Vec<Step>,
}

impl FromJson for Script {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { project: f.req("project")?, chapters: f.req("chapters")? })
    }
}

impl FromJson for Chapter {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { title: f.req("title")?, steps: f.req("steps")? })
    }
}

/// The rows whose work is only told.
const QUIET: [&str; 4] = ["describe", "level", "new_figure", "view"];

/// A script and how far it has been played.
pub struct Play {
    project: String,
    chapters: Vec<Chapter>,
    /// What each step made, by id.
    made: Vec<Vec<String>>,
}

/// The step just played.
#[derive(Clone, Debug, PartialEq)]
pub struct Played {
    /// Its chapter, counted from 1, and the title.
    pub chapter: usize,
    pub title: String,
    /// Its number, counted from 1, and how many there are.
    pub step: usize,
    pub of: usize,
    /// What it did, in words.
    pub said: String,
    /// Nothing of it shows on the drawing or in 3D, so nobody has to wait to see it.
    pub quiet: bool,
}

impl ToJson for Played {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("chapter", &self.chapter)
            .field("title", &self.title)
            .field("step", &self.step)
            .field("of", &self.of)
            .field("said", &self.said)
            .field("quiet", &self.quiet);
    }
}

impl Play {
    pub fn read(text: &str) -> Result<Self, Error> {
        let Script { project, chapters } = json::from_str(text)?;
        Ok(Self { project, chapters, made: Vec::new() })
    }

    /// How many steps there are.
    fn steps(&self) -> usize {
        self.chapters.iter().map(|c| c.steps.len()).sum()
    }

    /// The step to play now, with the number of its chapter.
    fn now(&self) -> Option<(usize, &Chapter, &Step)> {
        let mut before = 0;
        self.chapters.iter().enumerate().find_map(|(n, c)| {
            let step = c.steps.get(self.made.len() - before);
            before += c.steps.len();
            step.map(|step| (n + 1, c, step))
        })
    }
}

impl Pad {
    /// Opens the drawing that a script is played on, in this one's place: one empty page, `Sheet 1`, in every program.
    pub fn stage(&mut self, play: &Play) -> Result<Effects, PadError> {
        let mut book = Book::new(play.project.clone());
        let page = Edit::AddSheet {
            id: SheetId("sheet-1".into()),
            name: "Sheet 1".into(),
            kind: SheetKind::Paper,
            anchor: Anchor::PAGE,
        };
        edit::commit(&mut book, &mut History::default(), vec![page], self.stamp())
            .map_err(|e| PadError::Edit(e.to_string()))?;
        self.command(Command::Open { book: book.to_json() })
    }

    /// Plays the next step; `None` once all are played. One that fails stays the next.
    pub fn play(&mut self, play: &mut Play) -> Result<Option<(Effects, Played)>, PadError> {
        let of = play.steps();
        let Some((chapter, Chapter { title, .. }, step)) = play.now() else { return Ok(None) };
        if let Some(name) = &step.sheet {
            let sheet = self.book.sheets.iter().find(|s| listed(s) && s.head.name == *name);
            let sheet = sheet.ok_or_else(|| PadError::NoSheet(name.clone()))?.id();
            if sheet != self.sheet {
                self.command(Command::Select { sheet: sheet.0 })?;
            }
        }
        let args = filled(&step.args, &play.made).map_err(PadError::Call)?;
        let request = Request { id: step.id.clone(), args, checks: Vec::new(), layer: step.layer.clone() };
        let steps = Steps { look: step.look, ..Steps::from(request) };
        let sheet = self.book.sheet(&self.sheet).map(|s| s.head.name.clone()).unwrap_or_default();
        self.propose_steps(&steps)?;
        let proposal = self.proposal.as_ref().expect("the call just answered");
        let (base, id) = (proposal.base, proposal.id.clone());
        let (said, things) = (proposal.summary(&steps.rows(|id| id), &sheet), made(&proposal.edits, &self.book));
        let quiet = QUIET.contains(&&*step.id);
        let played = Played { chapter, title: title.clone(), step: play.made.len() + 1, of, said, quiet };
        let effects = self.commit_proposal(base, &id)?;
        play.made.push(things);
        Ok(Some((effects, played)))
    }
}
