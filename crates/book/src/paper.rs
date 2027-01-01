//! Paper: the stocks a sheet is cut from and the sizes it comes in.
//!
//! A sheet is a layer, and its stock is what that layer looks like: the tone of the paper, how much tooth shows,
//! how much light it catches, and whether it is dark (ink on it is light). Opaque stocks are for paper sheets,
//! a sketch takes any, translucent ones only a sketch; how much a sketch veils what is under it is the sheet's own setting.
//! Sizes are ISO A sheets and pieces torn from a roll, in paper mm. Data only; [`crate::ground`] derives what a
//! painter draws from it.

use crate::Vec2;
use crate::json::names;
use crate::pen::Colour;
use ludwig_paint::grain::Grain;

/// The heights drawings are lettered in, a capital's, in paper mm (V103).
pub const LETTERING: [f64; 6] = [1.8, 2.5, 3.5, 5.0, 7.0, 10.0];

/// The one of [`LETTERING`] nearest a height.
pub fn lettering(height: f64) -> f64 {
    let nearer = |a: f64, b: f64| if (b - height).abs() < (a - height).abs() { b } else { a };
    LETTERING.into_iter().fold(LETTERING[0], nearer)
}

/// A paper stock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stock {
    /// Matte drawing paper, a cool white with a fine tooth.
    Matte,
    /// Satin: smoother, with a soft sheen.
    Satin,
    /// Gloss: hardly any tooth, a bright sheen.
    Gloss,
    /// Smooth sketch paper, a warm white that a pen runs over.
    Smooth,
    /// Watercolour paper: heavy, with hills that water runs between.
    Watercolour,
    /// Brown card.
    Brown,
    /// Grey card.
    Grey,
    /// Blueprint: deep blue, drawn on in white.
    Blueprint,
    /// Blackboard: slate, drawn on in chalk.
    Blackboard,
    /// Neutral tracing paper, torn from the roll.
    Tracing,
    /// Yellow detail tracing.
    Detail,
}

names!(Stock {
    Matte: "matte",
    Satin: "satin",
    Gloss: "gloss",
    Smooth: "smooth",
    Watercolour: "watercolour",
    Brown: "brown",
    Grey: "grey",
    Blueprint: "blueprint",
    Blackboard: "blackboard",
    Tracing: "tracing",
    Detail: "detail",
});

/// How a stock looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub name: &'static str,
    /// A trace stock: translucent, for trace sheets.
    pub trace: bool,
    pub tone: Colour,
    /// How strongly the tooth shows, 0..=1.
    pub grain: f64,
    /// How much light the surface catches, 0..=1.
    pub sheen: f64,
    /// Dark paper: ink drawn on it is shown light.
    pub dark: bool,
}

const fn look(name: &'static str, trace: bool, tone: u32, grain: f64, sheen: f64, dark: bool) -> Look {
    Look { name, trace, tone: Colour(tone), grain, sheen, dark }
}

impl Stock {
    pub const ALL: [Stock; 11] = [
        Stock::Matte,
        Stock::Satin,
        Stock::Gloss,
        Stock::Smooth,
        Stock::Watercolour,
        Stock::Brown,
        Stock::Grey,
        Stock::Blueprint,
        Stock::Blackboard,
        Stock::Tracing,
        Stock::Detail,
    ];

    pub fn look(self) -> Look {
        match self {
            Stock::Matte => look("Matte", false, 0xfb_fcfe, 0.55, 0.0, false),
            Stock::Satin => look("Satin", false, 0xfa_fbfd, 0.3, 0.35, false),
            Stock::Gloss => look("Gloss", false, 0xfd_fdfe, 0.12, 0.7, false),
            Stock::Smooth => look("Smooth sketch", false, 0xfc_faf4, 0.15, 0.1, false),
            Stock::Watercolour => look("Watercolour", false, 0xfa_f8f1, 0.3, 0.0, false),
            Stock::Brown => look("Brown card", false, 0xc3_a078, 0.9, 0.0, false),
            Stock::Grey => look("Grey card", false, 0xa9_aaa8, 0.8, 0.0, false),
            Stock::Blueprint => look("Blueprint", false, 0x1f_4a86, 0.45, 0.0, true),
            Stock::Blackboard => look("Blackboard", false, 0x2a_3330, 0.8, 0.0, true),
            Stock::Tracing => look("Tracing", true, 0xf2_f5f8, 0.35, 0.1, false),
            Stock::Detail => look("Yellow trace", true, 0xf6_ecc2, 0.35, 0.0, false),
        }
    }

    /// How its surface stands: what a stick touches first, and the hills that the light shows.
    pub fn relief(self) -> Grain {
        match self {
            Stock::Satin | Stock::Gloss | Stock::Smooth | Stock::Tracing | Stock::Detail => Grain::SMOOTH,
            Stock::Matte | Stock::Blueprint | Stock::Blackboard => Grain::FINE,
            Stock::Watercolour => Grain::ROUGH,
            Stock::Brown | Stock::Grey => Grain::CARD,
        }
    }

    /// The most that a sketch on it veils what lies below: an opaque paper may hide all of it.
    pub fn most_veil(self) -> f64 {
        if self.look().trace { crate::model::MAX_VEIL } else { 1.0 }
    }

    /// The stock a new sheet of this kind is cut from when nothing else was used.
    pub fn default_for(trace: bool) -> Stock {
        if trace { Stock::Tracing } else { Stock::Matte }
    }
}

/// A paper size, standing (the long side vertical), in mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Format {
    pub name: &'static str,
    pub width: f64,
    pub height: f64,
}

/// How long a piece torn from a roll is, in mm.
pub const ROLL_LENGTH: f64 = 1200.0;

const fn iso(name: &'static str, width: f64, height: f64) -> Format {
    Format { name, width, height }
}

const fn roll(name: &'static str, width: f64) -> Format {
    Format { name, width, height: ROLL_LENGTH }
}

/// The sizes on offer: ISO A4 to A0, then roll widths.
pub const FORMATS: [Format; 10] = [
    iso("A4", 210.0, 297.0),
    iso("A3", 297.0, 420.0),
    iso("A2", 420.0, 594.0),
    iso("A1", 594.0, 841.0),
    iso("A0", 841.0, 1189.0),
    roll("Roll 297", 297.0),
    roll("Roll 420", 420.0),
    roll("Roll 594", 594.0),
    roll("Roll 841", 841.0),
    roll("Roll 914", 914.0),
];

impl Format {
    pub fn find(name: &str) -> Option<Format> {
        FORMATS.iter().copied().find(|f| f.name == name)
    }

    /// Width and height in mm, turned on its side when `landscape`.
    pub fn size(&self, landscape: bool) -> Vec2 {
        if landscape { Vec2::new(self.height, self.width) } else { Vec2::new(self.width, self.height) }
    }

    /// The format of a size in mm, and whether it lies landscape.
    pub fn of(size: Vec2) -> Option<(Format, bool)> {
        let near = |a: Vec2, b: Vec2| (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01;
        FORMATS.iter().find_map(|f| [false, true].into_iter().find(|&l| near(f.size(l), size)).map(|l| (*f, l)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_stock_reads_back_and_defaults_match_their_kind() {
        for s in Stock::ALL {
            assert_eq!(crate::json::from_str::<Stock>(&crate::json::to_string(&s)), Ok(s));
            let l = s.look();
            assert!((0.0..=1.0).contains(&l.grain) && (0.0..=1.0).contains(&l.sheen), "{s:?}");
        }
        assert!(!Stock::default_for(false).look().trace);
        assert!(Stock::default_for(true).look().trace);
    }

    #[test]
    fn a_size_finds_its_format_either_way_round() {
        let a3 = Format::find("A3").unwrap();
        assert_eq!(Format::of(a3.size(true)), Some((a3, true)));
        assert_eq!(Format::of(Vec2::new(297.0, 420.0)), Some((a3, false)));
        assert_eq!(Format::of(Vec2::new(300.0, 420.0)), None);
        // ISO halves: each A size is the next one up cut in two.
        for w in FORMATS[..5].windows(2) {
            assert_eq!(w[0].height, w[1].width);
            assert!((w[1].height / 2.0 - w[0].width).abs() <= 1.0, "{} from {}", w[0].name, w[1].name);
        }
    }
}
