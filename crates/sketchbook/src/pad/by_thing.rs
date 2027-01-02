//! Hide and lock for the things themselves, by hand (V555, V556): what is picked, or it asks as the layer commands do. In 3D and on a view of the
//! model they are of the model; on a drawing of one's own, of that alone ([`Book::mend_things`](ludwig_book::model::Book)).

use super::Pad;
use super::by_layer::Way;
use super::life::Instant;
use crate::tool::Things;
use ludwig_book::model::{PlaceId, SheetId};
use ludwig_book::off::{Act, Chosen, Others};
use ludwig_ops::table::ludwig as l;
use ludwig_ops::{CommandSpec, REST};

const HIDE: Act = Act::Hide;
const ALONE: Act = Act::Alone(Others::Hidden);
const FIXED: Act = Act::Alone(Others::Locked);

/// Beside those of layers.
pub(super) static BY_THING: &[Instant] = &[
    (&l::HIDE, Some(|p, _| p.by_thing(HIDE))),
    (&l::LOCK, Some(|p, _| p.by_thing(Act::Lock))),
    (&l::HIDE_OTHERS, Some(|p, _| p.by_thing(ALONE))),
    (&l::LOCK_OTHERS, Some(|p, _| p.by_thing(FIXED))),
    (&l::SHOW_SOME, Some(|p, _| p.by_thing(Act::Show))),
    (&l::UNLOCK_SOME, Some(|p, _| p.by_thing(Act::Unlock))),
    (&l::SWAP_HIDDEN, Some(|p, _| p.all_things(Act::SwapHidden))),
    (&l::SWAP_LOCKED, Some(|p, _| p.all_things(Act::SwapLocked))),
    (&l::SHOW_ALL, Some(|p, _| p.all_things(Act::Show))),
    (&l::UNLOCK_ALL, Some(|p, _| p.all_things(Act::Unlock))),
];

/// The command that does it to what is picked.
pub(super) fn row(act: Act) -> &'static CommandSpec {
    match act {
        Act::Lock => &l::LOCK,
        ALONE | Act::Alone(Others::Faded) => &l::HIDE_OTHERS,
        FIXED => &l::LOCK_OTHERS,
        Act::Show => &l::SHOW_SOME,
        Act::Unlock => &l::UNLOCK_SOME,
        _ => &l::HIDE,
    }
}

/// What a command of the window at the pointer does to what is picked, or to all.
pub(super) fn act(row: &CommandSpec) -> Option<Act> {
    let all = [
        (&l::HIDE, HIDE),
        (&l::LOCK, Act::Lock),
        (&l::SWAP_HIDDEN, Act::SwapHidden),
        (&l::SWAP_LOCKED, Act::SwapLocked),
        (&l::HIDE_OTHERS, ALONE),
        (&l::LOCK_OTHERS, FIXED),
        (&l::SHOW_ALL, Act::Show),
        (&l::UNLOCK_ALL, Act::Unlock),
    ];
    all.into_iter().find(|(of, _)| of.id == row.id).map(|(_, act)| act)
}

/// What it says while it waits.
pub(super) fn wants(act: Act) -> &'static str {
    match act {
        Act::Lock => "Pick what to lock · Enter locks · Esc cancels",
        ALONE | Act::Alone(Others::Faded) => "Pick what stays in sight · Enter goes on · Esc cancels",
        FIXED => "Pick what stays free · Enter goes on · Esc cancels",
        Act::Show => "This is hidden: pick what comes back · Enter shows it · Esc cancels",
        Act::Unlock => "All but what was locked is locked now: pick what is free again · Enter unlocks · Esc cancels",
        _ => "Pick what to hide · Enter hides · Esc cancels",
    }
}

fn count(n: usize) -> String {
    if n == 1 { "1 thing".into() } else { format!("{n} things") }
}

/// The marks turned about while it is picked what comes back ([`Pad::peeks`]), with the revision that this left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Peek {
    swap: Act,
    at: u64,
}

impl Pad {
    /// The drawing whose things are meant; in 3D, and by a sketch over none, those of the model.
    fn things_on(&self) -> Option<SheetId> {
        (!self.in_space).then(|| self.sheet.clone())
    }

    fn of_these(&self, things: &Things) -> Chosen {
        let mut all = Chosen::default();
        all.items.extend(things.items.iter().map(|id| (self.sheet.clone(), id.clone())));
        all.items.extend(things.away.iter().cloned());
        for (part, place) in &things.solids {
            let places = self.book.part(part).into_iter().flat_map(|p| p.def.places.iter()).map(|p| p.id);
            let meant = |id: &PlaceId| place.is_none_or(|one| one == *id);
            all.solids.extend(places.filter(meant).map(|id| (part.clone(), id)));
        }
        all
    }

    /// Does it as one step, and says so; whether it was not refused. What was so already is no step.
    fn mend_things(&mut self, what: Act, chosen: &Chosen, said: impl FnOnce() -> String, none: &str) -> bool {
        let edits = self.book.mend_things(self.things_on().as_ref(), what, chosen);
        if edits.is_empty() {
            self.report(none.into());
            return true;
        }
        self.put_down();
        if !self.commit(edits) {
            return false;
        }
        self.report(said());
        true
    }

    /// Whether it would change something: of all things what shows or unlocks, and what sets alone also where it brings back.
    pub(super) fn would(&self, act: Act, picked: &Things) -> bool {
        let on = self.things_on();
        let chosen = match act {
            // With nothing hidden it would hide all there is: that is no key to lie beside the others.
            Act::SwapHidden => return self.would(Act::Show, picked),
            Act::SwapLocked => return self.would(Act::Unlock, picked),
            Act::Show | Act::Unlock => self.book.all_things(on.as_ref()),
            Act::Alone(others) if picked.is_empty() => return self.book.things_alone(on.as_ref(), others),
            _ if picked.is_empty() => return false,
            _ => self.of_these(picked),
        };
        !self.book.mend_things(on.as_ref(), act, &chosen).is_empty()
    }

    fn by_thing(&mut self, act: Act) {
        let picked = self.held_things();
        if matches!(act, Act::Alone(_)) && picked.is_empty() && self.things_back() {
            return;
        }
        self.layer_ends();
        if self.life.current() != REST {
            let _ = self.rests();
        }
        match act {
            Act::Show => self.peeks(act, Act::SwapHidden, "nothing is hidden by itself"),
            Act::Unlock => self.peeks(act, Act::SwapLocked, "nothing is locked by itself"),
            _ if picked.is_empty() => self.layer_asks(Way::Things(act), None),
            _ => {
                self.of_things(act, &picked);
            }
        }
    }

    /// Does it to what is picked; whether it was done.
    pub(super) fn of_things(&mut self, act: Act, picked: &Things) -> bool {
        let chosen = self.of_these(picked);
        self.unpeeks();
        let (n, there) = (picked.len(), self.here_alone());
        let (said, none) = match act {
            Act::Lock => (format!("{} locked", count(n)), "It is locked already"),
            ALONE | Act::Alone(Others::Faded) => (
                format!("{} alone{there}, the others are hidden: the same again brings them back", count(n)),
                "No other is shown",
            ),
            FIXED => {
                (format!("{} free, the others are locked: the same again frees them", count(n)), "No other is free")
            }
            Act::Show => (format!("{} shown again", count(n)), "It is shown already"),
            Act::Unlock => (format!("{} free again", count(n)), "It is free already"),
            _ => (format!("{} hidden{there}", count(n)), "It is hidden already"),
        };
        if !self.mend_things(act, &chosen, || said, none) {
            return false;
        }
        if matches!(act, HIDE) {
            // Nothing that is out of sight stays picked.
            self.lit.clear();
            self.hold(Things::default());
        }
        true
    }

    /// Brings back what was before the last things were alone; whether some were.
    fn things_back(&mut self) -> bool {
        if self.book.things_deep(self.things_on().as_ref()) == 0 {
            return false;
        }
        self.layer_ends();
        self.mend_things(Act::Back, &Chosen::default(), || "The others are as they were".into(), "Nothing is otherwise")
    }

    /// Does it to all there are.
    fn all_things(&mut self, act: Act) {
        self.layer_ends();
        let chosen = match act {
            Act::Show | Act::Unlock => self.book.all_things(self.things_on().as_ref()),
            _ => Chosen::default(),
        };
        let off = |hidden| {
            let is = self.listed_layers().filter(|l| if hidden { self.layer_off(l) } else { l.def.locked }).count();
            match is {
                0 => String::new(),
                1 => "; one layer is not".into(),
                n => format!("; {n} layers are not"),
            }
        };
        let (said, none) = match act {
            Act::SwapHidden => {
                ("What was hidden is shown, and the rest is hidden".to_owned(), "There is nothing".to_owned())
            }
            Act::SwapLocked => ("What was locked is free, and the rest is locked".into(), "There is nothing".into()),
            Act::Unlock => {
                (format!("All things are free{}", off(false)), format!("Nothing is locked by itself{}", off(false)))
            }
            _ => (format!("All things are shown{}", off(true)), format!("Nothing is hidden by itself{}", off(true))),
        };
        self.mend_things(act, &chosen, || said, &none);
        if act == Act::SwapHidden {
            self.lit.clear();
            self.hold(Things::default());
        }
    }

    /// Shows what is hidden, or frees what is locked, and nothing else, to pick from. It is no step: that is what is done with it.
    fn peeks(&mut self, act: Act, swap: Act, none: &str) {
        let on = self.things_on();
        let some = match swap {
            Act::SwapHidden => Act::Show,
            _ => Act::Unlock,
        };
        if self.book.mend_things(on.as_ref(), some, &self.book.all_things(on.as_ref())).is_empty() {
            return self.refuse(none.into());
        }
        let edits = self.book.mend_things(on.as_ref(), swap, &Chosen::default());
        if !self.commit(edits) {
            return;
        }
        let peek = Peek { swap, at: self.revision() };
        self.layer_asks(Way::Things(act), None);
        self.peeked = Some(peek);
    }

    /// What was turned about to pick from is as it was.
    pub(super) fn unpeeks(&mut self) {
        let Some(Peek { swap, at }) = self.peeked.take() else { return };
        if self.revision() == at {
            self.unmakes();
        } else {
            // Something else was done meanwhile: that stays.
            let edits = self.book.mend_things(self.things_on().as_ref(), swap, &Chosen::default());
            self.commit(edits);
        }
    }
}
