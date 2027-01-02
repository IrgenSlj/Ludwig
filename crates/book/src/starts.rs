//! Print looks to start from (V121, P3): plain records made from the project's own layers, which a person or a program then
//! changes like any other. A layer is known by a word of its name, in the languages the lettering has.

use crate::layer::Layer;
use crate::manner::Manner;
use crate::model::Book;
use crate::pen::Colour;
use crate::prints::{Base, How, Of, PrintDef};

/// The names of the looks there are to start from, the plain ones first.
pub const STARTS: [&str; 7] = ["Black", "Grey", "Technical", "Concept", "Permit", "Fire", "Planting"];

/// What prints otherwise: what it is, its colour, and the words that name its layers. A word with `*` may be a part of a
/// longer one. The first that fits a layer is taken.
type Line = (&'static str, u32, &'static [&'static str]);

/// Building materials as permit drawings colour them, and what stands, is new and is taken down.
const PERMIT: [Line; 8] = [
    (
        "existing",
        0x80_8080,
        &["existing", "bestand*", "existant", "esistente", "existente", "υφιστάμεν*", "Υφιστάμεν*"],
    ),
    ("taken down", 0xe0_b000, &["demoli*", "démoli*", "abbruch*", "abriss*", "derribo", "κατεδάφισ*", "Κατεδάφισ*"]),
    (
        "reinforced concrete",
        0x30_60c0,
        &["reinforced", "stahlbeton*", "armé", "armato", "armado", "οπλισμέν*", "Οπλισμέν*"],
    ),
    ("concrete", 0x30_9040, &["concrete", "*beton*", "béton", "calcestruzzo", "hormigón", "σκυρόδεμα", "Σκυρόδεμα"]),
    ("steel", 0x80_40a0, &["steel", "stahl*", "acier", "acciaio", "acero", "χάλυβα*", "Χάλυβα*"]),
    ("wood", 0x90_5a2c, &["wood", "timber", "*holz*", "bois", "legno", "madera", "ξύλ*", "Ξύλ*"]),
    (
        "masonry",
        0xc0_3028,
        &["masonry", "brick*", "mauerwerk*", "ziegel*", "maçonnerie", "muratura", "ladrillo", "τοιχοποι*", "Τοιχοποι*"],
    ),
    ("new", 0xc0_3028, &["new", "neu", "neubau*", "neuf", "nuovo", "nuevo", "νέο", "Νέο"]),
];

const FIRE: [Line; 2] = [
    (
        "escape",
        0x20_9040,
        &["escape", "egress", "flucht*", "rettungsweg*", "évacuation", "esodo", "evacuación", "διαφυγή*", "Διαφυγή*"],
    ),
    ("fire", 0xc8_2020, &["fire", "brand", "brandschutz*", "feuer*", "*incend*", "πυρ*", "Πυρ*"]),
];

const PLANTING: [Line; 4] = [
    (
        "planting",
        0x3c_8c3c,
        &[
            "plant*",
            "green*",
            "tree*",
            "bepflanz*",
            "grün*",
            "baum*",
            "bäume",
            "arbre*",
            "alber*",
            "verde",
            "vert",
            "arbol*",
            "árbol*",
            "φύτευσ*",
            "Φύτευσ*",
        ],
    ),
    ("soil", 0x90_6030, &["soil", "earth", "boden*", "erde", "terre", "terreno", "suelo", "έδαφος", "Έδαφος"]),
    ("water", 0x30_80c0, &["water*", "wasser*", "eau", "acqua", "agua", "νερό", "Νερό"]),
    ("glass", 0x20_a8c0, &["glass", "glas", "verre", "vetro", "vidrio", "γυαλί", "Γυαλί"]),
];

/// A look to start from, and what of it no layer of the project is named for.
#[derive(Clone, Debug, PartialEq)]
pub struct Start {
    pub def: PrintDef,
    pub missing: Vec<&'static str>,
}

/// The look of that name to start from, its lines about the live layers of `book`; `None` where there is none.
pub fn of(book: &Book, name: &str) -> Option<Start> {
    let at = STARTS.iter().position(|s| s.eq_ignore_ascii_case(name.trim()))?;
    let (base, manner, lines): (_, _, &[Line]) = match STARTS[at] {
        "Grey" => (Base::Grey, None, &[]),
        "Technical" => (Base::Black, Some(Manner::Technical), &[]),
        "Concept" => (Base::Black, Some(Manner::Concept), &[]),
        "Permit" => (Base::Black, None, &PERMIT),
        "Fire" => (Base::Black, None, &FIRE),
        "Planting" => (Base::Black, None, &PLANTING),
        _ => (Base::Black, None, &[]),
    };
    let mut def = PrintDef { name: STARTS[at].into(), base, manner, but: Vec::new() };
    let mut met = vec![false; lines.len()];
    for layer in book.live_layers() {
        if let Some(i) = lines.iter().position(|line| line.2.iter().any(|word| named(layer, word))) {
            met[i] = true;
            def.say(Of::Layer(layer.id()), How(Some(Some(Colour(lines[i].1)))));
        }
    }
    let missing = lines.iter().zip(met).filter(|(_, met)| !met).map(|(line, _)| line.0).collect();
    Some(Start { def, missing })
}

/// What parts the words of a name. A letter beyond the plain ones is told by what it is not, as the table of all letters is 2 KB of the page.
fn parts(c: char) -> bool {
    let sign =
        matches!(c, '\u{a0}'..='\u{bf}' | '\u{d7}' | '\u{f7}' | '\u{2000}'..='\u{206f}' | '\u{3000}'..='\u{3003}');
    sign || c.is_ascii() && !c.is_ascii_alphanumeric()
}

/// Whether a word of the layer's name is `word`, whatever the case of its plain letters.
fn named(layer: &Layer, word: &str) -> bool {
    let (head, tail) = (word.starts_with('*'), word.ends_with('*'));
    let part = word.trim_matches('*').as_bytes();
    let mut words = layer.def.name.split(parts).map(str::as_bytes);
    words.any(|w| {
        (0..=w.len().saturating_sub(part.len()).min(if head { usize::MAX } else { 0 })).any(|at| {
            w.get(at..at + part.len()).is_some_and(|p| p.eq_ignore_ascii_case(part))
                && (tail || at + part.len() == w.len())
        })
    })
}
