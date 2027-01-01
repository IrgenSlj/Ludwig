//! The media as data: one record per [`Medium`] with everything that differs between them, so a new medium is a row
//! here and a name in [`crate::pen`], never a branch in the code that traces or paints.

use crate::pen::{Colour, Medium};
use ludwig_paint::stick::Kind;

/// What a medium is: how it answers the hand and the ink it draws in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Media {
    pub medium: Medium,
    pub spec: Spec,
    /// The ink when the pen is given no colour.
    pub ink: Colour,
    pub lays: Lays,
}

/// What a medium leaves on the paper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lays {
    /// A line of ink.
    Ink,
    /// The paint of a stick, on the paper's grain, of a can, a tuft of hair or a blade.
    Stick(Kind),
    /// Water with paint in it.
    Wash,
}

/// How a medium turns input into width. Widths are screen pixels at size [`crate::pen::Size::MEDIUM`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spec {
    pub width: f64,
    /// Time constant of the centreline's smoothing, ms (0 = none): a steady stroke trails the pen by this long.
    pub smooth_ms: f64,
    /// Width factor at zero pressure and the added factor at full pressure: `lo + span · p^power`.
    pub lo: f64,
    pub span: f64,
    pub power: f64,
    /// Tilting the pen past 25° widens the line (pencils).
    pub tilt_widens: bool,
    /// Fast strokes thin the line (brush).
    pub speed_thins: bool,
    /// Without real pressure a stroke swells in and tapers out. A stick is as wide from its first touch to its last.
    pub tapers: bool,
}

impl Spec {
    /// The width factor at pressure `p` in 0..=1.
    pub fn factor(&self, p: f64) -> f64 {
        // p^power for the brush's 1.6 without powf: interpolate between p and p² (exact at 0, 1 and power 1 or 2).
        let curved = if self.power == 1.0 { p } else { p + (p * p - p) * (self.power - 1.0) };
        self.lo + self.span * curved
    }
}

/// The record of a medium.
pub fn of(m: Medium) -> &'static Media {
    &TABLE[m as usize]
}

impl Media {
    /// The width of the medium's line at size 1 and half pressure, screen px: a straight line's width, and what
    /// a size wheel reads its sizes against.
    pub fn nib_px(&self) -> f64 {
        self.spec.width * self.spec.factor(0.5)
    }

    /// Whether it leaves more the longer it stays where it is.
    pub fn stays(&self) -> bool {
        self.lays == Lays::Stick(Kind::Spray)
    }

    /// Whether the hand that lifts it draws it to a point: a tuft of soft hair.
    pub fn points(&self) -> bool {
        self.lays == Lays::Stick(Kind::Hair)
    }

    /// Whether a stick leaves it, whose paint a rubber takes away.
    pub fn is_stick(&self) -> bool {
        matches!(self.lays, Lays::Stick(_))
    }
}

const PENCIL: Spec = Spec {
    width: 3.0,
    smooth_ms: 5.6,
    lo: 0.3,
    span: 0.9,
    power: 1.0,
    tilt_widens: true,
    speed_thins: false,
    tapers: true,
};
const STEADY: Spec = Spec { tilt_widens: false, ..PENCIL };
const STICK: Spec = Spec { lo: 1.0, span: 0.0, tapers: false, ..STEADY };
/// The harder the hand, the wider: as [`ludwig_paint::water::Water::lay`] has it.
const WASH: Spec = Spec { width: 36.0, lo: 0.5, span: 1.0, tapers: false, ..STEADY };

/// In the order of [`Medium::ALL`].
const TABLE: [Media; 17] = [
    Media { medium: Medium::Pencil, spec: PENCIL, ink: Colour(0x4f_5358), lays: Lays::Ink },
    Media {
        medium: Medium::Pen,
        spec: Spec { width: 1.6, smooth_ms: 13.6, lo: 0.6, span: 0.6, ..STEADY },
        ink: Colour(0x2b_4c8c),
        lays: Lays::Ink,
    },
    Media {
        medium: Medium::TechnicalPen,
        spec: Spec { width: 1.5, smooth_ms: 16.7, lo: 0.85, span: 0.3, ..STEADY },
        ink: Colour(0x18_191d),
        lays: Lays::Ink,
    },
    Media {
        medium: Medium::Brush,
        spec: Spec { width: 11.0, smooth_ms: 25.0, lo: 0.05, span: 1.15, power: 1.6, speed_thins: true, ..STEADY },
        ink: Colour(0x18_191d),
        lays: Lays::Ink,
    },
    Media {
        medium: Medium::Marker,
        spec: Spec { width: 20.0, smooth_ms: 16.7, lo: 0.92, span: 0.08, ..STEADY },
        ink: Colour(0x66_696f),
        lays: Lays::Ink,
    },
    Media {
        medium: Medium::Chalk,
        spec: Spec { width: 14.0, ..STICK },
        ink: Colour(0x93_4a36),
        lays: Lays::Stick(Kind::Chalk),
    },
    Media {
        medium: Medium::Pastel,
        spec: Spec { width: 18.0, ..STICK },
        ink: Colour(0xb5_833a),
        lays: Lays::Stick(Kind::Pastel),
    },
    Media {
        medium: Medium::Charcoal,
        spec: Spec { width: 10.0, ..STICK },
        ink: Colour(0x2a_2826),
        lays: Lays::Stick(Kind::Charcoal),
    },
    Media { medium: Medium::InkWash, spec: WASH, ink: Colour(0x76_767c), lays: Lays::Wash },
    Media { medium: Medium::Coffee, spec: WASH, ink: Colour(0xb0_8458), lays: Lays::Wash },
    Media { medium: Medium::Watercolour, spec: WASH, ink: Colour(0x1c_86b8), lays: Lays::Wash },
    Media {
        medium: Medium::Spray,
        spec: Spec { width: 64.0, ..STICK },
        ink: Colour(0xc8_3a2c),
        lays: Lays::Stick(Kind::Spray),
    },
    Media {
        medium: Medium::Oil,
        spec: Spec { width: 30.0, ..STICK },
        ink: Colour(0x2f_6aa8),
        lays: Lays::Stick(Kind::Oil),
    },
    Media {
        medium: Medium::Acrylic,
        spec: Spec { width: 26.0, ..STICK },
        ink: Colour(0xe0_9a2a),
        lays: Lays::Stick(Kind::Acrylic),
    },
    Media {
        medium: Medium::Knife,
        spec: Spec { width: 44.0, ..STICK },
        ink: Colour(0xf2_ede0),
        lays: Lays::Stick(Kind::Knife),
    },
    // The harder the hand, the wider: as `ludwig_paint::hair` has it.
    Media {
        medium: Medium::Hair,
        spec: Spec { width: 12.0, lo: 0.1, span: 1.8, ..STICK },
        ink: Colour(0x1c_1d22),
        lays: Lays::Stick(Kind::Hair),
    },
    Media {
        medium: Medium::Bristle,
        spec: Spec { width: 26.0, ..STICK },
        ink: Colour(0x1c_1d22),
        lays: Lays::Stick(Kind::Bristle),
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_medium_has_its_own_row() {
        assert_eq!(TABLE.len(), Medium::ALL.len());
        for m in Medium::ALL {
            assert_eq!(of(m).medium, m);
        }
    }

    #[test]
    fn every_medium_has_a_positive_nib_width() {
        for m in Medium::ALL {
            let r = of(m);
            assert!(r.spec.width > 0.0 && r.spec.factor(0.0) > 0.0 && r.spec.factor(1.0) >= r.spec.factor(0.0));
        }
    }
}
