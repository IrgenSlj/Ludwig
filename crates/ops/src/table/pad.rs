//! Commands only the pad hosts: the hand on paper, its media and instruments, notes.

use crate::spec::{CommandSpec as C, Family as F, Host::*, Key, Life as L, Needs, Tone as T};

/// A pad tool that marks the sheet.
const fn hand(id: &'static str, name: &'static str, family: F) -> C {
    C::new(id, name, family, T::Draw, L::Tool).pad(Built).needs(Needs::WRITE)
}

/// An instrument laid on the desk.
const fn instrument(id: &'static str, name: &'static str) -> C {
    C::new(id, name, F::Instrument, T::Look, L::Aid).pad(Built)
}

pub static FREE: C = hand("free", "Free line", F::Sketch);
pub static PENCIL: C = hand("pencil", "Pencil", F::Media);
pub static PEN: C = hand("pen", "Pen", F::Media);
pub static INK: C = hand("ink", "Technical pen", F::Media);
pub static BRUSH: C = hand("brush", "Brush", F::Media);
pub static MARKER: C = hand("marker", "Marker", F::Media);
pub static WATERCOLOUR: C = hand("watercolour", "Watercolour", F::Media).pad(Planned);
pub static ERASER: C = C::new("eraser", "Eraser", F::Change, T::Change, L::Tool).pad(Built).needs(Needs::WRITE);
pub static FILL: C = hand("fill", "Fill", F::Sketch).pair(&["hatch"]);
pub static COMPASS: C = hand("compass", "Compass", F::Instrument).pair(&["circle", "arc"]);

pub static RULE: C = instrument("rule", "Scale rule");
pub static SQUARE45: C = instrument("square45", "45° set square");
pub static SQUARE60: C = instrument("square60", "30/60° set square");
pub static HEAD: C = instrument("head", "Drafting head");
pub static PROTRACTOR: C = instrument("protractor", "Protractor");
pub static TEMPLATE: C = instrument("template", "Shape template").pair(&["rectangle"]);

pub static STICKY: C = hand("sticky", "Sticky note", F::Note);
pub static TAPE: C = hand("tape", "Paper tape", F::Note).pad(Planned);

/// Tab: the next of the items under the pointer.
pub static CYCLE: C =
    C::new("cycle", "Next under the pointer", F::View, T::Look, L::Instant).keys(&[Key::canvas("Tab")]).pad(Built);

pub static ROWS: &[&C] = &[
    &FREE,
    &PENCIL,
    &PEN,
    &INK,
    &BRUSH,
    &MARKER,
    &WATERCOLOUR,
    &ERASER,
    &FILL,
    &COMPASS,
    &RULE,
    &SQUARE45,
    &SQUARE60,
    &HEAD,
    &PROTRACTOR,
    &TEMPLATE,
    &STICKY,
    &TAPE,
    &CYCLE,
];
