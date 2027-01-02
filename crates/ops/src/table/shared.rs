//! Commands for both programs.

use crate::modes::Mode;
use crate::spec::{CommandSpec as C, Family as F, Key, Life as L, Needs, Tone as T};

pub static SELECT: C =
    C::new("select", "Select", F::View, T::Look, L::Tool).alias("SEL").keys(&[Key::canvas("v")]).needs(Needs::WRITE);
pub static PAN: C = C::new("pan", "Pan", F::View, T::Look, L::Tool).alias("PA").keys(&[Key::canvas_shift("p")]);
pub static ZOOM_FIT: C =
    C::new("zoom_fit", "Zoom fit", F::View, T::Look, L::Instant).alias("ZF").keys(&[Key::primary("0")]);
/// Typed, it waits for a letter, A, E, S, W, H or P, for those below, or for a window drawn by hand; with Enter it is what the
/// key Z does at once: the selection, or the extents (V423).
pub static ZOOM: C = C::new("zoom", "Zoom", F::View, T::Look, L::Instant).alias("Z");
/// All that is on the sheet, a page with its paper.
pub static ZOOM_ALL: C = C::new("zoom_all", "Zoom all", F::View, T::Look, L::Instant).alias("ZA");
/// All that is drawn, without the paper of a page.
pub static ZOOM_EXTENTS: C =
    C::new("zoom_extents", "Zoom extents", F::View, T::Look, L::Instant).alias("ZE").words("zoomextends");
/// What is selected in the window, or with nothing selected the extents.
pub static ZOOM_SELECTION: C = C::new("zoom_selection", "Zoom selection or extents", F::View, T::Look, L::Instant)
    .alias("ZS")
    .words("zoom selected show")
    .keys(&[Key::canvas("z")]);
/// The part of the drawing in a window drawn by hand, as large as it can be seen.
pub static ZOOM_WINDOW: C = C::new("zoom_window", "Zoom window", F::View, T::Look, L::Instant).alias("ZW");
/// The view a drawing opens with: what the person set, else a page whole, or the main drawing of a model.
pub static ZOOM_HOME: C = C::new("zoom_home", "Zoom home", F::View, T::Look, L::Instant).alias("ZH");
/// The view before this one, and again the one before that.
pub static ZOOM_PREVIOUS: C = C::new("zoom_previous", "Zoom previous", F::View, T::Look, L::Instant)
    .alias("ZP")
    .words("back last view before undo view undo zoom");
/// The view that Zoom previous left, and again the one after that.
pub static ZOOM_NEXT: C = C::new("zoom_next", "Zoom next", F::View, T::Look, L::Instant)
    .alias("ZN")
    .words("forward view after redo view redo zoom");
/// Keeps how the sheet stands now as the view it opens with and Zoom fit goes to; the same again lets it go.
pub static SET_HOME: C = C::new("set_home", "Set home view", F::View, T::Look, L::Instant)
    .alias("HV")
    .words("default start keep framing opening");
/// The whole screen, with the keys as they are in the window; Escape or the same command leaves it.
pub static FULL_SCREEN: C =
    C::new("full_screen", "Full screen", F::View, T::Look, L::Instant).keys(&[Key::canvas("f")]);
/// The sheet alone on the whole screen, every key out of sight; Escape or the same command brings them back.
pub static PRESENT: C = C::new("present", "Present", F::View, T::Look, L::Instant).keys(&[Key::canvas_shift("f")]);
pub static ZOOM_IN: C =
    C::new("zoom_in", "Zoom in", F::View, T::Look, L::Instant).keys(&[Key::canvas("="), Key::canvas("+")]);
pub static ZOOM_OUT: C = C::new("zoom_out", "Zoom out", F::View, T::Look, L::Instant).keys(&[Key::canvas("-")]);
pub static LINE: C = C::new("line", "Line", F::Sketch, T::Draw, L::Tool)
    .alias("L")
    .needs(Needs::WRITE)
    .keys(&[Key::canvas("l")])
    .words("segment stroke");
pub static TEXT: C = C::new("text", "Text", F::Note, T::Draw, L::Tool)
    .alias("T")
    .needs(Needs::WRITE)
    .keys(&[Key::canvas("t")])
    .words("write note words label title name lettering mtext")
    .flat(super::ludwig::TYPED);
/// Hatch a closed region: the pad's own light hatch by hand, Ludwig's section hatch from the material catalogue.
pub static HATCH: C = C::new("hatch", "Hatch", F::Sketch, T::Draw, L::Tool)
    .alias("H")
    .needs(Needs::WRITE)
    .keys(&[Key::canvas("h")])
    .words("fill pattern shade concrete brick wood insulation poche bhatch");
/// The pad's is plain: its number is the length where the sheet is to scale, else typed (G4).
pub static DIMENSION: C = C::new("dimension", "Dimension", F::Document, T::Draw, L::Tool)
    .alias("DIM")
    .needs(Needs::WRITE)
    .keys(&[Key::canvas("d")])
    .words("measure length size angle width d");
pub static MATCH: C = C::new("match", "Match properties", F::Change, T::Change, L::Tool)
    .alias("MA")
    .needs(Needs::WRITE)
    .keys(&[Key::canvas_shift("m")])
    .words("copy style properties paint same look matchprop");
pub static DELETE: C = C::new("delete", "Delete", F::Change, T::Change, L::Instant)
    .alias("E")
    .keys(&[Key::canvas("e").only(&[Mode::Design, Mode::Solid]), Key::canvas("Delete"), Key::canvas("Backspace")])
    .needs(Needs::SELECTION)
    .words("remove erase take away clear er del");
/// Ties what is selected, so that it is picked and moved as one, whatever layers it lies on.
pub static GROUP: C = C::new("group", "Group", F::Change, T::Change, L::Instant)
    .alias("GP")
    .keys(&[Key::primary("g").only(&[Mode::Sketch, Mode::Design])])
    .needs(Needs::SELECTION)
    .words("together bind")
    .low();
/// Dissolves the groups of what is selected.
pub static UNGROUP: C = C::new("ungroup", "Ungroup", F::Change, T::Change, L::Instant)
    .alias("UG")
    .keys(&[Key::primary_shift("g").only(&[Mode::Sketch, Mode::Design])])
    .needs(Needs::SELECTION)
    .words("separate release")
    .low();
/// Lays what is selected above everything else on its sheet.
pub static TO_FRONT: C = C::new("to_front", "Bring to front", F::Change, T::Change, L::Instant)
    .alias("BF")
    .needs(Needs::SELECTION)
    .words("raise above top over order");
/// Lays what is selected under everything else on its sheet.
pub static TO_BACK: C = C::new("to_back", "Send to back", F::Change, T::Change, L::Instant)
    .alias("BK")
    .needs(Needs::SELECTION)
    .words("lower below under behind bottom order");
pub static UNDO: C =
    C::new("undo", "Undo", F::Document, T::File, L::Instant).alias("U").keys(&[Key::primary("z"), Key::canvas("u")]);
pub static REDO: C =
    C::new("redo", "Redo", F::Document, T::File, L::Instant).keys(&[Key::primary_shift("z"), Key::primary("y")]);
pub static SAVE: C = C::new("save", "Save", F::Document, T::File, L::Instant)
    .words("keep store write file project backup")
    .keys(&[Key::primary("s")]);
pub static OPEN: C = C::new("open", "Open", F::Document, T::File, L::Instant).keys(&[Key::primary("o")]);
pub static IMPORT: C = C::new("import", "Import", F::Document, T::File, L::Operator).alias("IM");
pub static EXPORT: C = C::new("export", "Export", F::Document, T::File, L::Instant)
    .alias("EXP")
    .words("issue pdf print dxf svg step png picture send plot hand over");
/// A sheet's paper: resize or move it by hand, or set a format and scale by call.
pub static EDIT_PAPER: C = C::new("edit_paper", "Edit paper", F::Sheet, T::Change, L::Tool)
    .needs(Needs::WRITE)
    .words("size a4 a3 a1 landscape portrait sheet")
    .flat("changes a page");
pub static PRINT: C = C::new("print", "Print", F::Document, T::File, L::Operator);
pub static ASK: C = C::new("ask", "Ask", F::Document, T::File, L::Instant);

pub static ROWS: &[&C] = &[
    &SELECT,
    &PAN,
    &ZOOM_FIT,
    &ZOOM,
    &ZOOM_ALL,
    &ZOOM_EXTENTS,
    &ZOOM_SELECTION,
    &ZOOM_WINDOW,
    &ZOOM_HOME,
    &ZOOM_PREVIOUS,
    &ZOOM_NEXT,
    &SET_HOME,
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
    &TO_FRONT,
    &TO_BACK,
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
