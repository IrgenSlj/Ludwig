//! The window at the pointer is the person's own (V402): in each mode it has the commands they put in it, in place of the usual
//! ones, and while a tool looks for a place it has the snaps in place of commands. A snap pressed there holds for one place: a press
//! with nothing of that kind near takes none, and what is on in Assist stays as it is.

use super::assist::{SignView, signs};
use super::command::PadError;
use super::{Pad, places::Once};
use crate::gesture::Point;
use crate::tool::{Assist, Event, SIGNS};
use ludwig_book::json::{Error, Fields, FromJson, Out, ToJson, Value};
use ludwig_ops::modes::{self, Mode};
use ludwig_ops::{CommandSpec, REST};
use ludwig_plane::snap::Kinds;

/// The most commands of one's own in a mode: six rows of pictures, the usual ones fill four.
const MOST: usize = 36;

/// What the window has in one mode, by the ids of the commands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnKeys {
    pub mode: String,
    pub rows: Vec<String>,
}

impl ToJson for OwnKeys {
    fn write(&self, out: &mut Out) {
        out.obj().field("mode", &self.mode).field("rows", &self.rows);
    }
}

impl FromJson for OwnKeys {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { mode: f.req("mode")?, rows: f.or("rows", Vec::new())? })
    }
}

impl Once {
    /// Assist for the one place: this kind of snap and nothing else that draws it aside.
    pub(super) fn assist(self, now: Assist) -> Assist {
        let kinds = self.0.map_or(Kinds::NONE, Kinds::only);
        Assist { ortho: false, polar: false, osnap: self.0.is_some(), kinds, ..now }
    }

    /// What it says till the place is taken.
    pub(super) fn says(self) -> String {
        let name = SIGNS.iter().find(|s| Some(s.kind) == self.0).map_or("No snap", |s| s.name);
        format!("{name} for the next place · Esc lets it go")
    }
}

impl Pad {
    /// What the window has in this mode.
    pub(super) fn at_wheel(&self, mode: Mode) -> Vec<&'static CommandSpec> {
        let own = self.own_keys.iter().find(|o| o.mode == mode.id());
        own.map_or_else(
            || modes::usual(mode).to_vec(),
            |o| o.rows.iter().filter_map(|id| ludwig_ops::table::find(id)).collect(),
        )
    }

    /// Whether the person changed what it has here.
    pub(super) fn has_own_keys(&self) -> bool {
        self.own_keys.iter().any(|o| o.mode == self.mode.id())
    }

    /// Puts a command in the window of this mode, as its last, or takes it out; without one the usual ones are back.
    pub(super) fn own_key(&mut self, id: Option<&str>, on: bool) -> Result<(), PadError> {
        let mode = self.mode.id().to_owned();
        let mut rows: Vec<String> = self.at_wheel(self.mode).iter().map(|c| c.id.to_owned()).collect();
        if let Some(id) = id {
            let has = rows.iter().any(|row| row == id);
            rows.retain(|row| on || row != id);
            if on && !has {
                let there = ludwig_ops::table::find(id).filter(|row| self.runs(row));
                let row = there.ok_or(PadError::Invalid("no such command in this mode"))?;
                if rows.len() >= MOST {
                    return Err(PadError::Invalid("the window holds 36 commands: take one out first"));
                }
                rows.push(row.id.to_owned());
            }
        }
        self.own_keys.retain(|o| o.mode != mode);
        self.own_keys.extend(id.map(|_| OwnKeys { mode, rows }));
        self.changed.chrome = true;
        Ok(())
    }

    /// The snaps, while the tool in hand looks for a place.
    pub(super) fn offers_snaps(&self) -> Vec<SignView> {
        if self.life.current() == REST || !self.places.looks() {
            return Vec::new();
        }
        signs()
    }

    /// The next place is of this kind, or drawn to nothing at all by `none`; without one, the snaps of Assist hold again.
    pub(super) fn snap_once(&mut self, kind: Option<&str>) -> Result<(), PadError> {
        self.places.once = match kind {
            None => None,
            Some("none") => Some(Once(None)),
            Some(id) => {
                let sign = SIGNS.iter().find(|s| s.id == id).ok_or(PadError::Invalid("no such kind of snap"))?;
                Some(Once(Some(sign.kind)))
            }
        };
        self.fits_end();
        self.changed.chrome = true;
        self.see_again();
        Ok(())
    }

    /// A press on a drawing with a snap asked for and nothing of that kind near: why it takes no place.
    pub(super) fn misses(&mut self, ev: &Event) -> Option<String> {
        let Once(Some(kind)) = self.places.once? else { return None };
        let p: Point = match *ev {
            Event::Begin { p, .. } | Event::End { p, tap: Some(_) } => p,
            _ => return None,
        };
        if !self.profile().on_drawing() {
            return None;
        }
        let out = self.run(Some(&Event::Hover { p }), crate::tool::Aim::default());
        self.apply(out);
        let name = SIGNS.iter().find(|s| s.kind == kind)?.name;
        (!self.places.drawn).then(|| format!("{name}: there is none near; Esc lets the snap go"))
    }
}
