//! What is hidden, faint or locked (2.62): one function for layers and for things, by hand and by call. A mark also remembers what
//! it was before one or some of its kind were set alone, and how deep that was. So going back brings each to what it was, one
//! alone inside another goes back one at a time, and undo, save and reopening lose none of it, for it lies on the thing itself.

mod layers;
mod own;
mod things;

pub use own::{LeftOut, Marked, is_own};
pub use things::Chosen;

use crate::json::{Error, Fields, FromJson, Obj, Out, ToJson, Value};

/// How a thing or a layer shows, and whether it can be changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Off {
    pub hidden: bool,
    /// Drawn thin, as a guide: a hand goes past it.
    pub faded: bool,
    /// Shown, but not changed.
    pub locked: bool,
}

/// What it was before others, or it, were set alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Before {
    /// How many were alone then, that one with them: 1 for the first.
    pub at: u32,
    pub off: Off,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mark {
    pub off: Off,
    /// The deepest last; none once a hand changed it since.
    pub was: Vec<Before>,
}

/// What becomes of the others where some are set alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Others {
    Hidden,
    Faded,
    Locked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Hide,
    Lock,
    /// Shown, and not faint.
    Show,
    Unlock,
    /// Shown and unlocked.
    Free,
    /// Those picked are seen, and of all the others that were becomes this.
    Alone(Others),
    /// All are as they were before the last were set alone.
    Back,
    /// What is hidden is shown, and what is shown is hidden.
    SwapHidden,
    /// The same of what is locked.
    SwapLocked,
}

/// How many are set alone, one inside the other.
pub fn depth<'a>(marks: impl IntoIterator<Item = &'a Mark>) -> u32 {
    marks.into_iter().filter_map(|m| m.was.last()).map(|b| b.at).max().unwrap_or(0)
}

/// Does it to all of a kind, each with whether it is picked. `Back` and the two that swap ask nothing of what is picked.
pub fn act(marks: &mut [(Mark, bool)], act: Act) {
    let deep = depth(marks.iter().map(|(m, _)| m));
    for (mark, picked) in marks {
        let picked = *picked;
        let now = mark.off;
        let to = match act {
            Act::Back => {
                if let Some(before) = mark.was.pop_if(|b| b.at == deep) {
                    mark.off = before.off;
                }
                continue;
            }
            Act::Hide if picked => Off { hidden: true, ..now },
            Act::Lock if picked => Off { locked: true, ..now },
            Act::Show if picked => Off { hidden: false, faded: false, ..now },
            Act::Unlock if picked => Off { locked: false, ..now },
            Act::Free if picked => Off::default(),
            Act::SwapHidden => Off { hidden: !now.hidden, ..now },
            Act::SwapLocked => Off { locked: !now.locked, ..now },
            Act::Alone(_) if picked => Off { hidden: false, faded: false, ..now },
            // What was hidden before is no matter of this.
            Act::Alone(_) if now.hidden => now,
            Act::Alone(Others::Hidden) => Off { hidden: true, ..now },
            Act::Alone(Others::Faded) => Off { faded: true, ..now },
            Act::Alone(Others::Locked) => Off { locked: true, ..now },
            _ => now,
        };
        mark.off = to;
        match act {
            Act::Alone(_) if to == now => {}
            Act::Alone(_) => mark.was.push(Before { at: deep + 1, off: now }),
            Act::SwapHidden | Act::SwapLocked => mark.was.clear(),
            _ if picked => mark.holds(act),
            _ => {}
        }
    }
}

impl Mark {
    /// Nothing is said of it, as of nearly all.
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }

    /// What a hand says of it holds from now on, also where it was so already and once the others are back. Of what it says nothing of,
    /// going back still brings what was: to unlock all leaves it known which are hidden only for now.
    fn holds(&mut self, said: Act) {
        let Off { hidden, faded, locked } = self.off;
        for Before { off, .. } in &mut self.was {
            if matches!(said, Act::Hide | Act::Show | Act::Free) {
                (off.hidden, off.faded) = (hidden, faded);
            }
            if matches!(said, Act::Lock | Act::Unlock | Act::Free) {
                off.locked = locked;
            }
        }
        if self.was.iter().all(|b| b.off == self.off) {
            self.was.clear();
        }
    }

    /// Its fields beside those of the thing it lies on, each where it says something.
    pub(crate) fn fields(&self, o: &mut Obj<'_>) {
        self.off.fields(o);
        o.field_if(!self.was.is_empty(), "was", &self.was);
    }

    pub(crate) fn of(f: &Fields) -> Result<Self, Error> {
        Ok(Self { off: Off::of(f)?, was: f.or("was", Vec::new())? })
    }

    /// This mark where another one stood: a change by hand that says nothing of what was before forgets it.
    pub fn over(mut self, old: &Mark) -> Mark {
        if self.off != old.off && self.was == old.was {
            self.was.clear();
        }
        self
    }
}

impl Off {
    /// Its fields, each where it is so.
    pub(crate) fn fields(&self, o: &mut Obj<'_>) {
        let Self { hidden, faded, locked } = self;
        o.field_if(*hidden, "hidden", hidden).field_if(*faded, "faded", faded).field_if(*locked, "locked", locked);
    }

    pub(crate) fn of(f: &Fields) -> Result<Self, Error> {
        Ok(Self { hidden: f.or("hidden", false)?, faded: f.or("faded", false)?, locked: f.or("locked", false)? })
    }
}

/// `{"at": 1, "locked": true}`.
impl ToJson for Before {
    fn write(&self, out: &mut Out) {
        self.off.fields(out.obj().field("at", &self.at));
    }
}

impl FromJson for Before {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { at: f.req("at")?, off: Off::of(&f)? })
    }
}
