//! The settings by the rows of the one table (`ludwig_ops::settings`, V259): how each stands, what it becomes, and as it was at
//! first. A row says where its value stands in the record of what is kept, so no setting has code of its own here.

use super::prefs::{Prefs, Whole};
use super::summary::number;
use super::{Pad, PadError};
use crate::tool::talk::plain;
use ludwig_book::json::{self, FromJson, Out, ToJson, Value};
use ludwig_book::measure;
use ludwig_ops::settings::{Apart, Kind, SETTINGS, Setting, Who, find};

fn whole(of: &Prefs) -> Value {
    // What we write reads. `expect` would print the error, which weighs more than all of this.
    json::parse(&json::to_string(&Whole(of))).unwrap_or(Value::Null)
}

fn value(of: &Prefs, row: &Setting) -> Value {
    whole(of).at(row.at).cloned().unwrap_or(Value::Null)
}

/// `v` as the row reads it.
fn said(row: &Setting, v: &Value) -> String {
    match (row.kind, v) {
        (Kind::Number { apart: Some(Apart::None(word)), .. }, Value::Null) => word.into(),
        (Kind::Number { apart: Some(Apart::Zero(word)), .. }, v) if v.as_f64() == Some(0.0) => word.into(),
        (Kind::Switch, v) => if *v == Value::Bool(true) { "on" } else { "off" }.into(),
        (Kind::Choice(all), v) => {
            let one = all.iter().find(|(id, _)| Some(*id) == v.as_str());
            one.map_or("not chosen yet", |(_, reads)| reads).into()
        }
        (Kind::Step(_, unit) | Kind::Number { unit, .. }, v) => {
            let between = if matches!(unit, "°" | "%") { "" } else { " " };
            format!("{}{between}{unit}", number(v.as_f64().unwrap_or_default()))
        }
    }
}

/// What can be given.
fn takes(kind: Kind) -> String {
    match kind {
        Kind::Switch => "on or off".into(),
        Kind::Choice(all) => all.iter().map(|(_, reads)| *reads).collect::<Vec<_>>().join(", "),
        Kind::Step(all, unit) => {
            let all: Vec<_> = all.iter().map(|n| n.to_string()).collect();
            format!("{} {unit}", all.join(", "))
        }
        Kind::Number { low, high, unit, apart } => {
            let apart = apart.map(|(Apart::Zero(word) | Apart::None(word))| format!(", or {word}"));
            format!("{} to {} {unit}{}", number(low), number(high), apart.unwrap_or_default())
        }
    }
}

/// `text` as a value of the row.
fn read(kind: Kind, text: &str) -> Option<Value> {
    let (word, typed) = (plain(text), text.trim());
    let of =
        |unit: &str| measure::number(typed.strip_suffix(unit).unwrap_or(typed).trim_end()).filter(|n| n.is_finite());
    match kind {
        Kind::Switch => match word.as_str() {
            "on" | "true" | "yes" => Some(Value::Bool(true)),
            "off" | "false" | "no" => Some(Value::Bool(false)),
            _ => None,
        },
        Kind::Choice(all) => {
            let one = all.iter().find(|(id, reads)| [id, reads].iter().any(|one| plain(one) == word))?;
            Some(Value::Str(one.0.into()))
        }
        Kind::Step(all, unit) => {
            let n = of(unit)?;
            all.iter().find(|&&one| f64::from(one) == n).map(|&one| Value::Uint(one.into()))
        }
        Kind::Number { low, high, unit, apart } => match apart {
            Some(Apart::None(other)) if plain(other) == word => Some(Value::Null),
            Some(Apart::Zero(other)) if plain(other) == word => Some(Value::Uint(0)),
            Some(Apart::Zero(_)) if of(unit) == Some(0.0) => Some(Value::Uint(0)),
            _ => of(unit)
                .filter(|n| (low..=high).contains(n))
                .map(|n| if n.fract() == 0.0 { Value::Uint(n as u64) } else { Value::Float(n) }),
        },
    }
}

/// A setting as a program reads it: what it is, how it stands, whether that is still as at first, and whose it is.
pub(super) struct Row {
    of: &'static Setting,
    is: String,
    first: bool,
}

impl ToJson for Row {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("id", &self.of.id).field("name", &self.of.name).field("group", &self.of.group);
        o.field("about", &self.of.about).field("is", &self.is).field("takes", &takes(self.of.kind));
        o.field_if(!self.first, "changed", &true);
        o.field_if(self.of.who == Who::Person, "only_by", &"the person");
    }
}

impl Pad {
    /// What a program asks: every row, or the one it names, set first where it says to what. What is the person's alone it cannot
    /// set, and each change it makes is told in the command line.
    pub(super) fn settings_for(
        &mut self,
        id: Option<&str>,
        to: Option<&str>,
        reset: bool,
    ) -> Result<Vec<Row>, PadError> {
        let one = id.map(|id| find(id).ok_or_else(|| PadError::Setting(format!("no setting `{id}`")))).transpose()?;
        if to.is_some() || reset {
            let row = one.ok_or(PadError::Invalid("say the `id` of the setting"))?;
            if row.who == Who::Person {
                return Err(PadError::Setting(format!("`{}` is the person's alone to set", row.id)));
            }
            let said = self.set_setting(row, to.filter(|_| !reset)).map_err(PadError::Setting)?;
            self.line.say(false, format!("The assistant set: {said}"));
        }
        let (now, first) = (whole(&self.prefs()), whole(&Prefs::default()));
        let row = |of: &'static Setting| {
            let is = now.at(of.at).unwrap_or(&Value::Null);
            Row { of, is: said(of, is), first: now.at(of.at) == first.at(of.at) }
        };
        Ok(one.map_or_else(|| SETTINGS.iter().map(row).collect(), |one| vec![row(one)]))
    }

    /// Gives one setting the value that `text` says, or with none the value it had at first; says how it stands then.
    pub fn set_setting(&mut self, row: &Setting, text: Option<&str>) -> Result<String, String> {
        let to = match text {
            None => value(&Prefs::default(), row),
            Some(text) => read(row.kind, text).ok_or_else(|| format!("{}: {}.", row.name, takes(row.kind)))?,
        };
        let mut record = whole(&self.prefs());
        record.put(row.at, to);
        let prefs = Prefs::read(&record).map_err(|e| e.to_string())?;
        self.take_choices(&prefs);
        self.changed.chrome = true;
        self.see_again();
        Ok(self.setting_said(row))
    }

    pub fn setting_said(&self, row: &Setting) -> String {
        format!("{} {}", row.name, said(row, &value(&self.prefs(), row)))
    }

    /// The settings that are no longer as they were at first.
    pub fn settings_changed(&self) -> Vec<&'static Setting> {
        let (now, first) = (whole(&self.prefs()), whole(&Prefs::default()));
        SETTINGS.iter().filter(|s| now.at(s.at) != first.at(s.at)).collect()
    }

    /// `set double tap 500`, `set steady strokes` for how it stands, `set ortho reset`, and `set` alone for all that was changed.
    pub(super) fn setting_typed(&mut self, text: &str) -> Option<String> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let (first, words) = words.split_first()?;
        if plain(first) != "set" {
            return None;
        }
        if words.is_empty() {
            let all: Vec<_> = self.settings_changed().into_iter().map(|s| self.setting_said(s)).collect();
            return Some(if all.is_empty() { "Every setting is as at first.".into() } else { all.join(", ") });
        }
        // The longest name that the words begin with, for some begin alike.
        let (row, to) = (1..=words.len()).rev().find_map(|n| {
            let (name, to) = words.split_at(n);
            let name = plain(&name.concat());
            Some((SETTINGS.iter().find(|s| [s.id, s.name].map(plain).contains(&name))?, to.join(" ")))
        })?;
        Some(match to.as_str() {
            "" => format!("{}. {}: {}.", self.setting_said(row), row.about, takes(row.kind)),
            "reset" => self.set_setting(row, None).unwrap_or_else(|why| why),
            to => self.set_setting(row, Some(to)).unwrap_or_else(|why| why),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ludwig_ops::settings::KEPT;

    /// The places of every value in a record.
    fn places(v: &Value, at: &str, out: &mut Vec<String>) {
        match v {
            Value::Obj(fields) => fields.iter().for_each(|(key, v)| {
                let at = if at.is_empty() { key.to_string() } else { format!("{at}.{}", &**key) };
                places(v, &at, out);
            }),
            _ => out.push(at.into()),
        }
    }

    #[test]
    fn every_value_kept_has_a_row_or_its_reason() {
        let mut all = Vec::new();
        places(&whole(&Prefs::default()), "", &mut all);
        let under = |place: &str, of: &str| place == of || place.strip_prefix(of).is_some_and(|r| r.starts_with('.'));
        for place in &all {
            let rows = SETTINGS.iter().filter(|s| s.at == place).count();
            let reasons = KEPT.iter().filter(|(at, _)| under(place, at)).count();
            assert_eq!(rows + reasons, 1, "`{place}` needs one row in `ludwig_ops::settings`, or one reason there");
        }
        for s in SETTINGS {
            assert!(all.iter().any(|p| p == s.at), "`{}` stands nowhere: {}", s.id, s.at);
        }
        for (at, _) in KEPT {
            assert!(all.iter().any(|p| under(p, at)), "`{at}` is kept no more");
        }
    }
}
