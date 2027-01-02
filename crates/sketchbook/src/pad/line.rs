//! The command line (V150): a word typed runs the table's command of that name, short name or id, as its key does. It
//! says back what it did, or what is near a word it does not know. While it is open the keys that type a character
//! rest, as they are letters for the line; the chords, such as undo, work on (`Pad::keys`).

use super::assist::is_assist;
use super::by_layer::is_by_layer;
use super::{Pad, PadError};
use crate::tool::Act;
use crate::tool::talk::{half, plain};
use ludwig_book::card::joined;
use ludwig_book::json::{Error, Fields, FromJson, Out, ToJson, Value};
use ludwig_book::measure::number;
use ludwig_ops::modes::{DELETES, Mode};
use ludwig_ops::table::{self, ludwig as l, pad as p, shared as s};
use ludwig_ops::{CommandSpec, Family, REST, Seen};
use std::borrow::Cow;
use std::iter;

/// How many of its latest lines the client is told each time; it keeps the long list itself.
const KEPT: usize = 50;
/// How many near names a wrong word is answered with.
const NEAR: usize = 3;
/// How Orbit's degrees are typed: to the right, then up.
const DEGREES: &str = "30, or 30,15 to rise too";
/// How many commands are offered while a word is typed.
const OFFERS: usize = 6;
/// How many of the commands typed last stand before the others that begin so.
const USED: usize = 8;
/// Among how many of the first words a command's name is looked for.
const LONGEST: usize = 5;

/// What is kept of it between visits.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LineKept {
    pub open: bool,
    /// Whether it is open in Sketch, which is drawn in by hand, often on a small screen: that is asked for there.
    pub sketch: bool,
    /// The commands typed last, by id, the newest first.
    pub used: Vec<String>,
}

impl ToJson for LineKept {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("open", &self.open).field("sketch", &self.sketch);
        o.field("used", &self.used);
    }
}

impl FromJson for LineKept {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { open: f.or("open", false)?, sketch: f.or("sketch", false)?, used: f.or("used", Vec::new())? })
    }
}

/// What a typed word came to: taken, with what it did, or refused, with why. Either may say nothing.
pub(super) type Told = Result<String, String>;

/// Whether a typed word was taken. One that was not stops those that follow it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Word {
    Taken,
    Refused,
    /// It means nothing here.
    Unknown,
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

/// A command that the letters typed so far may become.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    pub name: &'static str,
    /// Its short name; empty for none.
    pub short: &'static str,
    /// Whether Enter takes it as the letters stand: the first that begins with them.
    pub taken: bool,
}

impl ToJson for Offer {
    fn write(&self, out: &mut Out) {
        out.obj().field("name", &self.name).field("short", &self.short).field_if(self.taken, "taken", &true);
    }
}

/// The line as it stands; the client draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct LineView {
    pub open: bool,
    /// Whether a number or a place typed on the sheet opens it, for the command in hand.
    pub lends: bool,
    /// Alt and a drag turn a number of the command in hand.
    pub turns: bool,
    /// The command in hand, by name; none at rest.
    pub command: Option<&'static str>,
    /// The number it asks for, by name.
    pub asks: Option<Cow<'static, str>>,
    /// What can be typed now, for the empty line to say.
    pub takes: String,
    /// What Tab puts after a number typed now, for the second one: the angle of a length, or the other side of a box.
    pub tab: Option<char>,
    /// What the letters typed so far may become.
    pub offers: Vec<Offer>,
    /// Whether they are the first word or words of a longer name and no name themselves: a space goes on with it.
    pub goes_on: bool,
    /// The latest lines, the oldest first.
    pub said: Vec<Spoken>,
    /// How many lines there have been: the number of the last one.
    pub told: u32,
    /// What was typed and not understood: it stays in the field, to be put right.
    pub wrong: String,
    /// A command only the client can run, by id: saving, or 3D's own zoom. Its number grows, so each is run once.
    pub ask: Option<(u32, &'static str)>,
    /// The numbers typed after it.
    pub with: Vec<f64>,
}

impl ToJson for LineView {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("open", &self.open)
            .field("command", &self.command)
            .field("takes", &self.takes)
            .field("offers", &self.offers)
            .field("said", &self.said)
            .field("told", &self.told);
        o.field_if(self.lends, "lends", &true);
        o.field_if(self.turns, "turns", &true);
        o.field_if(self.goes_on, "goesOn", &true);
        if let Some(sign) = self.tab {
            o.field("tab", &sign.to_string());
        }
        o.field_if(self.asks.is_some(), "asks", &self.asks.as_deref());
        o.field_if(!self.wrong.is_empty(), "wrong", &self.wrong);
        if let Some((seq, id)) = &self.ask {
            o.field("ask", id).field("asked", seq);
            o.field_if(!self.with.is_empty(), "with", &self.with);
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct Line {
    pub kept: LineKept,
    /// The number of the tool in hand it asks for, by name.
    pub asks: Option<Cow<'static, str>>,
    /// The number of the tool in hand that was typed last, alone: the next one typed alone is the one after it.
    pub counted: Option<Cow<'static, str>>,
    /// The way of the command in hand that its typed name is known for ([`table::Known`]), while it waits for its things.
    pub way: Option<&'static str>,
    /// The letters typed so far.
    pub(super) typing: String,
    /// What was typed last and not understood.
    wrong: String,
    /// What the chrome last said can be typed.
    pub takes: String,
    said: Vec<Spoken>,
    told: u32,
    /// What a tool read by a press, to stand among the lines when the call ends.
    pub reads: Option<String>,
    /// The last command typed, where it was done at once: an empty line does it again, until a tool is taken.
    pub at_once: Option<Named>,
    ask: Option<(u32, &'static str)>,
    with: Vec<f64>,
    /// Orbit was typed, and waits for its degrees.
    turning: bool,
    /// A number typed on the sheet opened it for the command in hand: it is shown until that one is left.
    pub lent: bool,
}

impl Line {
    /// Has the page run a command that only it can.
    pub(super) fn ask_page(&mut self, id: &'static str, with: Vec<f64>) {
        self.ask = Some((self.ask.map_or(1, |(n, _)| n.wrapping_add(1)), id));
        self.with = with;
    }

    /// It was typed: the next time it is offered before others that begin so.
    fn learn(&mut self, id: &str) {
        let used = &mut self.kept.used;
        used.retain(|was| was != id);
        used.insert(0, id.to_owned());
        used.truncate(USED);
    }

    pub(super) fn say(&mut self, typed: bool, text: impl Into<String>) {
        if self.said.len() == KEPT {
            self.said.remove(0);
        }
        self.said.push(Spoken { typed, text: text.into() });
        self.told = self.told.wrapping_add(1);
    }

    /// What was read on the sheet stays here as well, where its sign there goes (S6); once, if it was typed for.
    pub(super) fn read(&mut self) {
        if let Some(text) = self.reads.take()
            && self.said.last().is_none_or(|last| last.typed || !last.text.ends_with(&*text))
        {
            self.say(false, text);
        }
    }

    /// The last answer begins with the command's short name too: it was typed by another word.
    fn teach(&mut self, named: &Named) {
        if let Some(last) = self.said.last_mut()
            && let Some(rest) = last.text.strip_prefix(named.name)
        {
            last.text = named.both() + rest;
        }
    }

    /// What was typed, and what it is answered with where there is something to say.
    fn answer(&mut self, text: &str, told: Told) -> Word {
        if !text.is_empty() {
            self.say(true, text);
        }
        self.told(told)
    }

    /// The answer alone.
    fn told(&mut self, told: Told) -> Word {
        let (word, said) = match told {
            Ok(said) => (Word::Taken, said),
            Err(why) => (Word::Refused, why),
        };
        if !said.is_empty() {
            self.say(false, said);
        }
        word
    }
}

/// A command by one of its names: the id it runs by, the name shown and its row.
#[derive(Clone, Copy, Debug)]
pub(super) struct Named {
    id: &'static str,
    pub(super) name: &'static str,
    row: &'static CommandSpec,
}

/// Those of `here` that have the word among their other names. A number is no name.
fn known_as(word: &str, here: &[Named]) -> Vec<Named> {
    if word.is_empty() || Pad::is_place(word) && table::known(word).is_none() {
        return Vec::new();
    }
    let rows: Vec<_> = here.iter().map(|n| n.row).collect();
    table::known_as(word, &rows).iter().filter_map(|row| here.iter().find(|n| n.row == *row)).copied().collect()
}

/// The command that has the word for its own name: its id, its short name or its name.
fn named(word: &str, here: &[Named]) -> Option<Named> {
    here.iter().find(|n| n.is(word)).copied()
}

/// The command that the word, typed whole, means here: the one of that name, else the only one that has it among its others. It
/// means none where a longer name begins with it, `title` of Title block, though Text has it for another name.
fn whole(word: &str, here: &[Named]) -> Option<Named> {
    let own = named(word, here);
    if own.is_some() || table::known(word).is_none() && here.iter().any(|n| n.half(word)) {
        return own;
    }
    let known = known_as(word, here);
    if let [one] = known[..] {
        return Some(one);
    }
    // Delete and Delete solid answer to the same words, and Delete takes whatever is chosen.
    let deletes = known.iter().all(Named::takes_away);
    known.into_iter().find(|n| deletes && *n.row == s::DELETE)
}

impl Named {
    fn is(&self, word: &str) -> bool {
        [self.row.alias, self.id, self.name].iter().any(|n| !n.is_empty() && plain(n) == word)
    }

    /// Whether it deletes what is chosen: never what a few letters may become, only a name typed whole.
    fn takes_away(&self) -> bool {
        DELETES.contains(&self.row)
    }

    /// Whether the word is the first word or words of its name, and not all of it.
    fn half(&self, word: &str) -> bool {
        half(self.name, word)
    }

    /// Its name, and its short name after it.
    fn both(&self) -> String {
        let short = self.short();
        if short.is_empty() { self.name.to_owned() } else { format!("{} ({short})", self.name) }
    }

    fn begins(&self, word: &str) -> bool {
        self.left(word).is_some()
    }

    /// How many letters are left to type of the name that begins with these, the fewest of its names.
    fn left(&self, word: &str) -> Option<usize> {
        let names = [self.row.alias, self.id, self.name].map(plain);
        names.iter().filter(|n| n.starts_with(word)).map(|n| n.len() - word.len()).min()
    }

    /// Its short name, where it is the row's own and no variant of it.
    fn short(&self) -> &'static str {
        if self.id == self.row.id { self.row.alias } else { "" }
    }

    /// How far a wrong word is from it: 0 where a name begins with it, else how many letters differ; `None` for far.
    fn off(&self, word: &str) -> Option<usize> {
        let name = plain(self.name);
        if word.chars().count() > 1 && name.starts_with(word) {
            return Some(0);
        }
        let off = table::differ(word, &name);
        (off <= 2 && off * 2 < word.chars().count()).then_some(off)
    }
}

impl Pad {
    /// Whether the mode has it open, or the command in hand for as long as it lasts.
    fn line_shown(&self) -> bool {
        let kept = if self.mode == Mode::Sketch { self.line.kept.sketch } else { self.line.kept.open };
        kept || self.line.lent
    }

    /// Whether a number or a place typed on the sheet is for the command in hand, which then has the line open: with the line
    /// shut a digit set the opacity, and Enter left the command without a word (2026-12-27). Sketch keeps its digits.
    pub(super) fn line_lends(&self) -> bool {
        let waits = self.mode != Mode::Sketch && self.life.current() != REST;
        waits && !self.line_open() && !self.presenting
    }

    /// Whether letters go to it now.
    pub(super) fn line_open(&self) -> bool {
        self.line_shown() && !self.presenting
    }

    pub(super) fn line_view(&self) -> LineView {
        let turning = self.line.turning && self.in_space;
        let talk = self.talk();
        LineView {
            open: self.line_shown(),
            lends: self.line_lends(),
            turns: self.has_numbers(),
            command: (self.life.current() != REST).then(|| self.current().name),
            asks: if turning { Some(l::ORBIT.name.into()) } else { self.line.asks.clone() },
            takes: if turning { DEGREES.into() } else { self.takes(&talk) },
            tab: self.goes_on(&talk),
            offers: self.offers(),
            goes_on: self.half_named(),
            said: self.line.said.clone(),
            told: self.line.told,
            wrong: self.line.wrong.clone(),
            ask: self.line.ask,
            with: self.line.with.clone(),
        }
    }

    /// The letters typed so far; Enter comes as [`Pad::typed`].
    pub(super) fn typing(&mut self, text: &str) {
        text.trim().clone_into(&mut self.line.typing);
        self.line.wrong.clear();
        self.changed.chrome = true;
    }

    /// The commands that the letters typed so far may become: the one of that name, those that begin so with the
    /// ones typed last before the others (V322), then those that everyday words mean. None for a number or a place, nor where the tool in hand has a word that begins so.
    fn offers(&self) -> Vec<Offer> {
        let word = plain(&self.line.typing);
        if word.is_empty() || Self::is_place(&self.line.typing) || self.talk().begins(&word) {
            return Vec::new();
        }
        let mut here = self.typeable(self.mode);
        let mut taken = self.taken(&self.line.typing, &here);
        if let Some((mode, there)) = self.elsewhere(&self.line.typing) {
            (here, taken) = (self.typeable(mode), Some(there));
        }
        // The one that Enter takes, H and V of a command that asks for a place among them, stands first.
        let own = self.own_word(&self.line.typing).map(|c| Named { id: c.id, name: c.name, row: c });
        let taken = own.or(taken);
        let known = known_as(&word, &here);
        let begun = here.iter().filter(|n| n.begins(&word)).copied();
        let used = self.line.kept.used.iter().filter_map(|id| begun.clone().find(|n| n.id == id));
        let mut offers: Vec<Offer> = Vec::new();
        for n in taken.into_iter().chain(used).chain(begun.clone()).chain(known).chain(Self::meant(
            &self.line.typing,
            &here,
            OFFERS,
        )) {
            if offers.len() < OFFERS && !offers.iter().any(|o| o.name == n.name) {
                offers.push(Offer { name: n.name, short: n.short(), taken: offers.is_empty() && taken.is_some() });
            }
        }
        offers
    }

    /// Whether a space goes on with the letters, as they are the first word or words of a name: `new` of New figure, `technical` of another
    /// mode's Technical pen, `cut` of Cut paper though it is another word for Trim. It ends what is a command's whole name, `move`, unless a
    /// hand has no use for that one, `level` of Level mark. What can be set of the tool in hand comes first: `opposite` of Opposite corners.
    fn half_named(&self) -> bool {
        let (word, talk) = (plain(&self.line.typing), self.talk());
        if word.is_empty() || Self::is_place(&self.line.typing) || talk.begins(&word) {
            return talk.half(&word);
        }
        let whole = |n: &Named| !n.half(&word) && !super::life::is_called(&self.catalogue, n.row);
        let own = |mode: Mode| named(&word, &self.typeable(mode)).filter(whole);
        let goes_on = |mode: Mode| self.typeable(mode).iter().any(|n| n.half(&word));
        let modes = || iter::once(self.mode).chain(self.others());
        modes().any(goes_on) && modes().find_map(own).is_none()
    }

    /// The modes whose commands are typed here too, the likeliest first.
    fn others(&self) -> impl Iterator<Item = Mode> + Clone + '_ {
        let modes = [Mode::Design, Mode::Solid, Mode::Sketch].into_iter();
        modes.filter(|m| *m != self.mode && m.profile().awake && self.program.modes.contains(m))
    }

    /// The command whose name goes on from the one in hand with this word: Move, then `edge`.
    fn named_on(&self, word: &str, here: &[Named]) -> Option<Named> {
        let whole = plain(self.current().name) + word;
        here.iter().find(|n| !word.is_empty() && plain(n.name) == whole).copied()
    }

    /// The command that Enter takes for these letters, and that the line shows in black: the one that the word means, or of those that begin so the one with the fewest letters left: Move before Move edge, and none that
    /// deletes. No number or place begins a name, nor does a word of the tool in hand.
    fn taken(&self, text: &str, here: &[Named]) -> Option<Named> {
        let word = plain(text);
        let whole = whole(&word, here);
        if whole.is_some() || word.is_empty() || Self::is_place(text) || self.talk().begins(&word) {
            return whole;
        }
        let mut nearest: Option<(usize, &Named)> = None;
        for n in here.iter().filter(|n| !n.takes_away()) {
            if let Some(left) = n.left(&word)
                && nearest.is_none_or(|(least, _)| left < least)
            {
                nearest = Some((left, n));
            }
        }
        nearest.map(|(_, n)| *n)
    }

    /// Those of `here` that everyday words mean, the likeliest first.
    fn meant(text: &str, here: &[Named], most: usize) -> Vec<Named> {
        let rows: Vec<_> = here.iter().map(|n| n.row).collect();
        let found = table::search(text, &rows, most);
        found.iter().filter_map(|row| here.iter().find(|n| n.row.id == row.id)).copied().collect()
    }

    /// Whether what is typed starts as a number or a place does.
    pub(super) fn is_place(text: &str) -> bool {
        matches!(text.as_bytes(), [b'0'..=b'9' | b'@' | b'.' | b'-' | b'+' | b'(' | b'<', ..])
    }

    /// `lent`: for the command in hand alone, which is not kept.
    pub(super) fn set_line(&mut self, open: bool, lent: bool) {
        self.line.lent = open && lent;
        if !lent {
            let kept = &mut self.line.kept;
            *(if self.mode == Mode::Sketch { &mut kept.sketch } else { &mut kept.open }) = open;
        }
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

    /// Enter in the line, or the space bar: runs what was typed. What is pasted with spaces in it is typed one word after the
    /// other, up to one that is refused or not understood, which stays with all that follow it: what follows would be done
    /// without it, somewhere else than was meant.
    pub(super) fn typed(&mut self, text: &str) -> Result<(), PadError> {
        self.changed.chrome = true;
        self.line.typing.clear();
        self.line.wrong.clear();
        let mut rest = text.trim();
        let whole = rest;
        loop {
            let word = if self.several(rest) { Word::Unknown } else { self.understood(rest)? };
            if word != Word::Unknown {
                // One word alone that is refused has its answer, and the line is free for another.
                if word == Word::Refused && rest != whole {
                    rest.clone_into(&mut self.line.wrong);
                }
                return Ok(());
            }
            let Some((word, after)) = self.first_of(rest).filter(|_| whole.contains(|c: char| c.is_ascii_digit()))
            else {
                let said = if rest == whole { rest } else { rest.split_whitespace().next().unwrap_or_default() };
                let answer = self.unknown(said, &plain(said));
                self.line.asks = None;
                self.line.answer(said, Err(answer));
                rest.clone_into(&mut self.line.wrong);
                return Ok(());
            };
            let came = self.understood(word)?;
            if came == Word::Unknown {
                let answer = self.unknown(word, &plain(word));
                self.line.asks = None;
                self.line.answer(word, Err(answer));
            }
            if came != Word::Taken {
                rest.clone_into(&mut self.line.wrong);
                return Ok(());
            }
            rest = after;
        }
    }

    /// Whether these are numbers one after the other, though they would read as a sum: in `400 -200` the sign belongs to the second.
    fn several(&self, text: &str) -> bool {
        let signed = |w: &[u8]| matches!(w, [b, b'-' | b'+', b'0'..=b'9' | b'.'] if b.is_ascii_whitespace());
        Self::is_place(text) && self.tool.status().editing.is_none() && text.as_bytes().windows(3).any(signed)
    }

    /// The words of a text that was placed and says nothing yet: they are all it says, and it is done. Whether one waits.
    fn words_typed(&mut self, text: &str) -> bool {
        let open = self.tool.status().editing.is_some_and(|e| !e.line && e.text.is_empty());
        if !open || text.is_empty() {
            return false;
        }
        self.act(&Act::Text { text: text.into(), width: None });
        self.put_down();
        self.line.say(true, text);
        true
    }

    /// `h3000` and `v2700`: the next place is that far along the line, whatever it was held to before (V398).
    fn held_typed(&mut self, text: &str) -> Option<Told> {
        let (word, far) = text.split_at_checked(1).filter(|(_, far)| Self::is_place(far) && !far.starts_with('@'))?;
        let axis = Self::holds(self.own_word(word)?)?;
        let before = self.places.axis.replace(axis);
        let answer = self.answered(far).or_else(|| self.placed(far));
        if !matches!(answer, Some(Ok(_))) {
            self.places.axis = before;
        }
        answer
    }

    /// The first of several words, and the rest: as many as are a command's name together, or a setting's with what it becomes, else one that is understood alone.
    fn first_of<'a>(&self, text: &'a str) -> Option<(&'a str, &'a str)> {
        let ends = text.char_indices().filter(|(_, c)| c.is_whitespace()).take(LONGEST);
        let cuts: Vec<_> = ends.filter_map(|(i, _)| text.split_at_checked(i)).collect();
        let here = self.typeable(self.mode);
        let means = |word: &str| {
            let there = |(mode, _)| whole(&plain(word), &self.typeable(mode)).is_some();
            whole(&plain(word), &here).is_some()
                || self.elsewhere(word).is_some_and(there)
                || Self::is_assist(word)
                || Self::points_to(word).is_some()
        };
        let named = cuts.iter().rev().find(|(word, _)| means(word));
        let alone = || {
            cuts.first().filter(|(word, _)| {
                Self::is_place(word)
                    || self.talk().begins(&plain(word))
                    || self.own_word(word).is_some()
                    || self.elsewhere(word).is_some()
                    || self.taken(word, &here).is_some()
            })
        };
        named.or_else(alone).map(|(word, rest)| (*word, rest.trim_start()))
    }

    /// Enter on an empty line does as a right click: it finishes the command and leaves it, and at rest it does the last one again,
    /// one done at once too.
    fn nothing_typed(&mut self) -> Result<Word, PadError> {
        // Asked for a number, it keeps the one there is.
        if let Some(name) = self.line.asks.take() {
            let kept = self.talk().settings.iter().position(|s| s.name == name);
            let kept = kept.map_or(String::new(), |i| self.set_to(i));
            self.line.say(false, kept);
            return Ok(Word::Taken);
        }
        if self.moves_lines() {
            self.line.say(false, self.current().name);
            return Ok(Word::Taken);
        }
        let rested = self.life.current() == REST;
        let (name, before) = (self.current().name, self.last_notice());
        if rested && let Some(last) = self.line.at_once {
            return self.run_named(last);
        }
        self.aside();
        if rested && self.life.current() != REST {
            self.line.say(false, self.current().name);
        } else if self.last_notice() != before {
            let done = self.done(name, before);
            return Ok(self.line.told(done));
        }
        Ok(Word::Taken)
    }

    /// Runs what was typed, where it is one thing that is understood, and says what it came to.
    fn understood(&mut self, text: &str) -> Result<Word, PadError> {
        if let Some(word) = self.turned(text) {
            return Ok(word);
        }
        if self.words_typed(text) {
            return Ok(Word::Taken);
        }
        if let Some(answer) = self.zoom_typed(text) {
            return Ok(self.line.answer(text, answer));
        }
        self.zoom_ends();
        if let Some(answer) = self.layer_typed(text) {
            return Ok(self.line.answer(text, answer));
        }
        if let Some(answer) = self.held_typed(text) {
            return Ok(self.line.answer(text, answer));
        }
        if let Some(row) = self.own_word(text) {
            let before = self.last_notice();
            self.run_id(row.id, "")?;
            let done = self.done(row.name, before);
            return Ok(self.line.answer(text, done));
        }
        if let Some(answer) = self.rest_of_place(text) {
            return Ok(self.line.answer(text, answer));
        }
        if text.is_empty() {
            return self.nothing_typed();
        }
        // What the tool in hand knows comes before a command of the same name.
        let known = table::known(&plain(text));
        if let Some(answer) = self.answered(text).or_else(|| known.is_none().then(|| self.placed(text))?) {
            return Ok(self.line.answer(text, answer));
        }
        let came = self.command_typed(text)?;
        // The way of it that the name is known for.
        if let Some(way) = known.filter(|k| came == Word::Taken && !k.then.is_empty()) {
            if self.gathering {
                self.line.way = Some(way.then);
            } else if let Some(Err(why)) = self.answered(way.then) {
                return Ok(self.line.told(Err(why)));
            }
        }
        Ok(came)
    }

    /// Starts the command that was named, or sets what was.
    fn command_typed(&mut self, text: &str) -> Result<Word, PadError> {
        if let Some(answer) =
            self.setting_typed(text).or_else(|| self.assist_typed(text)).or_else(|| self.points_typed(text))
        {
            return Ok(self.line.answer(text, answer));
        }
        let word = plain(text);
        if let Some((mode, there)) = self.elsewhere(text) {
            // Its keys come along (V263, V411).
            self.line.asks = None;
            self.line.say(true, text);
            let (was, solids) = (self.mode, self.in_space);
            if there.id != l::ORBIT.id || self.in_space {
                self.set_mode(mode.id())?;
            }
            let came = self.run_named(there)?;
            if let Seen::Flat(why) = there.row.needs.seen
                && solids
                && !self.in_space
            {
                self.brought(there.row, why);
            }
            if !there.is(&word) {
                self.line.teach(&there);
            }
            if self.mode != was
                && let Some(last) = self.line.said.last_mut()
            {
                last.text = format!("In {} now: {}", self.program.word(mode), last.text);
            }
            return Ok(came);
        }
        let here = self.typeable(self.mode);
        if let Some(found) = self.named_on(&word, &here).or_else(|| self.taken(text, &here)) {
            self.line.asks = None;
            self.line.say(true, text);
            let came = self.run_named(found)?;
            if !found.is(&word) {
                self.line.teach(&found);
            }
            return Ok(came);
        }
        Ok(Word::Unknown)
    }

    /// The command of another mode that a word means, and that mode: a mode is only its keys (V411). One of that name comes before
    /// another name of this mode's, and one known by the whole word before one of this mode that only begins so. In 3D a drawing's
    /// command is taken by its first letters too, where none of 3D's begins so.
    fn elsewhere(&self, text: &str) -> Option<(Mode, Named)> {
        let word = plain(text);
        let (here, there) = (self.typeable(self.mode), self.others());
        // Delete, then `solid`: the longer name may be another mode's, but Circle, then `hatch`, is this one's Hatch.
        if self.life.current() != REST
            && self.named_on(&word, &here).is_none()
            && !here.iter().any(|n| plain(n.name) == word)
            && let Some(on) = there.clone().find_map(|m| Some((m, self.named_on(&word, &self.typeable(m))?)))
        {
            return Some(on);
        }
        if named(&word, &here).is_some() {
            return None;
        }
        let of = |means: fn(&str, &[Named]) -> Option<Named>| {
            there.clone().find_map(|m| Some((m, means(&word, &self.typeable(m))?)))
        };
        let own = of(named);
        if own.is_some() || whole(&word, &here).is_some() || !known_as(&word, &here).is_empty() {
            return own;
        }
        let begun = || {
            let drawing = there.clone().next().filter(|m| *m == Mode::Design && !self.profile().on_drawing())?;
            Some((drawing, self.taken(text, &self.typeable(drawing))?)).filter(|_| self.taken(text, &here).is_none())
        };
        of(whole).or_else(begun)
    }

    /// What a hand has for a row that only a program calls: its commands for the same thing, as Layer has seven, else the
    /// window where it is set.
    fn by_hand(&self, called: Named) -> String {
        let of = |n: &&Named| n.id != called.id && n.id.split('_').any(|w| w.trim_end_matches('s') == called.id);
        let mut ways: Vec<String> = Vec::new();
        for way in self.typeable(self.mode).iter().filter(of).map(Named::both) {
            if !ways.contains(&way) {
                ways.push(way);
            }
        }
        if !ways.is_empty() {
            return format!("{}: {}.", called.name, joined(&ways, ", "));
        }
        let of_things = called.row.family != Family::Sheet;
        let place =
            if of_things { "Properties, with something selected" } else { "Edit, at its row under Drawings in Layers" };
        format!("{} is set in {place}.", called.name)
    }

    /// Runs a command by its name, and says what it did.
    fn run_named(&mut self, named: Named) -> Result<Word, PadError> {
        let Named { id, name, row } = named;
        if id == l::ORBIT.id && !self.in_space {
            return Ok(self.line.told(Err(format!("{name} goes round the solids: open a 3D view for it."))));
        }
        if super::life::is_called(&self.catalogue, row) {
            let ways = self.by_hand(named);
            return Ok(self.line.told(Err(ways)));
        }
        self.line.learn(id);
        let at_once = super::life::is_clients(row) || super::life::is_instant(row);
        self.line.at_once = at_once.then_some(named);
        // Its files are the client's, and so is the zoom of a mode that shows no drawing.
        let waits = [&s::ZOOM, &s::ZOOM_WINDOW, &l::SELECT_ALL, &s::GROUP, &s::UNGROUP, &s::DELETE].contains(&row)
            || is_by_layer(row)
            || is_assist(row);
        let paged = !waits && self.in_space && super::life::is_instant(row);
        if super::life::is_clients(row) || paged {
            if id == l::ORBIT.id {
                self.line.turning = true;
            } else {
                self.line.ask_page(id, Vec::new());
                self.line.say(false, name);
            }
            return Ok(Word::Taken);
        }
        let before = self.last_notice();
        self.run_id(id, "")?;
        let done = self.assist_said(row).map_or_else(|| self.done(name, before), Ok);
        Ok(self.line.told(done))
    }

    /// What was typed says how far to turn the solids, after Orbit or pasted with its name: what that came to.
    fn turned(&mut self, text: &str) -> Option<Word> {
        let asked = std::mem::take(&mut self.line.turning) && self.in_space;
        let named = |(name, _): &(&str, &str)| [l::ORBIT.id, l::ORBIT.alias].map(plain).contains(&plain(name));
        let degrees = match text.split_once(' ').filter(named) {
            Some((_, rest)) if self.in_space => rest,
            _ if asked && (text.is_empty() || Self::is_place(text)) => text,
            _ => return None,
        };
        let read = || degrees.split(',').map(|n| number(n.trim())).collect::<Option<Vec<f64>>>();
        let with = if degrees.is_empty() { Some(Vec::new()) } else { read().filter(|w| w.len() <= 2) };
        self.line.turning = with.is_none();
        let told = if with.is_some() { Ok(String::new()) } else { Err(format!("Degrees are typed {DEGREES}.")) };
        let word = self.line.answer(text, told);
        if let Some(with) = with {
            self.line.ask_page(l::ORBIT.id, with);
        }
        Some(word)
    }

    /// The number of the last notice.
    pub(super) fn last_notice(&self) -> Option<u32> {
        self.notice.as_ref().map(|n| n.seq)
    }

    /// What was done, by its name, with why it was not where a notice has said so since.
    pub(super) fn done(&self, name: &str, before: Option<u32>) -> Told {
        match self.notice.as_ref().filter(|n| Some(n.seq) != before) {
            Some(n) if n.refused => Err(format!("{name}: {}", n.text)),
            Some(n) => Ok(format!("{name}: {}", n.text)),
            None => Ok(name.to_owned()),
        }
    }

    /// The answer to a word that is no command here.
    fn unknown(&self, text: &str, word: &str) -> String {
        if Self::is_place(text) {
            return format!("Not a coordinate or a length: “{text}”. Try 0,0, @500,200, 3000 or 3000<45.");
        }
        let here = self.typeable(self.mode);
        let several = |of: Vec<Named>| joined(&of.iter().map(Named::both).collect::<Vec<_>>(), ", ");
        let known = known_as(word, &here);
        if !known.is_empty() {
            return format!("“{text}” may mean: {}.", several(known));
        }
        for &mode in self.program.modes.iter().filter(|&&m| m != self.mode && m.profile().awake) {
            let (there, on) = (self.typeable(mode), self.program.word(mode));
            let known = known_as(word, &there);
            if !known.is_empty() {
                return format!("“{text}” may mean, in {on}: {}.", several(known));
            }
        }
        // A name that begins so, then what everyday words mean, then a slip of the keys.
        let spelled = here.iter().filter_map(|n| n.off(word).map(|off| (2 * off, *n)));
        let meant = Self::meant(text, &here, NEAR).into_iter().map(|n| (1, n));
        let mut all: Vec<(usize, Named)> = spelled.chain(meant).collect();
        ludwig_math::sorted::sort_by(&mut all, |(a, _), (b, _)| a.cmp(b));
        let mut near: Vec<Named> = Vec::new();
        for (_, n) in all {
            if !near.iter().any(|o| o.name == n.name) {
                near.push(n);
            }
        }
        let names: Vec<String> = near.iter().take(NEAR).map(Named::both).collect();
        match names.is_empty() {
            true => format!("No command “{text}”."),
            false => format!("No command “{text}”. Near: {}.", joined(&names, ", ")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_swap_of_two_letters_is_one_slip() {
        assert_eq!(
            (table::differ("circel", "circle"), table::differ("lne", "line"), table::differ("", "ab")),
            (1, 1, 2)
        );
        assert_eq!(plain("Title block"), "titleblock");
    }
}
