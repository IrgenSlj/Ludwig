//! What the tool in hand is set to (V150, T2): by Tab, by a number field or by a word in the command line. The tool
//! takes all three the same way ([`Act`]); what it says of itself ([`Talk`]) names what can be set. A setting is kept
//! as last chosen, for the next time the command starts and from one visit to the next.

use super::line::Told;
use super::{Cx, Pad, PadError};
use crate::taps::Pointer;
use crate::tool::talk::{Number, Setting, Talk, UNSHIFT, Unit, Val, Where};
use crate::tool::{Act, Aim, Outcome};
use ludwig_book::json::{self, Error, Fields, FromJson, Out, ToJson, Value};
use ludwig_book::measure::{Worked, worked_out};

/// One setting of one command, as last chosen.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    /// The catalogue's entry.
    pub tool: String,
    /// The setting, by name.
    pub name: String,
    pub to: To,
}

#[derive(Clone, Debug, PartialEq)]
pub enum To {
    Is(bool),
    Way(String),
    Number(f64),
}

impl To {
    /// What is kept of a setting. What the pointer says while nothing is typed, one of the book's own things and what
    /// belongs to the line in progress are for this time alone.
    fn of(value: &Val) -> Option<Self> {
        match value {
            Val::Is(on) => Some(Self::Is(*on)),
            Val::Way(on, ways) => Some(Self::Way((*ways.get(*on)?).to_owned())),
            Val::Number(Number { now, pointer: false, in_book: false, .. }) => now.map(Self::Number),
            Val::Number(_) | Val::Of(..) | Val::Now(_) | Val::Does => None,
        }
    }
}

impl ToJson for Kept {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("tool", &self.tool).field("name", &self.name);
        match &self.to {
            To::Is(on) => o.field("is", on),
            To::Way(way) => o.field("way", way),
            To::Number(n) => o.field("number", n),
        };
    }
}

impl FromJson for Kept {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let to = match (f.opt("is")?, f.opt("way")?) {
            (Some(on), _) => To::Is(on),
            (_, Some(way)) => To::Way(way),
            _ => To::Number(f.req("number")?),
        };
        Ok(Self { tool: f.req("tool")?, name: f.req("name")?, to })
    }
}

impl Pad {
    /// What the tool in hand says.
    pub(super) fn talk(&self) -> Talk {
        let touch = self.places.hand() == Pointer::Touch;
        if self.zoom_waiting() {
            return self.zoom_talk(touch);
        }
        if let Some(talk) = self.look_talk() {
            return if touch { talk.by_finger(false) } else { talk };
        }
        if let Some(wants) = self.layer_wants() {
            let talk = Talk::new(wants);
            return if touch { talk.by_finger(false) } else { talk };
        }
        let solids = self.in_space;
        let own = || self.tool.talk(&Where { book: &self.book, sheet: &self.sheet, solids, nib: self.nib() });
        let mut talk = self.names_there(self.offers_lock(self.offers_previous(own())));
        if let Some(once) = self.places.once {
            talk.wants = once.says().into();
        }
        if touch { talk.by_finger(self.shift) } else { talk }
    }

    /// Shift held for a finger lets go once the tool in hand has no more use for it.
    pub(super) fn shift_ends(&mut self) {
        if self.shift && !self.talk().taps.iter().any(|t| t.sends == UNSHIFT) {
            self.shift = false;
            self.changed.chrome = true;
        }
    }

    /// Passes a key or text on to the tool.
    pub(super) fn tell(&mut self, act: &Act) -> Outcome {
        let mut cx = Cx { aim: Aim::after(self.places.sight()), ..cx!(self, self.entry) };
        self.tool.act(act, &mut cx)
    }

    /// Keeps what the tool in hand is set to.
    pub(super) fn keep_settings(&mut self) {
        let tool = self.entry.id;
        for Setting { name, value, .. } in self.talk().settings {
            let Some(to) = To::of(&value) else { continue };
            match self.settings.iter_mut().find(|k| k.tool == tool && k.name == name) {
                Some(kept) => kept.to = to,
                None => self.settings.push(Kept { tool: tool.to_owned(), name: name.into_owned(), to }),
            }
        }
        self.changed.chrome = true;
    }

    /// Sets a tool just put in hand as it was last set: first its way, as the numbers to set are the way's own.
    pub(super) fn recall(&mut self) {
        for Setting { name, value, .. } in self.talk().settings {
            match (&value, self.last_set(&name)) {
                (Val::Is(on), Some(To::Is(to))) => self.turn(usize::from(*on), usize::from(to), 2),
                (Val::Way(on, ways), Some(To::Way(to))) => {
                    if let Some(way) = ways.iter().position(|w| *w == to) {
                        self.turn(*on, way, ways.len());
                    }
                }
                _ => {}
            }
        }
        self.recall_numbers();
    }

    /// The numbers of the way it is in, as last typed.
    pub(super) fn recall_numbers(&mut self) {
        let talk = self.talk();
        for (i, Setting { name, value, .. }) in talk.settings.iter().enumerate() {
            if let (Val::Number(now), Some(To::Number(n))) = (value, self.last_set(name))
                && !now.in_book
                && now.takes(n)
            {
                self.type_number(i, Some(n));
            }
        }
    }

    fn last_set(&self, name: &str) -> Option<To> {
        self.settings.iter().find(|k| k.tool == self.entry.id && k.name == name).map(|k| k.to.clone())
    }

    /// Tab, as often as it takes from one way to another.
    fn turn(&mut self, on: usize, to: usize, ways: usize) {
        for _ in 0..(to + ways - on) % ways {
            let out = self.tell(&Act::Cycle);
            self.apply(out);
        }
    }

    /// Puts a tool in hand with the one of the project's own things that has this name.
    pub(super) fn pick_of(&mut self, tool: &str, of: &str) -> Result<(), PadError> {
        if self.entry.id != tool {
            self.pick(tool)?;
        }
        for Setting { value, .. } in self.talk().settings {
            if let Val::Of(on, names) = value
                && let Some(to) = names.iter().position(|name| name == of)
            {
                self.turn(on, to, names.len());
            }
        }
        Ok(())
    }

    /// Types a number for a setting, or none. A tool that has several takes them all, in their order.
    pub(super) fn type_number(&mut self, at: usize, n: Option<f64>) {
        let numbers = self.talk().settings.into_iter().enumerate().filter_map(|(i, s)| match s.value {
            Val::Number(number) => Some(if i == at { n } else { number.now }),
            _ => None,
        });
        let numbers: Vec<Option<f64>> = numbers.collect();
        let text = if numbers.len() == 1 { n.map(digits).unwrap_or_default() } else { json::to_string(&numbers) };
        let out = self.tell(&Act::Text { text, width: None });
        self.apply(out);
    }

    /// Takes a word or a number typed for the tool in hand and says what it is set to now; `None` where it means
    /// nothing to the tool. A number's name alone asks for the number, and says nothing yet.
    pub(super) fn answered(&mut self, text: &str) -> Option<Told> {
        self.setting_answered(text).or_else(|| self.value_typed(text))
    }

    fn setting_answered(&mut self, text: &str) -> Option<Told> {
        // A value of the pen was asked for: the number is not the command's.
        if self.line.asks.as_deref().is_some_and(|name| ludwig_ops::values::find(name).is_some()) {
            return None;
        }
        let talk = self.talk();
        // A scale is typed as it is written, 1:50, or by its number alone.
        let scale = text.strip_prefix("1:");
        if let Some(n) = worked_out(scale.unwrap_or(text)) {
            let asked = self.line.asks.take();
            if asked.is_none() && scale.is_none() {
                return Some(self.lone(n));
            }
            let fits = |v: &Val| matches!(v, Val::Number(n) if scale.is_none() || n.unit == Unit::Scale);
            let i = talk
                .settings
                .iter()
                .position(|s| asked.as_ref().is_none_or(|name| s.name == *name) && fits(&s.value))?;
            let told = self.set_number(&talk, i, n);
            if told.is_err() {
                self.line.asks = asked; // it is asked for still
            }
            return Some(told);
        }
        // A name and its number at once: r20, radius=20.
        let word: String = text.chars().take_while(|c| !matches!(c, '0'..='9' | '.' | '-' | '+' | '=' | ':')).collect();
        let rest: String =
            text.chars().skip(word.chars().count()).skip_while(|c| matches!(c, '=' | ':' | ' ')).collect();
        let (i, way) = talk.find(if rest.is_empty() { text } else { &word })?;
        let Setting { name, value, .. } = &talk.settings[i];
        self.line.asks = None;
        match (value, way) {
            (Val::Number(_), _) if rest.is_empty() => {
                self.line.asks = Some(name.clone());
                return Some(Ok(String::new()));
            }
            (Val::Number(_), _) => return worked_out(&rest).map(|n| self.set_number(&talk, i, n)),
            (Val::Does, _) => {
                let before = self.last_notice();
                self.act(&Act::Close);
                return Some(self.done(name, before));
            }
            (Val::Is(_) | Val::Now(_), _) => self.turn(0, 1, 2),
            (Val::Way(on, ways), way) => self.turn(*on, way.unwrap_or((on + 1) % ways.len()), ways.len()),
            (Val::Of(on, names), way) => self.turn(*on, way.unwrap_or((on + 1) % names.len()), names.len()),
        }
        self.keep_settings();
        // Another way of working has settings of its own, so it may stand elsewhere among them.
        let now = self.talk().settings.iter().position(|s| s.name == *name);
        Some(Ok(self.set_to(now.unwrap_or(i))))
    }

    /// Sets a number and says what it is now, or why it cannot be that.
    pub(super) fn set_number(&mut self, talk: &Talk, i: usize, Worked { n, length }: Worked) -> Told {
        let Setting { name, value: Val::Number(number), .. } = &talk.settings[i] else { return Ok(String::new()) };
        if number.takes(n) && (!length || number.unit == Unit::Length) {
            self.type_number(i, Some(n));
            let now = self.talk().settings.get(i).map(|s| s.value.clone());
            if matches!(now, Some(Val::Number(now)) if now.now == Some(n)) {
                self.line.counted = Some(name.clone());
                self.keep_settings();
                return Ok(self.set_to(i));
            }
            // The tool has bounds of its own: it goes on with the number it had.
            if number.now.is_some() {
                self.type_number(i, number.now);
            }
            return Err(format!("{name} cannot be {}.", digits(n)));
        }
        if number.above && number.least == Some(n) {
            return Err(format!("{name} cannot be {}.", digits(n)));
        }
        let whole = if number.unit == Unit::Count { "whole " } else { "" };
        let least = number.least.map(|l| format!(" from {} up", digits(l))).unwrap_or_default();
        Err(format!("{name}: a {whole}number{least}."))
    }

    /// What a setting of the tool in hand is now, in words.
    pub(super) fn set_to(&self, i: usize) -> String {
        let talk = self.talk();
        let Some(Setting { name, value, .. }) = talk.settings.get(i) else { return String::new() };
        match value {
            Val::Is(on) | Val::Now(on) => format!("{name}: {}", if *on { "yes" } else { "no" }),
            Val::Way(on, ways) => ways.get(*on).map_or(String::new(), |w| (*w).to_owned()),
            Val::Of(on, names) => names.get(*on).cloned().unwrap_or_default(),
            Val::Number(Number { now: None, .. }) => name.to_string(),
            Val::Number(Number { now: Some(n), unit: Unit::Scale, .. }) => format!("{name} 1:{}", digits(*n)),
            Val::Number(Number { now: Some(n), .. }) => format!("{name} {}", digits(*n)),
            Val::Does => name.to_string(),
        }
    }
}

/// A number as a person writes it, a whole one without a point.
pub(super) fn digits(n: f64) -> String {
    let text = json::to_string(&n);
    text.strip_suffix(".0").map(str::to_owned).unwrap_or(text)
}

#[cfg(test)]
mod tests {
    use ludwig_book::measure::number;

    #[test]
    fn a_number_is_read_as_a_person_types_it() {
        let read = ["20", "-5", "+5", ".5", "-.5", "2.50"].map(number);
        assert_eq!(read, [Some(20.0), Some(-5.0), Some(5.0), Some(0.5), Some(-0.5), Some(2.5)]);
        assert_eq!(["", "l", "3,5", "--5", "1 2", "."].map(number), [None; 6]);
    }
}
