//! One command, declared once.

use crate::modes::Mode;

/// How a command lives once started (`docs/COMMANDS.md` "Lifecycle").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Life {
    /// Runs once and may ask for points. Enter finishes it as one undo step; Esc cancels it and the document stays
    /// byte-identical; a new command finishes it first. Then the tool in hand is back.
    Operator,
    /// Stays in hand across gestures. Enter keeps what is in progress, Esc drops it; a new tool keeps it, then
    /// takes over.
    Tool,
    /// Lays an instrument that outlives the command. Esc while it is current removes it; Enter or a new command
    /// leaves it out. The tool in hand stays in hand.
    Aid,
    /// Done at once: nothing in progress, and the current command stays current.
    Instant,
}

/// What kind of action a command is. The icon's colour says it, the same in every group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Look, navigate, measure.
    Look,
    /// Draw a line or a mark.
    Draw,
    /// Make or cut a solid; site and building.
    Make,
    /// Change what is there, or accept it.
    Change,
    /// Files, history, settings.
    File,
}

/// Where a command sits in a palette or a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    View,
    Sketch,
    Solid,
    Change,
    Building,
    Check,
    Document,
    Media,
    Instrument,
    Note,
    Sheet,
}

/// Which view a command can be used in. It works in the one in hand, a drawing or 3D (V428); what cannot says why, and the hand is
/// brought to a view that it can be used in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Seen {
    #[default]
    Anywhere,
    /// On a drawing alone, never in 3D: the reason, as it goes on from the command's name.
    Flat(&'static str),
    /// On a floor plan, from a drawing or in 3D, never on an upright view.
    Plan(&'static str),
}

/// What a command needs before it starts; a host refuses it, with the reason, until it holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Needs {
    /// It changes the active sheet or model, so it waits while that is hidden or locked.
    pub writable: bool,
    /// It reads real lengths, so it waits where the sheet is not to scale.
    pub scale: bool,
    /// It acts on the selection.
    pub selection: bool,
    pub seen: Seen,
    /// Its places lie on the drawing in hand: in 3D too none of them has a height.
    pub low: bool,
}

impl Needs {
    pub const NONE: Needs = Needs { writable: false, scale: false, selection: false, seen: Seen::Anywhere, low: false };
    pub const WRITE: Needs = Needs { writable: true, ..Needs::NONE };
    pub const SCALE: Needs = Needs { scale: true, ..Needs::NONE };
    pub const SELECTION: Needs = Needs { writable: true, selection: true, ..Needs::NONE };
}

/// A key that starts a command.
///
/// `key` is the key as the platform names it, letters in lower case (`"z"`, `"0"`, `"+"`, `"Delete"`, `"Tab"`).
/// `primary` is Ctrl, or Cmd on a Mac. A typed character (`"+"`, `"="`) already says whether Shift was down, so
/// `shift` is read only for letters and named keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub key: &'static str,
    pub primary: bool,
    pub shift: bool,
    /// With Alt, Option on a Mac: a digit alone, as what it types there differs from keyboard to keyboard.
    pub alt: bool,
    /// Only while the drawing area has the focus, not a field or a button.
    pub canvas: bool,
    /// The modes it acts in, of those its row runs in; empty for all of them.
    pub modes: &'static [Mode],
    /// Works on the line in hand: it acts only while there is one, and goes before a key that starts a command.
    pub in_hand: bool,
}

impl Key {
    /// A plain key, on the drawing area.
    pub const fn canvas(key: &'static str) -> Key {
        Key { key, primary: false, shift: false, alt: false, canvas: true, modes: &[], in_hand: false }
    }

    /// Shift and the key, on the drawing area.
    pub const fn canvas_shift(key: &'static str) -> Key {
        Key { shift: true, ..Key::canvas(key) }
    }

    /// Alt and a digit, on the drawing area.
    pub const fn canvas_alt(key: &'static str) -> Key {
        Key { alt: true, ..Key::canvas(key) }
    }

    /// A key that is no letter, such as `F8`, anywhere.
    pub const fn anywhere(key: &'static str) -> Key {
        Key { canvas: false, ..Key::canvas(key) }
    }

    /// Ctrl (Cmd) and the key, anywhere.
    pub const fn primary(key: &'static str) -> Key {
        Key { primary: true, canvas: false, ..Key::canvas(key) }
    }

    /// Ctrl (Cmd), Shift and the key, anywhere.
    pub const fn primary_shift(key: &'static str) -> Key {
        Key { shift: true, ..Key::primary(key) }
    }

    /// The key in these modes alone, as another command has it in the row's others.
    pub const fn only(self, modes: &'static [Mode]) -> Key {
        Key { modes, ..self }
    }

    /// The key only while a line is being drawn that it works on.
    pub const fn in_hand(self) -> Key {
        Key { in_hand: true, ..self }
    }

    /// Whether it acts in a mode where its row runs.
    pub fn acts_in(&self, mode: Mode) -> bool {
        self.modes.is_empty() || self.modes.contains(&mode)
    }

    /// The key as a person reads it: `Shift L`, `Ctrl Shift Z`.
    pub fn label(&self) -> String {
        let shift = if self.shift && Self::shift_counts(self.key) { "Shift " } else { "" };
        let ctrl = if self.primary { "Ctrl " } else { "" };
        let key = if self.key.len() > 1 { self.key.into() } else { self.key.to_ascii_uppercase() };
        let alt = if self.alt { "Alt " } else { "" };
        format!("{ctrl}{alt}{shift}{key}")
    }

    /// Whether Shift is part of this key: letters and named keys, not typed characters.
    fn shift_counts(key: &str) -> bool {
        key.len() > 1 || key.bytes().all(|b| b.is_ascii_alphabetic())
    }

    /// The key as one chord string, `primary+shift+z`, the form keymaps and docs write. Both programs' clients
    /// build the same string from a key event, so a lookup is all they do.
    pub fn chord(&self) -> String {
        let mut s = String::new();
        if self.primary {
            s.push_str("primary+");
        }
        if self.alt {
            s.push_str("alt+");
        }
        if self.shift && Self::shift_counts(self.key) {
            s.push_str("shift+");
        }
        s.push_str(&self.key.to_ascii_lowercase());
        s
    }
}

/// One command.
#[derive(Clone, Copy, Debug)]
pub struct CommandSpec {
    /// Stable, in snake case: commands, settings, keymaps and the agent use it. A command's icon has its id.
    pub id: &'static str,
    pub name: &'static str,
    pub family: Family,
    pub tone: Tone,
    pub life: Life,
    /// Typed at the command line, upper case; empty for none.
    pub alias: &'static str,
    /// Its other names and everyday words for it, with spaces between. [`crate::table::search`] finds it by them, and one that no
    /// other row has runs it ([`crate::table::known_as`]).
    pub words: &'static str,
    /// The default keys.
    pub keys: &'static [Key],
    /// The commands in the other program with the same intent and that program's own result (a hand mark in
    /// the pad, an exact entity in Ludwig).
    pub pair: &'static [&'static str],
    pub needs: Needs,
}

/// A command is its id.
impl PartialEq for CommandSpec {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for CommandSpec {}

impl CommandSpec {
    /// A command with no alias, keys, pair or needs.
    pub const fn new(id: &'static str, name: &'static str, family: Family, tone: Tone, life: Life) -> Self {
        Self { id, name, family, tone, life, alias: "", words: "", keys: &[], pair: &[], needs: Needs::NONE }
    }

    pub const fn alias(self, alias: &'static str) -> Self {
        Self { alias, ..self }
    }

    pub const fn words(self, words: &'static str) -> Self {
        Self { words, ..self }
    }

    pub const fn keys(self, keys: &'static [Key]) -> Self {
        Self { keys, ..self }
    }

    pub const fn pair(self, pair: &'static [&'static str]) -> Self {
        Self { pair, ..self }
    }

    pub const fn needs(self, needs: Needs) -> Self {
        Self { needs, ..self }
    }

    /// It cannot be used in 3D, for this reason.
    pub const fn flat(self, why: &'static str) -> Self {
        Self { needs: Needs { seen: Seen::Flat(why), ..self.needs }, ..self }
    }

    /// None of its places has a height.
    pub const fn low(self) -> Self {
        Self { needs: Needs { low: true, ..self.needs }, ..self }
    }

    /// It is made on a floor plan, for this reason.
    pub const fn on_a_plan(self, why: &'static str) -> Self {
        Self { needs: Needs { seen: Seen::Plan(why), ..self.needs }, ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::Key;

    #[test]
    fn chords_read_shift_only_where_it_is_not_in_the_character() {
        assert_eq!(Key::primary_shift("z").chord(), "primary+shift+z");
        assert_eq!(Key::canvas("Delete").chord(), "delete");
        assert_eq!(Key { shift: true, ..Key::canvas("+") }.chord(), "+");
        assert_eq!(Key { shift: true, ..Key::canvas("Tab") }.chord(), "shift+tab");
        assert_eq!((Key::canvas_alt("4").chord(), Key::canvas_alt("4").label()), ("alt+4".into(), "Alt 4".into()));
    }
}
