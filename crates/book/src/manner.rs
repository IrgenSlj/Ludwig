//! How a print look draws what a cut shows (4.14): as a technical drawing, 1:50 and larger, or as a concept drawing, 1:50 and smaller.
//! A line or a hatch of a view knows by its id what it is ([`crate::section`]), and its solid says what it is made of. Only how wide it prints, in
//! which colour, and whether a cut is hatched or solid comes from here; where it lies stays as the engine gave it.

use crate::dimension;
use crate::facts;
use crate::json::names;
use crate::layer;
use crate::model::{Body, Book, Fill, Hatch, Item, Section};
use crate::paint::HATCH_PX;
use crate::pen::{Colour, Size};
use crate::placed::PAPER;
use crate::section::{self, Role};
use ludwig_material::catalogue::Material;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manner {
    /// Hatched by material and coloured by it; a cut line as heavy as what it bounds, all else fine.
    Technical,
    /// What is cut is solid, the ground a light grey; few lines, and thin ones; a dimension has no lines to what it measures.
    Concept,
}

names!(Manner { Technical: "technical", Concept: "concept" });

/// The finest line of a drawing, in hundredths of a mm.
const FINE: u32 = 13;
/// What is seen behind a cut in a technical drawing.
const BEHIND: u32 = 18;
/// The ground in a concept drawing.
const GROUND: Colour = Colour(0xe2_e2e0);
const PAPER_WHITE: Colour = Colour(0xff_ffff);

impl Manner {
    /// Draws `item` in this manner, and says the colour that it gives it; `None` leaves the colour to the look.
    pub(crate) fn draw(self, book: &Book, item: &mut Item) -> Option<Colour> {
        if let Body::Hatch(Hatch { fill: Fill::Section(section), .. }) = &mut item.body {
            let of = named(section)?;
            return match self {
                Manner::Technical => {
                    item.size = Size::new(f64::from(FINE) / 100.0 / (HATCH_PX * PAPER)).unwrap_or(item.size);
                    ink(of)
                }
                Manner::Concept => {
                    section.families.clear();
                    match of {
                        Material::Ground | Material::MadeGround | Material::Sand => Some(GROUND),
                        Material::Glass => Some(PAPER_WHITE),
                        _ => None,
                    }
                }
            };
        }
        if let (Body::Dimension(d), Manner::Concept) = (&mut item.body, self) {
            dimension::simple(d);
            item.size = layer::size(FINE, item.medium).unwrap_or(item.size);
            return None;
        }
        let wide = match (section::role(item)?, self) {
            (Role::Cut, Manner::Technical) => bound(material(book, item)),
            (Role::Seen, Manner::Technical) => BEHIND,
            _ => FINE,
        };
        item.size = layer::size(wide, item.medium).unwrap_or(item.size);
        None
    }
}

fn named(section: &Section) -> Option<Material> {
    Material::ALL.into_iter().find(|m| m.name() == section.material)
}

/// What the solid is made of that a line of a cut bounds.
fn material(book: &Book, line: &Item) -> Option<Material> {
    let (part, place) = section::solid(line)?;
    let part = book.part(&part)?;
    facts::kind(book, part, part.def.places.find(place))
}

/// How heavy the line round a cut is, in hundredths of a mm.
fn bound(of: Option<Material>) -> u32 {
    match of {
        Some(Material::Ground | Material::MadeGround) => 70,
        Some(Material::Metal | Material::Glass | Material::Sealant | Material::Plaster) => 25,
        Some(Material::TimberEndGrain | Material::WoodPanel | Material::NaturalStone | Material::Sand) => 35,
        _ => 50,
    }
}

/// The colour of a hatch in a technical drawing; metal is solid, and black as the lines are.
fn ink(of: Material) -> Option<Colour> {
    Some(Colour(match of {
        Material::Concrete
        | Material::ReinforcedConcrete
        | Material::PrecastConcrete
        | Material::LightweightConcrete => 0x2e_7d4f,
        Material::Masonry => 0xb0_3a2e,
        Material::TimberEndGrain | Material::WoodPanel => 0xa5_672a,
        Material::Glass => 0x2a_a5c0,
        Material::Ground | Material::MadeGround | Material::Sand | Material::NaturalStone => 0x8a_6d4b,
        Material::Metal | Material::Plaster | Material::Sealant => return None,
    }))
}
