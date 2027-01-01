//! The light a look has where 3D shows it (V291, V314): soft, with a shade on the ground straight under the solids; as a drawing's
//! shadows fall, over the left shoulder of who looks; or the sun, from where a person puts it. Which way that is in the
//! model a view says, for a drawing's light goes with the eye.

use crate::json::{Error, Fields, names};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Soft,
    /// From the upper left and before the picture: across, up and out alike, so in a plan and in an elevation a shadow falls at 45°.
    Drawing,
    Sun,
}

names!(Kind { Soft: "soft", Drawing: "drawing", Sun: "sun" });

/// The lowest the sun stands, degrees above the ground: lower, a shadow has no end.
pub const LOWEST: f64 = 1.0;

/// Where the sun stands is kept beside another light too, for when it shines again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shine {
    pub kind: Kind,
    /// Degrees round the upright axis from +x, as an eye's turn, and degrees above the ground.
    pub sun: [f64; 2],
    /// How strong shadows are, in any light, 0 to 200 percent of the usual; and how warm, from -100, blue, to 100, brown (V492).
    pub shadows: [f64; 2],
}

impl Default for Shine {
    fn default() -> Self {
        Self { kind: Kind::Soft, sun: [200.0, 45.0], shadows: [100.0, 0.0] }
    }
}

impl Shine {
    /// `"light": "sun", "sun": [turn, height], "shadows": [strength, warmth]`, among the fields of what it is the light of.
    pub(crate) fn read(f: &Fields) -> Result<Self, Error> {
        let usual = Self::default();
        let sun = f.or("sun", usual.sun)?;
        if !sun[0].is_finite() || !(LOWEST..=90.0).contains(&sun[1]) {
            return Err(Error::new("`sun` is [turn, height] in degrees, its height from 1 to 90"));
        }
        let shadows = f.or("shadows", usual.shadows)?;
        if !(0.0..=200.0).contains(&shadows[0]) || !(-100.0..=100.0).contains(&shadows[1]) {
            return Err(Error::new("`shadows` is [strength, warmth] in percent: 0 to 200, and -100 to 100"));
        }
        Ok(Self { kind: f.or("light", usual.kind)?, sun, shadows })
    }
}
