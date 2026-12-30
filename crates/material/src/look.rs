//! How materials look in 3D, and the library a project picks from. The numbers are ours, set by eye. A look says nothing of
//! light: how a glossy or a metal face shines is the painter's.

use crate::catalogue::Material;

/// What a face of it looks like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Red, green and blue, a byte each.
    pub colour: u32,
    /// From 0, matt, to 1, a mirror.
    pub gloss: f64,
    pub metal: bool,
    /// How much of what is behind it is seen: from 0, nothing, to 1, all.
    pub clear: f64,
}

/// A material that is known by a name of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Known {
    pub name: &'static str,
    pub kind: Material,
    pub look: Look,
}

const fn matt(colour: u32) -> Look {
    Look { colour, gloss: 0.0, metal: false, clear: 0.0 }
}

const fn satin(colour: u32, gloss: f64) -> Look {
    Look { gloss, ..matt(colour) }
}

const fn metal(colour: u32, gloss: f64) -> Look {
    Look { metal: true, ..satin(colour, gloss) }
}

const fn glass(colour: u32, clear: f64) -> Look {
    Look { clear, ..satin(colour, 0.9) }
}

const fn known(name: &'static str, kind: Material, look: Look) -> Known {
    Known { name, kind, look }
}

/// What a project can take a material from; those that are alike stand together.
pub const LIBRARY: [Known; 25] = [
    known("Painted steel", Material::Metal, satin(0x3f_4346, 0.4)),
    known("Stainless steel", Material::Metal, metal(0xc6_c9cb, 0.7)),
    known("Rusted steel", Material::Metal, matt(0x9a_5a38)),
    known("Aluminium", Material::Metal, metal(0xd0_d3d5, 0.5)),
    known("Zinc", Material::Metal, metal(0x9a_a1a6, 0.3)),
    known("Copper", Material::Metal, metal(0xb8_7450, 0.5)),
    known("Smooth concrete", Material::ReinforcedConcrete, satin(0xc9_c7c1, 0.1)),
    known("Rough concrete", Material::ReinforcedConcrete, matt(0xb5_b2aa)),
    known("White concrete", Material::PrecastConcrete, satin(0xe9_e6df, 0.1)),
    known("Oak", Material::TimberEndGrain, satin(0xc9_a578, 0.2)),
    known("Pine", Material::TimberEndGrain, satin(0xe3_c795, 0.2)),
    known("Walnut", Material::TimberEndGrain, satin(0x7a_5640, 0.2)),
    known("Plywood", Material::WoodPanel, satin(0xdd_c294, 0.1)),
    known("Clear glass", Material::Glass, glass(0xa9_c6d1, 0.78)),
    known("Tinted glass", Material::Glass, glass(0x6f_8078, 0.55)),
    known("Milky glass", Material::Glass, glass(0xe4_eeee, 0.3)),
    known("Red brick", Material::Masonry, matt(0xa8_5b45)),
    known("Yellow brick", Material::Masonry, matt(0xd2_b077)),
    known("White brick", Material::Masonry, matt(0xe8_e4db)),
    known("White plaster", Material::Plaster, matt(0xf4_f2ec)),
    known("Grey plaster", Material::Plaster, matt(0xbf_beb9)),
    known("Travertine", Material::NaturalStone, satin(0xdc_cdb2, 0.2)),
    known("Slate", Material::NaturalStone, satin(0x56_5d63, 0.1)),
    known("Grass", Material::Ground, matt(0x93_a873)),
    known("Gravel", Material::MadeGround, matt(0xbd_b6a8)),
];

/// The library's material of that name, however it is written.
pub fn known_as(name: &str) -> Option<&'static Known> {
    LIBRARY.iter().find(|k| k.name.eq_ignore_ascii_case(name))
}

impl Material {
    /// What a part looks like of which no more is said than this kind.
    pub fn look(self) -> Look {
        match self {
            Material::Masonry => matt(0xd8_b8a6),
            Material::NaturalStone => matt(0xdc_d5c5),
            Material::Concrete | Material::ReinforcedConcrete => matt(0xdb_dad5),
            Material::PrecastConcrete | Material::LightweightConcrete => matt(0xe5_e4df),
            Material::Plaster => matt(0xf4_f2ec),
            Material::Sealant => matt(0x9a_9da0),
            Material::Metal => metal(0xc4_c9cd, 0.4),
            Material::TimberEndGrain => matt(0xdf_c69f),
            Material::WoodPanel => matt(0xe2_cfab),
            Material::Glass => glass(0xa9_c6d1, 0.78),
            Material::Ground => matt(0xc2_b49c),
            Material::MadeGround => matt(0xcc_c1ad),
            Material::Sand => matt(0xe6_dabb),
        }
    }
}
