//! Commands both programs host, or will.

use crate::spec::{CommandSpec as C, Family as F, Host::*, Key, Life as L, Needs, Tone as T};

pub static SELECT: C = C::new("select", "Select", F::View, T::Look, L::Tool)
    .alias("SEL")
    .keys(&[Key::canvas("v")])
    .pad(Built)
    .ludwig(Planned)
    .needs(Needs::WRITE);
pub static PAN: C = C::new("pan", "Pan", F::View, T::Look, L::Tool).alias("P").pad(Built).ludwig(Built);
pub static ZOOM_FIT: C = C::new("zoom_fit", "Zoom fit", F::View, T::Look, L::Instant)
    .alias("ZF")
    .keys(&[Key::primary("0")])
    .pad(Built)
    .ludwig(Built);
/// What is selected in the window, or with nothing selected all that is on the sheet.
pub static ZOOM_SELECTION: C =
    C::new("zoom_selection", "Show selection or all", F::View, T::Look, L::Instant).pad(Built).ludwig(Planned);
/// The whole screen, with the keys as they are in the window; Escape or the same command leaves it.
pub static FULL_SCREEN: C = C::new("full_screen", "Full screen", F::View, T::Look, L::Instant)
    .keys(&[Key::canvas("f")])
    .pad(Built)
    .ludwig(Planned);
/// The sheet alone on the whole screen, every key out of sight; Escape or the same command brings them back.
pub static PRESENT: C = C::new("present", "Present", F::View, T::Look, L::Instant)
    .keys(&[Key::canvas_shift("f")])
    .pad(Built)
    .ludwig(Planned);
pub static ZOOM_IN: C = C::new("zoom_in", "Zoom in", F::View, T::Look, L::Instant)
    .keys(&[Key::canvas("="), Key::canvas("+")])
    .pad(Built)
    .ludwig(Planned);
pub static ZOOM_OUT: C =
    C::new("zoom_out", "Zoom out", F::View, T::Look, L::Instant).keys(&[Key::canvas("-")]).pad(Built).ludwig(Planned);
pub static LINE: C =
    C::new("line", "Line", F::Sketch, T::Draw, L::Tool).alias("L").pad(Built).ludwig(Planned).needs(Needs::WRITE);
pub static TEXT: C =
    C::new("text", "Text", F::Note, T::Draw, L::Tool).alias("T").pad(Built).ludwig(Planned).needs(Needs::WRITE);
/// Hatch a closed region: the pad's own light hatch by hand, Ludwig's section hatch from the material catalogue.
pub static HATCH: C =
    C::new("hatch", "Hatch", F::Sketch, T::Draw, L::Tool).alias("H").pad(Built).ludwig(Built).needs(Needs::WRITE);
/// The pad's is plain: its number is the length where the sheet is to scale, else typed (G4).
pub static DIMENSION: C = C::new("dimension", "Dimension", F::Document, T::Draw, L::Tool)
    .alias("DIM")
    .pad(Built)
    .ludwig(Built)
    .needs(Needs::WRITE);
pub static MATCH: C = C::new("match", "Match properties", F::Change, T::Change, L::Tool)
    .alias("MA")
    .pad(Built)
    .ludwig(Planned)
    .needs(Needs::WRITE);
pub static DELETE: C = C::new("delete", "Delete", F::Change, T::Change, L::Instant)
    .alias("DEL")
    .keys(&[Key::canvas("Delete"), Key::canvas("Backspace")])
    .pad(Built)
    .ludwig(Planned)
    .needs(Needs::SELECTION);
/// Ties what is selected, so that it is picked and moved as one, whatever layers it lies on.
pub static GROUP: C = C::new("group", "Group", F::Change, T::Change, L::Instant)
    .alias("GP")
    .keys(&[Key::primary("g")])
    .pad(Built)
    .ludwig(Built)
    .needs(Needs::SELECTION);
/// Dissolves the groups of what is selected.
pub static UNGROUP: C = C::new("ungroup", "Ungroup", F::Change, T::Change, L::Instant)
    .alias("UG")
    .keys(&[Key::primary_shift("g")])
    .pad(Built)
    .ludwig(Built)
    .needs(Needs::SELECTION);
pub static UNDO: C = C::new("undo", "Undo", F::Document, T::File, L::Instant)
    .alias("U")
    .keys(&[Key::primary("z")])
    .pad(Built)
    .ludwig(Built);
pub static REDO: C = C::new("redo", "Redo", F::Document, T::File, L::Instant)
    .keys(&[Key::primary_shift("z"), Key::primary("y")])
    .pad(Built)
    .ludwig(Built);
pub static SAVE: C =
    C::new("save", "Save", F::Document, T::File, L::Instant).keys(&[Key::primary("s")]).pad(Built).ludwig(Built);
pub static OPEN: C =
    C::new("open", "Open", F::Document, T::File, L::Instant).keys(&[Key::primary("o")]).pad(Built).ludwig(Planned);
pub static IMPORT: C =
    C::new("import", "Import", F::Document, T::File, L::Operator).alias("IM").pad(Planned).ludwig(Planned);
pub static EXPORT: C =
    C::new("export", "Export", F::Document, T::File, L::Instant).alias("EX").pad(Planned).ludwig(Planned);
/// A sheet's paper: resize or move it by hand, or set a format and scale by call.
pub static EDIT_PAPER: C =
    C::new("edit_paper", "Edit paper", F::Sheet, T::Change, L::Tool).pad(Built).ludwig(Built).needs(Needs::WRITE);
pub static PRINT: C = C::new("print", "Print", F::Document, T::File, L::Operator).pad(Planned).ludwig(Planned);
pub static ASK: C = C::new("ask", "Ask", F::Document, T::File, L::Instant).pad(Planned).ludwig(Planned);

pub static ROWS: &[&C] = &[
    &SELECT,
    &PAN,
    &ZOOM_FIT,
    &ZOOM_SELECTION,
    &FULL_SCREEN,
    &PRESENT,
    &ZOOM_IN,
    &ZOOM_OUT,
    &LINE,
    &HATCH,
    &TEXT,
    &DIMENSION,
    &MATCH,
    &DELETE,
    &GROUP,
    &UNGROUP,
    &UNDO,
    &REDO,
    &SAVE,
    &OPEN,
    &IMPORT,
    &EXPORT,
    &EDIT_PAPER,
    &PRINT,
    &ASK,
];
