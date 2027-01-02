//! What the tool in hand says (V150): what it wants next, and what can be set of it meanwhile, each setting by the
//! fields of the command's own call it stands for. The hint beside the key and the command line show the same words.
//! Tab, a number field and a typed word all reach the tool the same way ([`super::Act`]), so nothing is set twice.

use ludwig_book::json::{Out, ToJson};
use ludwig_book::model::{Book, SheetId};
use std::borrow::Cow;

/// Where the tool is asked.
#[derive(Clone, Copy, Debug)]
pub struct Where<'a> {
    pub book: &'a Book,
    pub sheet: &'a SheetId,
    /// The parts show as solids here, and one is picked itself.
    pub solids: bool,
    /// Sheet units to a px of an exact line's width ([`super::Cx::nib`]).
    pub nib: f64,
}

/// What a tool says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Talk {
    /// What it wants next; empty where there is nothing to say.
    pub wants: Cow<'static, str>,
    /// What a number typed alone means for that.
    pub step: Step,
    pub settings: Vec<Setting>,
    /// For a finger, in place of the keys the words name.
    pub taps: Vec<Tap>,
}

/// A small key beside the words: its name and the session's command it sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tap {
    pub name: &'static str,
    pub sends: &'static str,
}

/// How words name what only a keyboard or a mouse has, and what a finger taps instead. Tab changes the tool's mode, which
/// has a key beside the words already, and so has the number of copies; what Alt copies the command Copy does.
const KEYS: [(&str, Option<Tap>); 29] = [
    (MORE, Some(Tap { name: CONFIRM, sends: "finish" })),
    ("or type a length", Some(Tap { name: "Cancel", sends: "cancel" })),
    ("A all", Some(Tap { name: "All", sends: "zoom_all" })),
    ("S selection", Some(Tap { name: "Selection", sends: "zoom_selection" })),
    ("H home", Some(Tap { name: "Home", sends: "zoom_home" })),
    ("P previous", Some(Tap { name: "Previous", sends: "zoom_previous" })),
    ("N next", Some(Tap { name: "Next", sends: "zoom_next" })),
    ("H level", Some(Tap { name: "Level", sends: "lock_horizontal" })),
    ("V upright", Some(Tap { name: "Upright", sends: "lock_vertical" })),
    ("Shift extends", Some(Tap { name: "Extend", sends: SHIFT })),
    ("Shift trims", Some(Tap { name: "Trim", sends: SHIFT })),
    ("Shift leaves it sharp", Some(Tap { name: "Sharp", sends: SHIFT })),
    ("R ", Some(Tap { name: "Reference", sends: "reference" })),
    ("L ", Some(Tap { name: "Lock", sends: "lock_axis" })),
    ("P ", Some(Tap { name: "Previous", sends: "previous" })),
    ("Enter ", Some(Tap { name: "Done", sends: "finish" })),
    ("right click ", Some(Tap { name: "Done", sends: "finish" })),
    ("Esc cancels", Some(Tap { name: "Cancel", sends: "cancel" })),
    ("Esc ", Some(Tap { name: "Done", sends: "cancel" })),
    ("C closes", Some(Tap { name: "Close", sends: "close" })),
    ("C makes a copy", Some(Tap { name: "Copy", sends: "close" })),
    ("C makes no copy", Some(Tap { name: "No copy", sends: "close" })),
    ("C copies in a row", None),
    ("C lays one more", Some(Tap { name: "New grid", sends: "close" })),
    ("Delete ", Some(Tap { name: "Delete", sends: "delete" })),
    ("Tab for the next", Some(Tap { name: "Next", sends: "cycle" })),
    ("Tab ", None),
    ("Alt ", None),
    // Undo has its key.
    ("Backspace ", None),
];

/// What a command says while more things can be picked for it, and the key a finger has for Enter then, which the page shows at
/// its lower right (`confirm.js`).
const MORE: &str = "pick more, or Enter";
const CONFIRM: &str = "Confirm";

/// What a finger does where a mouse picks.
const TOUCHES: [(&str, &str); 3] = [
    (MORE, "touch more, or confirm"),
    ("Pick the origin", "Touch the origin"),
    ("Pick the destination", "Slide to the destination"),
];

/// What the key for Shift sends, and what it sends while Shift is held for the finger.
const SHIFT: &str = "shift";
pub(crate) const UNSHIFT: &str = "unshift";

/// What a number typed alone means now (T3), by the name it has here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// How far the next place is from the last one, towards the pointer.
    Length(&'static str),
    /// A measure the tool makes something of itself ([`super::Act::Measure`]).
    Own(&'static str),
    /// The same for what is no length, such as an angle: it has no unit.
    Bare(&'static str),
    /// Such a measure, and several can be typed in one go, as `6000,6000,4500` or `3x6000` ([`super::Act::Steps`]).
    Each(&'static str),
    /// Nothing: the next place is the far corner of a box, which takes two numbers.
    Corner,
    /// The first place is still to come, and this size follows it: typed first, it has the thing stand at 0,0 (V398).
    First(&'static str),
}

impl Default for Step {
    fn default() -> Self {
        Self::Length("Length")
    }
}

/// Between two parts of the words.
const STOP: &str = " · ";

/// One thing that can be set of the tool.
#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    /// The fields of the command's call it stands for: a way of drawing stands for several.
    pub fields: &'static [&'static str],
    /// The command's own word, or the project's: a value of a recipe has the name that it was kept by.
    pub name: Cow<'static, str>,
    pub value: Val,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    /// On or off, which Tab turns over.
    Is(bool),
    /// The same, for what is in progress alone: the next line begins without it.
    Now(bool),
    /// One of several ways, each typed by its own name; Tab takes the next.
    Way(usize, &'static [&'static str]),
    /// One of the book's own things, the same way.
    Of(usize, Vec<String>),
    /// A number, which a number typed sets.
    Number(Number),
    /// Something it can do now: the line in progress closes.
    Does,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Number {
    /// None while it is not set or what was typed is none.
    pub now: Option<f64>,
    pub least: Option<f64>,
    /// It is more than `least`, never that itself.
    pub above: bool,
    pub unit: Unit,
    /// With nothing typed the pointer says.
    pub pointer: bool,
    /// It is not kept for the next time the tool starts: the project supplies it then, or it was for one thing alone.
    pub in_book: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    /// In sheet units.
    Length,
    /// In degrees.
    Angle,
    /// How many: a whole number.
    Count,
    /// The N of 1:N.
    Scale,
    /// How often: whole or not.
    Times,
}

impl Number {
    const fn new(now: Option<f64>, least: Option<f64>, unit: Unit) -> Self {
        Self { now, least, above: false, unit, pointer: false, in_book: false }
    }

    pub const fn length(now: Option<f64>) -> Self {
        Self::new(now, Some(0.0), Unit::Length)
    }

    /// A length without which there is no thing, such as how thick a wall is.
    pub const fn size(now: Option<f64>) -> Self {
        Self { above: true, ..Self::length(now) }
    }

    /// A length that may go either way: up or, below nothing, down.
    pub const fn offset(now: Option<f64>) -> Self {
        Self::new(now, None, Unit::Length)
    }

    pub const fn angle(now: Option<f64>) -> Self {
        Self::new(now, None, Unit::Angle)
    }

    pub const fn count(now: Option<f64>, least: u32) -> Self {
        Self::new(now, Some(least as f64), Unit::Count)
    }

    pub const fn times(now: Option<f64>) -> Self {
        Self::new(now, Some(0.0), Unit::Times)
    }

    pub const fn scale(now: Option<f64>) -> Self {
        Self::new(now, Some(0.0), Unit::Scale)
    }

    pub const fn from_book(self) -> Self {
        Self { in_book: true, ..self }
    }

    /// For the thing in hand alone.
    pub const fn once(self) -> Self {
        Self { in_book: true, ..self }
    }

    /// The same, with the pointer saying it while nothing is typed.
    pub const fn or_pointer(self) -> Self {
        Self { pointer: true, ..self }
    }

    /// Whether it can be `n`.
    pub fn takes(&self, n: f64) -> bool {
        n.is_finite()
            && self.least.is_none_or(|l| if self.above { n > l } else { n >= l })
            && (self.unit != Unit::Count || n.fract() == 0.0)
    }
}

/// A word the tool knows: one of its settings, or one way of it.
pub type Word = (usize, Option<usize>);

impl Talk {
    /// So many things are picked for the command in hand, which asks for more until Enter.
    pub(crate) fn picked(n: usize, solids: bool) -> Self {
        let what = match n {
            _ if !solids => "picked",
            1 => "part",
            _ => "parts",
        };
        Self::new(format!("{n} {what}{STOP}{MORE}"))
    }

    /// The same words, the first of them by `first`.
    pub(crate) fn begins_with(self, first: impl FnOnce(&str) -> String) -> Self {
        let (head, rest) = self.wants.split_once('·').map_or((&*self.wants, None), |(head, rest)| (head, Some(rest)));
        let mut wants = first(head.trim());
        if let Some(rest) = rest {
            wants.push_str(STOP);
            wants.push_str(rest.trim());
        }
        Self { wants: wants.into(), ..self }
    }

    pub fn new(wants: impl Into<Cow<'static, str>>) -> Self {
        Self { wants: wants.into(), ..Self::default() }
    }

    /// The same, where a number typed alone is not just a length.
    pub fn step(self, step: Step) -> Self {
        Self { step, ..self }
    }

    /// The same, and which of several things under the pointer is meant.
    pub fn of_several(mut self, choice: Option<[usize; 2]>) -> Self {
        if let Some([i, of]) = choice {
            let stop = if self.wants.is_empty() { "" } else { STOP };
            self.wants = format!("{}{stop}{} of {of} · Tab for the next", self.wants, i + 1).into();
        }
        self
    }

    /// The same for a finger: what the words say of a key becomes a key to tap, and what they begin with stays said, so they
    /// are never empty. `shift`: Shift is held for it.
    pub fn by_finger(mut self, shift: bool) -> Self {
        let mut said = String::new();
        // Split at the dot alone: to look for the three signs would bring the search of whole texts into the page's module.
        for part in self.wants.split('·').map(str::trim) {
            let key = KEYS.iter().find_map(|(key, tap)| Some((part.strip_prefix(key)?, tap)));
            if let Some((_, Some(t))) = key {
                self.taps.push(if shift && t.sends == SHIFT { Tap { sends: UNSHIFT, ..*t } } else { *t });
            }
            let touches = TOUCHES.iter().find(|(by_mouse, _)| *by_mouse == part).map(|(_, by_finger)| *by_finger);
            match (touches, key) {
                (None, Some((rest, _))) => {
                    let mut rest = rest.chars();
                    if said.is_empty()
                        && let Some(first) = rest.next()
                    {
                        said.push(first.to_ascii_uppercase());
                        said.push_str(rest.as_str());
                    }
                }
                _ => {
                    said.push_str(if said.is_empty() { "" } else { STOP });
                    said.push_str(touches.unwrap_or(part));
                }
            }
        }
        self.wants = said.into();
        self
    }

    fn with(mut self, fields: &'static [&'static str], name: impl Into<Cow<'static, str>>, value: Val) -> Self {
        self.settings.push(Setting { fields, name: name.into(), value });
        self
    }

    pub fn is(self, fields: &'static [&'static str], name: &'static str, on: bool) -> Self {
        self.with(fields, name, Val::Is(on))
    }

    pub fn now(self, fields: &'static [&'static str], name: &'static str, on: bool) -> Self {
        self.with(fields, name, Val::Now(on))
    }

    pub fn way(
        self,
        fields: &'static [&'static str],
        name: &'static str,
        on: usize,
        ways: &'static [&'static str],
    ) -> Self {
        self.with(fields, name, Val::Way(on, ways))
    }

    pub fn of(self, fields: &'static [&'static str], name: &'static str, on: usize, names: Vec<String>) -> Self {
        self.with(fields, name, Val::Of(on, names))
    }

    pub fn number(self, fields: &'static [&'static str], name: impl Into<Cow<'static, str>>, number: Number) -> Self {
        self.with(fields, name, Val::Number(number))
    }

    pub fn does(self, fields: &'static [&'static str], name: &'static str) -> Self {
        self.with(fields, name, Val::Does)
    }

    /// Every word it knows: the settings by name, and each way by its own.
    fn words(&self) -> impl Iterator<Item = (Word, &str)> {
        self.settings.iter().enumerate().flat_map(|(i, s)| {
            let ways: Vec<&str> = match &s.value {
                Val::Way(_, ways) => ways.to_vec(),
                Val::Of(_, names) => names.iter().map(String::as_str).collect(),
                _ => Vec::new(),
            };
            let ways = ways.into_iter().enumerate().map(move |(j, way)| ((i, Some(j)), way));
            std::iter::once(((i, None), &*s.name)).chain(ways)
        })
    }

    /// What a typed word means here: a name in full, or its first letters where only one name begins so.
    pub fn find(&self, typed: &str) -> Option<Word> {
        let word = plain(typed);
        if word.is_empty() {
            return None;
        }
        if let Some((w, _)) = self.words().find(|(_, name)| plain(name) == word) {
            return Some(w);
        }
        let mut near = self.words().filter(|(_, name)| plain(name).starts_with(&word));
        let first = near.next()?;
        near.next().is_none().then_some(first.0)
    }

    /// Whether a word of its begins with these letters.
    pub fn begins(&self, typed: &str) -> bool {
        let word = plain(typed);
        !word.is_empty() && self.words().any(|(_, name)| plain(name).starts_with(&word))
    }

    /// Whether these letters are the first word or words of one of its names and none of its names whole: `opposite` of Opposite
    /// corners.
    pub(crate) fn half(&self, typed: &str) -> bool {
        let word = plain(typed);
        self.words().any(|(_, name)| half(name, &word)) && !self.words().any(|(_, name)| plain(name) == word)
    }

    /// The fewest letters that mean `word`.
    pub fn short(&self, word: Word) -> String {
        let Some((_, name)) = self.words().find(|(w, _)| *w == word) else { return String::new() };
        let mut short = String::new();
        for c in plain(name).chars() {
            short.push(c);
            if self.find(&short) == Some(word) {
                break;
            }
        }
        short
    }
}

/// A name as it is compared: letters and digits alone, in lower case, so that two words can be typed as one. Letters
/// past ASCII stay as they are, as the tables of their cases are larger than the whole line.
pub(crate) fn plain(name: &str) -> String {
    name.chars().filter(|c| c.is_ascii_alphanumeric() || !c.is_ascii()).map(|c| c.to_ascii_lowercase()).collect()
}

/// Whether the word is the first word or words of a name, and not all of it.
pub(crate) fn half(name: &str, word: &str) -> bool {
    // `get`, not `[..i]`: the message of a slice that fails brings 4 KB of letter tables into the page.
    name.match_indices(' ').any(|(i, _)| name.get(..i).is_some_and(|w| plain(w) == word))
}

/// A setting with the letters it is typed by, as the page reads it.
struct Shown<'a>(&'a Talk, usize);
struct Way<'a>(&'a Talk, usize, usize, &'a str);

impl ToJson for Way<'_> {
    fn write(&self, out: &mut Out) {
        out.obj().field("name", &self.3).field("short", &self.0.short((self.1, Some(self.2))));
    }
}

impl ToJson for Shown<'_> {
    fn write(&self, out: &mut Out) {
        let Self(talk, i) = *self;
        let s = &talk.settings[i];
        let mut o = out.obj();
        o.field("name", &&*s.name).field("short", &talk.short((i, None)));
        match &s.value {
            Val::Is(on) | Val::Now(on) => {
                o.field("is", on);
            }
            Val::Way(on, ways) => {
                let ways: Vec<Way> = ways.iter().enumerate().map(|(j, name)| Way(talk, i, j, name)).collect();
                o.field("on", on).field("ways", &ways);
            }
            Val::Of(on, names) => {
                let ways: Vec<Way> = names.iter().enumerate().map(|(j, name)| Way(talk, i, j, name)).collect();
                o.field("on", on).field("ways", &ways);
            }
            Val::Number(n) => {
                let unit = match n.unit {
                    Unit::Length => "length",
                    Unit::Angle => "angle",
                    Unit::Count => "count",
                    Unit::Scale => "scale",
                    Unit::Times => "times",
                };
                o.field("number", &n.now).field("least", &n.least).field("unit", &unit).field("pointer", &n.pointer);
            }
            Val::Does => {}
        }
    }
}

impl ToJson for Talk {
    fn write(&self, out: &mut Out) {
        let settings: Vec<Shown> = (0..self.settings.len()).map(|i| Shown(self, i)).collect();
        let mut o = out.obj();
        o.field("wants", &self.wants.as_ref()).field("settings", &settings);
        if !self.taps.is_empty() {
            o.field("taps", &self.taps);
        }
        // Enter in the tool's own field then does what the number does in the command line.
        if matches!(self.step, Step::Own(_) | Step::Bare(_) | Step::Each(_)) {
            o.field("own", &true);
        }
    }
}

/// The command as the page sends it: one of the session's own, or a row of the table.
struct Sent(&'static str);

impl ToJson for Sent {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        match self.0 {
            SHIFT => o.field("do", &SHIFT).field("on", &true),
            UNSHIFT => o.field("do", &SHIFT).field("on", &false),
            own @ ("finish" | "cancel" | "delete" | "cycle") => o.field("do", &own),
            id => o.field("do", &"run").field("id", &id),
        };
    }
}

impl ToJson for Tap {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("name", &self.name).field("sends", &Sent(self.sends));
        if let SHIFT | UNSHIFT = self.sends {
            o.field("is", &(self.sends == UNSHIFT));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_is_known_by_its_name_or_its_first_letters() {
        let talk =
            Talk::new("Pick").way(&["way"], "Way", 0, &["Three points", "Three tangents"]).is(&["t"], "Torn", true);
        assert_eq!(talk.find("Three points"), Some((0, Some(0))));
        assert_eq!((talk.find("three"), talk.find("th")), (None, None), "two begin so");
        assert_eq!((talk.short((0, Some(0))), talk.short((0, Some(1)))), ("threep".into(), "threet".into()));
        assert_eq!((talk.find("to"), talk.short((1, None))), (Some((1, None)), "to".into()));
        assert_eq!(talk.find(" · "), None);
    }

    #[test]
    fn a_finger_taps_what_a_keyboard_presses() {
        let said = |wants: &'static str| {
            let talk = Talk::new(wants).by_finger(false);
            (talk.wants.into_owned(), talk.taps.iter().map(|t| t.sends).collect::<Vec<_>>())
        };
        assert_eq!(said("Pick each other shape · Enter ends"), ("Pick each other shape".into(), vec!["finish"]));
        assert_eq!(said("2 selected · Delete removes · Alt drag copies"), ("2 selected".into(), vec!["delete"]));
        assert_eq!(said("Pick the path to break · Tab takes a piece out"), ("Pick the path to break".into(), vec![]));
        assert_eq!(said("Enter makes one · Tab for the way"), ("Makes one".into(), vec!["finish"]));
        assert_eq!(said("Pick where · the number turns it"), ("Pick where · the number turns it".into(), vec![]));
        let touches = |sends| ("Slide to the destination".into(), vec![sends]);
        assert_eq!(said("Pick the destination · or type a length"), touches("cancel"));
        assert_eq!(said("Pick the destination · Enter is done"), touches("finish"));
        let of = Talk::new("").of_several(Some([0, 2])).by_finger(false);
        assert_eq!((of.wants.as_ref(), of.taps[0].sends), ("1 of 2", "cycle"));
    }

    #[test]
    fn a_number_is_held_to_what_it_counts() {
        let sides = Number::count(Some(6.0), 3);
        assert!(sides.takes(3.0) && !sides.takes(2.0) && !sides.takes(4.5) && !sides.takes(f64::NAN));
        assert!(Number::angle(None).takes(-90.5) && !Number::length(None).takes(-1.0));
    }
}
