//! Commands only the pad hosts: the hand on paper, its media and instruments, notes.

use crate::modes::Mode;
use crate::spec::{CommandSpec as C, Family as F, Key, Life as L, Needs, Tone as T};

/// What the hand draws has no place in the model.
const BY_HAND: &str = "is drawn by hand, on the paper";

/// A pad tool that marks the sheet.
const fn hand(id: &'static str, name: &'static str, family: F) -> C {
    C::new(id, name, family, T::Draw, L::Tool).needs(Needs::WRITE).flat(BY_HAND)
}

/// An instrument laid on the desk.
const fn instrument(id: &'static str, name: &'static str) -> C {
    C::new(id, name, F::Instrument, T::Look, L::Aid)
}

pub static FREE: C = hand("free", "Free line", F::Sketch).keys(&[Key::canvas_shift("l")]);
pub static PENCIL: C = hand("pencil", "Pencil", F::Media).keys(&[Key::canvas("n")]);
pub static PEN: C = hand("pen", "Pen", F::Media).keys(&[Key::canvas_shift("n")]);
pub static INK: C = hand("ink", "Technical pen", F::Media).keys(&[Key::canvas("i")]);
pub static BRUSH: C = hand("brush", "Brush", F::Media).keys(&[Key::canvas("b")]);
pub static MARKER: C = hand("marker", "Marker", F::Media).keys(&[Key::canvas_shift("b")]);
pub static CHALK: C = hand("chalk", "Chalk", F::Media);
pub static PASTEL: C = hand("pastel", "Pastel", F::Media);
pub static CHARCOAL: C = hand("charcoal", "Charcoal", F::Media);
pub static INK_WASH: C = hand("ink_wash", "Wash", F::Media);
pub static COFFEE: C = hand("coffee", "Coffee", F::Media);
pub static WATERCOLOUR: C = hand("watercolour", "Watercolour", F::Media);
pub static SPRAY: C = hand("spray", "Spray can", F::Media);
pub static OIL: C = hand("oil", "Oil paint", F::Media);
pub static ACRYLIC: C = hand("acrylic", "Acrylic", F::Media);
pub static KNIFE: C = hand("knife", "Palette knife", F::Media);
pub static HAIR: C = hand("hair", "Hair brush", F::Media);
pub static BRISTLE: C = hand("bristle", "Bristle brush", F::Media);
pub static ERASER: C = C::new("eraser", "Eraser", F::Change, T::Change, L::Tool)
    .keys(&[Key::canvas("e")])
    .needs(Needs::WRITE)
    .flat("rubs on the paper");
pub static COMPASS: C =
    hand("compass", "Compass", F::Instrument).pair(&["circle", "arc"]).keys(&[Key::canvas_shift("o")]);

pub static RULE: C = instrument("rule", "Scale rule").keys(&[Key::canvas_shift("r")]);
pub static SQUARE45: C = instrument("square45", "45° set square").keys(&[Key::canvas("s")]);
pub static SQUARE60: C = instrument("square60", "30/60° set square");
pub static HEAD: C = instrument("head", "Drafting head");
pub static PROTRACTOR: C = instrument("protractor", "Protractor");
pub static TEMPLATE: C = instrument("template", "Shape template").pair(&["rectangle"]);
pub static GLASSES: C = instrument("glasses", "Round glasses");
pub static COCKTAIL: C = instrument("cocktail", "Cocktail glass");

pub static STICKY: C = hand("sticky", "Sticky note", F::Note).keys(&[Key::canvas_shift("t")]);
pub static TAPE: C = hand("tape", "Paper tape", F::Note);
pub static STENCIL: C = hand("stencil", "Stencil", F::Note);

/// Tab: the next of the items under the pointer.
pub static CYCLE: C =
    C::new("cycle", "Next under the pointer", F::View, T::Look, L::Instant).keys(&[Key::canvas("Tab")]);

/// Shift Tab: the one before it again (V511).
pub static CYCLE_BACK: C = C::new("cycle_back", "Previous under the pointer", F::View, T::Look, L::Instant)
    .keys(&[Key { shift: true, ..Key::canvas("Tab") }]);

/// C: the line in progress runs back to its first point and ends, as in the common drafting programs (B25).
pub static CLOSE: C =
    C::new("close", "Close the line", F::Sketch, T::Draw, L::Instant).keys(&[Key::canvas("c").in_hand()]);

/// A drawing value set at once, by the key users know from the common design editors (A15).
const fn value(id: &'static str, name: &'static str, keys: &'static [Key]) -> C {
    C::new(id, name, F::Media, T::Draw, L::Instant).keys(keys)
}

/// X: the fill and the stroke trade colours.
pub static SWAP_COLOURS: C = value("swap_colours", "Swap fill and stroke", &[Key::canvas("x")]);
/// D, where the hand draws: the medium's own colour for both.
pub static DEFAULT_COLOURS: C =
    value("default_colours", "Default colours", &[Key::canvas_shift("d").only(&[Mode::Sketch])]);
/// /: no stroke.
pub static NO_STROKE: C = value("no_stroke", "No stroke", &[Key::canvas("/")]);
/// [ and ]: the size a stop down or up.
pub static SMALLER: C = value("smaller", "Smaller", &[Key::canvas("[")]);
pub static LARGER: C = value("larger", "Larger", &[Key::canvas("]")]);
/// Shift with [ and ] (the keys give { and }): the opacity a tenth down or up.
pub static FAINTER: C = value("fainter", "Fainter", &[Key::canvas("{")]);
pub static STRONGER: C = value("stronger", "Stronger", &[Key::canvas("}")]);
/// A digit: the opacity in tens, 0 for full; two typed fast, the percent.
pub static OPACITY: C = value(
    "opacity",
    "Opacity",
    &[
        Key::canvas("1"),
        Key::canvas("2"),
        Key::canvas("3"),
        Key::canvas("4"),
        Key::canvas("5"),
        Key::canvas("6"),
        Key::canvas("7"),
        Key::canvas("8"),
        Key::canvas("9"),
        Key::canvas("0"),
    ],
);
/// Alt and a digit: how much strokes are steadied, in tens, 0 for all; two typed fast, the percent.
pub static STEADINESS: C = value(
    "steadiness",
    "Smoothing",
    &[
        Key::canvas_alt("1"),
        Key::canvas_alt("2"),
        Key::canvas_alt("3"),
        Key::canvas_alt("4"),
        Key::canvas_alt("5"),
        Key::canvas_alt("6"),
        Key::canvas_alt("7"),
        Key::canvas_alt("8"),
        Key::canvas_alt("9"),
        Key::canvas_alt("0"),
    ],
);
/// , and . with Shift for the ends: the drawing tool before or after the one in hand, as they stand on its key (V624).
pub static NEXT_MEDIUM: C = medium("next_medium", "Next drawing tool", &[Key::canvas(".").only(&[Mode::Sketch])]);
pub static LAST_MEDIUM: C = medium("last_medium", "Last drawing tool", &[Key::canvas(">").only(&[Mode::Sketch])]);
pub static MEDIUM_BEFORE: C = medium("medium_before", "Drawing tool before", &[Key::canvas(",").only(&[Mode::Sketch])]);
pub static FIRST_MEDIUM: C = medium("first_medium", "First drawing tool", &[Key::canvas("<").only(&[Mode::Sketch])]);

const fn medium(id: &'static str, name: &'static str, keys: &'static [Key]) -> C {
    C::new(id, name, F::Media, T::Draw, L::Instant).keys(keys)
}

pub static ROWS: &[&C] = &[
    &FREE,
    &PENCIL,
    &PEN,
    &INK,
    &BRUSH,
    &MARKER,
    &CHALK,
    &PASTEL,
    &CHARCOAL,
    &INK_WASH,
    &COFFEE,
    &WATERCOLOUR,
    &SPRAY,
    &OIL,
    &ACRYLIC,
    &KNIFE,
    &HAIR,
    &BRISTLE,
    &ERASER,
    &COMPASS,
    &RULE,
    &SQUARE45,
    &SQUARE60,
    &HEAD,
    &PROTRACTOR,
    &TEMPLATE,
    &GLASSES,
    &COCKTAIL,
    &STICKY,
    &TAPE,
    &STENCIL,
    &CYCLE,
    &CYCLE_BACK,
    &CLOSE,
    &SWAP_COLOURS,
    &DEFAULT_COLOURS,
    &NO_STROKE,
    &SMALLER,
    &LARGER,
    &FAINTER,
    &STRONGER,
    &OPACITY,
    &STEADINESS,
    &NEXT_MEDIUM,
    &LAST_MEDIUM,
    &MEDIUM_BEFORE,
    &FIRST_MEDIUM,
];
