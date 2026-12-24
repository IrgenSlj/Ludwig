//! The command line (V150): a word typed runs the table's command of that name, short name or id, as its key does. It
//! says back what it did, or what is near a word it does not know. While it is open the keys that type a character
//! rest, as they are letters for the line; the chords, such as undo, work on (`Pad::keys`).

use super::places::FORMS;
use super::{Pad, PadError};
use crate::tool::talk::plain;
use ludwig_book::json::{Error, Fields, FromJson, Out, ToJson, Value};
use ludwig_ops::modes::Mode;
use ludwig_ops::table::pad as p;
use ludwig_ops::{CommandSpec, REST};

/// How many lines it keeps to read back.
const KEPT: usize = 50;
/// How many near names a wrong word is answered with.
const NEAR: usize = 3;

/// What is kept of it between visits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LineKept {
    pub open: bool,
    /// Whether Sketch and Art have it too: they are drawn in by hand, on small screens.
    pub everywhere: bool,
}

impl ToJson for LineKept {
    fn write(&self, out: &mut Out) {
        out.obj().field("open", &self.open).field("everywhere", &self.everywhere);
    }
}

impl FromJson for LineKept {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { open: f.or("open", false)?, everywhere: f.or("everywhere", false)? })
    }
}

/// One line of it: what was typed, or the answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spoken {
    pub typed: bool,
    pub text: String,
}

impl ToJson for Spoken {
    fn write(&self, out: &mut Out) {
        out.obj().field("typed", &self.typed).field("text", &self.text);
    }
}

/// The line as it stands; the client draws it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineView {
    pub open: bool,
    /// The command in hand, by name; none at rest.
    pub command: Option<&'static str>,
    /// The number it asks for, by name.
    pub asks: Option<&'static str>,
    /// What can be typed now, for the empty line to say.
    pub takes: String,
    /// The latest lines, the oldest first.
    pub said: Vec<Spoken>,
    /// A command only the client can run, by id: saving, or 3D's own zoom. Its number grows, so each is run once.
    pub ask: Option<(u32, &'static str)>,
}

impl ToJson for LineView {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("open", &self.open)
            .field("command", &self.command)
            .field("takes", &self.takes)
            .field("said", &self.said);
        o.field_if(self.asks.is_some(), "asks", &self.asks);
        if let Some((seq, id)) = &self.ask {
            o.field("ask", id).field("asked", seq);
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct Line {
    pub kept: LineKept,
    /// The number of the tool in hand it asks for, by name.
    pub asks: Option<&'static str>,
    /// What the chrome last said can be typed.
    pub takes: String,
    said: Vec<Spoken>,
    ask: Option<(u32, &'static str)>,
}

impl Line {
    fn say(&mut self, typed: bool, text: impl Into<String>) {
        if self.said.len() == KEPT {
            self.said.remove(0);
        }
        self.said.push(Spoken { typed, text: text.into() });
    }

    /// What was typed, and what it is answered with where there is something to say.
    fn answer(&mut self, text: &str, answer: String) {
        for (typed, text) in [(true, text), (false, &answer)] {
            if !text.is_empty() {
                self.say(typed, text);
            }
        }
    }
}

/// A command by one of its names: the id it runs by, the name shown and its row.
#[derive(Clone, Copy)]
struct Named {
    id: &'static str,
    name: &'static str,
    row: &'static CommandSpec,
}

impl Named {
    fn is(&self, word: &str) -> bool {
        [self.row.alias, self.id, self.name].iter().any(|n| !n.is_empty() && plain(n) == word)
    }

    /// How far a wrong word is from it: 0 where a name begins with it, else how many letters differ; `None` for far.
    fn off(&self, word: &str) -> Option<usize> {
        let name = plain(self.name);
        if word.chars().count() > 1 && name.starts_with(word) {
            return Some(0);
        }
        let off = differ(word, &name);
        (off <= 2 && off * 2 < word.chars().count()).then_some(off)
    }
}

/// The letters to add, drop, change or swap with the next to make `a` into `b`.
fn differ(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut rows = vec![vec![0; b.len() + 1]; a.len() + 1];
    for i in 0..=a.len() {
        for j in 0..=b.len() {
            rows[i][j] = if i == 0 || j == 0 {
                i + j
            } else {
                let same = rows[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]);
                let least = same.min(rows[i - 1][j] + 1).min(rows[i][j - 1] + 1);
                let swapped = i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1];
                if swapped { least.min(rows[i - 2][j - 2] + 1) } else { least }
            };
        }
    }
    rows[a.len()][b.len()]
}

impl Pad {
    /// Whether the mode has the line at all.
    fn has_line(&self) -> bool {
        self.line.kept.everywhere || !matches!(self.mode, Mode::Sketch | Mode::Art)
    }

    /// Whether letters go to it now.
    pub(super) fn line_open(&self) -> bool {
        self.line.kept.open && self.has_line() && !self.presenting
    }

    pub(super) fn line_view(&self) -> Option<LineView> {
        self.has_line().then(|| LineView {
            open: self.line.kept.open,
            command: (self.life.current() != REST).then(|| self.current().name),
            asks: self.line.asks,
            takes: self.takes(&self.talk()),
            said: self.line.said.clone(),
            ask: self.line.ask,
        })
    }

    pub(super) fn set_line(&mut self, open: Option<bool>, everywhere: Option<bool>) {
        let kept = &mut self.line.kept;
        kept.open = open.unwrap_or(kept.open);
        kept.everywhere = everywhere.unwrap_or(kept.everywhere);
        self.changed.chrome = true;
    }

    /// The commands of a mode that can be typed: first the rows, then what a key offers of one in variants.
    fn typeable(&self, mode: Mode) -> Vec<Named> {
        let here = mode == self.mode;
        // A digit alone says which opacity, so that row has nothing to run by name.
        let runs = |c: &CommandSpec| {
            *c != p::OPACITY && self.seen(c) && if here { self.runs(c) } else { mode.profile().runs(c) }
        };
        let rows = super::life::hosted(&self.catalogue).map(|c| Named { id: c.id, name: c.name, row: c });
        let entries = self.catalogue.of(mode).map(|e| Named { id: e.id, name: e.name, row: e.cmd });
        rows.chain(entries).filter(|n| runs(n.row)).collect()
    }

    /// Enter in the line, or the space bar: runs what was typed. With nothing typed it does as a right click: it
    /// finishes the command and leaves it, and at rest it starts the last one again.
    pub(super) fn typed(&mut self, text: &str) -> Result<(), PadError> {
        self.changed.chrome = true;
        let text = text.trim();
        if let Some(answer) = self.rest_of_place(text) {
            self.line.answer(text, answer);
            return Ok(());
        }
        if text.is_empty() {
            // Asked for a number, it keeps the one there is.
            if let Some(name) = self.line.asks.take() {
                let kept = self.talk().settings.iter().position(|s| s.name == name);
                let kept = kept.map_or(String::new(), |i| self.set_to(i));
                self.line.say(false, kept);
                return Ok(());
            }
            let rested = self.life.current() == REST;
            self.aside();
            if rested && self.life.current() != REST {
                self.line.say(false, self.current().name);
            }
            return Ok(());
        }
        // What the tool in hand knows comes before a command of the same name.
        if let Some(answer) = self.answered(text).or_else(|| self.placed(text)) {
            self.line.answer(text, answer);
            return Ok(());
        }
        self.line.say(true, text);
        self.line.asks = None;
        let word = plain(text);
        let found = self.typeable(self.mode).into_iter().find(|n| n.is(&word));
        let Some(Named { id, name, row }) = found else {
            let answer = self.unknown(text, &word);
            self.line.say(false, answer);
            return Ok(());
        };
        // Its files are the client's, and so is the zoom of a mode that shows no drawing.
        if super::life::is_clients(row) || !self.profile().on_drawing() && super::life::is_instant(row) {
            let seq = self.line.ask.map_or(1, |(n, _)| n.wrapping_add(1));
            self.line.ask = Some((seq, id));
            self.line.say(false, name);
            return Ok(());
        }
        let before = self.last_notice();
        self.run_id(id, "")?;
        let done = self.done(name, before);
        self.line.say(false, done);
        Ok(())
    }

    /// The number of the last notice.
    pub(super) fn last_notice(&self) -> Option<u32> {
        self.notice.as_ref().map(|n| n.seq)
    }

    /// What was done, by its name, with why it was not where a notice has said so since.
    pub(super) fn done(&self, name: &str, before: Option<u32>) -> String {
        match self.notice.as_ref().filter(|n| Some(n.seq) != before) {
            Some(n) => format!("{name}: {}", n.text),
            None => name.to_owned(),
        }
    }

    /// The answer to a word that is no command here.
    fn unknown(&self, text: &str, word: &str) -> String {
        if matches!(text.as_bytes(), [b'0'..=b'9' | b'@' | b'.' | b'-' | b'+', ..]) {
            return FORMS.into();
        }
        let elsewhere = self.program.modes.iter().filter(|&&m| m != self.mode && m.profile().awake);
        for &mode in elsewhere {
            if let Some(n) = self.typeable(mode).iter().find(|n| n.is(word)) {
                return format!("{} works in {}.", n.name, self.program.word(mode));
            }
        }
        let mut near: Vec<(usize, Named)> = Vec::new();
        for n in self.typeable(self.mode) {
            if let Some(off) = n.off(word)
                && !near.iter().any(|(_, o)| o.name == n.name)
            {
                near.push((off, n));
            }
        }
        ludwig_math::sorted::sort_by(&mut near, |(a, _), (b, _)| a.cmp(b));
        let names: Vec<String> = near
            .iter()
            .take(NEAR)
            .map(|(_, n)| {
                let short = if n.id == n.row.id { n.row.alias } else { "" };
                if short.is_empty() { n.name.to_owned() } else { format!("{} ({short})", n.name) }
            })
            .collect();
        match names.is_empty() {
            true => format!("No command “{text}”."),
            false => format!("No command “{text}”. Near: {}.", names.join(", ")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_swap_of_two_letters_is_one_slip() {
        assert_eq!((differ("circel", "circle"), differ("lne", "line"), differ("", "ab")), (1, 1, 2));
        assert_eq!(plain("Title block"), "titleblock");
    }
}
