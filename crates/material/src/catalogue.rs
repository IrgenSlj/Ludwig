//! The section catalogue, v1: metric, in paper millimetres, following DIN 1356-1 practice where it has a rule and
//! ISO 128-3's general rules everywhere (thin continuous lines, preferably at 45°, spacing by area, a legend on the
//! drawing). The geometry is ours; national tables that differ become remap profiles later, not separate materials.
//!
//! Patterns that are cells along a path (soft and rigid insulation, timber along the grain, gravel) and the
//! damp-proof layer (a line style, not an area) are not line families and come in a later stage.

use crate::pattern::{Family, Pattern, Space, Units};

/// No two parallel lines closer than this on paper (ISO 128-2), whatever the density.
pub const MIN_GAP_MM: f64 = 0.7;

/// A section material with a line-family hatch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Material {
    /// Masonry of artificial units (brick, block).
    Masonry,
    NaturalStone,
    Concrete,
    ReinforcedConcrete,
    PrecastConcrete,
    LightweightConcrete,
    /// Mortar and plaster.
    Plaster,
    Sealant,
    /// Steel and other metals: solid.
    Metal,
    /// Timber cut across the grain.
    TimberEndGrain,
    /// Wood-based panels (plywood, particle board).
    WoodPanel,
    Glass,
    /// Undisturbed ground.
    Ground,
    /// Fill and made ground.
    MadeGround,
    Sand,
}

fn dashed(angle: f64, pitch: f64, dashes: &[f64]) -> Family {
    Family { dashes: dashes.to_vec(), ..Family::line(angle, pitch) }
}

/// Staggered dots: one every `step` along horizontal lines `pitch` apart, each row moved by `stagger`.
fn dots(pitch: f64, step: f64, stagger: f64) -> Family {
    Family { shift: stagger, dashes: vec![0.0, -step], ..Family::line(0.0, pitch) }
}

/// A family moved `by` across its lines.
fn offset(mut f: Family, by: f64) -> Family {
    f.origin = f.dir().expect("catalogue angles are finite").perp() * by;
    f
}

impl Material {
    pub const ALL: [Material; 15] = [
        Material::Masonry,
        Material::NaturalStone,
        Material::Concrete,
        Material::ReinforcedConcrete,
        Material::PrecastConcrete,
        Material::LightweightConcrete,
        Material::Plaster,
        Material::Sealant,
        Material::Metal,
        Material::TimberEndGrain,
        Material::WoodPanel,
        Material::Glass,
        Material::Ground,
        Material::MadeGround,
        Material::Sand,
    ];

    /// The pattern name, unique in the catalogue.
    pub fn name(self) -> &'static str {
        match self {
            Material::Masonry => "LW-MASONRY",
            Material::NaturalStone => "LW-STONE",
            Material::Concrete => "LW-CONCRETE",
            Material::ReinforcedConcrete => "LW-RC",
            Material::PrecastConcrete => "LW-PRECAST",
            Material::LightweightConcrete => "LW-LWC",
            Material::Plaster => "LW-PLASTER",
            Material::Sealant => "LW-SEALANT",
            Material::Metal => "LW-METAL",
            Material::TimberEndGrain => "LW-TIMBER",
            Material::WoodPanel => "LW-PANEL",
            Material::Glass => "LW-GLASS",
            Material::Ground => "LW-GROUND",
            Material::MadeGround => "LW-MADEGROUND",
            Material::Sand => "LW-SAND",
        }
    }

    /// What it is called where a person reads it.
    pub fn description(self) -> &'static str {
        match self {
            Material::Masonry => "Masonry, artificial units",
            Material::NaturalStone => "Natural stone",
            Material::Concrete => "Concrete, unreinforced",
            Material::ReinforcedConcrete => "Reinforced concrete",
            Material::PrecastConcrete => "Precast concrete",
            Material::LightweightConcrete => "Lightweight concrete",
            Material::Plaster => "Mortar and plaster",
            Material::Sealant => "Sealant",
            Material::Metal => "Steel and metals",
            Material::TimberEndGrain => "Timber, across the grain",
            Material::WoodPanel => "Wood-based panel",
            Material::Glass => "Glass",
            Material::Ground => "Ground, undisturbed",
            Material::MadeGround => "Fill and made ground",
            Material::Sand => "Sand",
        }
    }

    /// Whether one sees through it.
    pub fn clear(self) -> bool {
        self == Material::Glass
    }

    fn families(self) -> Vec<Family> {
        let dash = [3.0, -1.5];
        match self {
            Material::Masonry => vec![Family::line(45.0, 2.0)],
            Material::NaturalStone => vec![Family::line(45.0, 2.0), Family::line(135.0, 6.0)],
            Material::Concrete => vec![dashed(45.0, 2.5, &dash)],
            // Solid and dashed diagonals alternate.
            Material::ReinforcedConcrete => vec![Family::line(45.0, 5.0), offset(dashed(45.0, 5.0, &dash), 2.5)],
            Material::PrecastConcrete => vec![Family::line(0.0, 3.0), Family::line(90.0, 3.0)],
            Material::LightweightConcrete => vec![Family::line(45.0, 3.0), dots(1.5, 1.5, 0.75)],
            Material::Plaster => vec![dots(1.0, 1.0, 0.5)],
            Material::Sealant => vec![Family::line(45.0, 1.0), Family::line(135.0, 1.0)],
            Material::Metal => Vec::new(),
            Material::TimberEndGrain => vec![Family::line(45.0, 1.2)],
            // Vertical lines alternately 1 and 2 apart.
            Material::WoodPanel => vec![Family::line(90.0, 3.0), offset(Family::line(90.0, 3.0), 1.0)],
            Material::Glass => vec![dashed(45.0, 2.0, &[1.0, -0.5, 1.0, -3.0])],
            Material::Ground => vec![dashed(45.0, 4.0, &[3.0, -1.0]), dashed(135.0, 4.0, &[3.0, -1.0])],
            Material::MadeGround => vec![dots(2.0, 2.0, 1.0)],
            Material::Sand => vec![dots(1.0, 1.3, 0.37)],
        }
    }

    /// The material's drafting pattern, in paper millimetres.
    pub fn pattern(self) -> Pattern {
        Pattern {
            name: self.name().to_owned(),
            description: self.description().to_owned(),
            units: Units::Mm,
            space: Space::Drafting,
            families: self.families(),
        }
    }
}

/// Every pattern in the catalogue, in [`Material::ALL`] order.
pub fn catalogue() -> Vec<Pattern> {
    Material::ALL.iter().map(|m| m.pattern()).collect()
}

/// Spacing step: fine for small areas, coarse for large ones (ISO 128-3 ties spacing to area size).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Density {
    Fine,
    #[default]
    Normal,
    Coarse,
}

impl Density {
    /// Ludwig's thresholds on the area as printed: under 4 cm² fine, over 400 cm² coarse.
    pub fn for_area(paper_mm2: f64) -> Density {
        if paper_mm2 < 400.0 {
            Density::Fine
        } else if paper_mm2 > 40_000.0 {
            Density::Coarse
        } else {
            Density::Normal
        }
    }

    /// The factor on a pattern's spacing, raised where needed so no two parallel lines come closer than
    /// [`MIN_GAP_MM`] on paper.
    pub fn factor(self, p: &Pattern) -> f64 {
        let f: f64 = match self {
            Density::Fine => 0.6,
            Density::Normal => 1.0,
            Density::Coarse => 1.5,
        };
        let closest = closest_gap(p) * p.units.mm();
        if closest.is_finite() && closest > 0.0 { f.max(MIN_GAP_MM / closest) } else { f }
    }
}

/// The hatch pen, mm: the narrow line of the line group, 0.35 at 1:50 and larger, 0.25 at smaller scales.
pub fn hatch_pen_mm(scale: f64) -> f64 {
    if scale <= 50.0 { 0.35 } else { 0.25 }
}

/// The closest two parallel lines of a pattern come, in pattern units: each family's pitch, and the offset between
/// families at the same angle and pitch.
pub fn closest_gap(p: &Pattern) -> f64 {
    let mut gap = p.families.iter().map(|f| f.pitch.abs()).fold(f64::INFINITY, f64::min);
    for (i, f) in p.families.iter().enumerate() {
        for g in &p.families[i + 1..] {
            if let (true, Some(along)) = (f.angle_deg == g.angle_deg && f.pitch.abs() == g.pitch.abs(), f.dir()) {
                let d = (g.origin - f.origin).dot(along.perp().vec()).rem_euclid(f.pitch.abs());
                gap = gap.min(d.min(f.pitch.abs() - d));
            }
        }
    }
    gap
}
