//! The light on a sheet: where it comes from, and what paint and paper make of it.

/// Where the light comes from, and what follows from that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// The way to it, a step long: to the right, up the sheet, and out of it.
    pub to: [f32; 3],
    /// Halfway between it and the eye, a step long: a slope that faces there shines.
    pub(crate) half: [f32; 3],
    /// The brightest glint, of 255.
    pub(crate) glint: f32,
    /// What a grain of pigment counts of the slope along x and along y.
    pub(crate) grain: [f32; 2],
}

/// The upper left, half way up: as light falls on a desk for who draws with the right hand.
const USUAL: [f32; 3] = [-0.5, 0.5, 0.707_106_77];
const GLINT: f32 = 90.0;
/// How much of a glint flat paint has in the usual light; under a high sun it has no more.
const FLAT: f32 = 0.079_3;

impl Default for Light {
    fn default() -> Self {
        Self { to: USUAL, half: [-0.270_598_05, 0.270_598_05, 0.923_879_5], glint: GLINT, grain: [1.0, -1.0] }
    }
}

impl Light {
    /// The light from a way a step long; the usual one for what is none, or comes from behind the sheet.
    pub fn from(to: [f32; 3]) -> Self {
        let [x, y, up] = to;
        let long = x * x + y * y + up * up;
        if to == USUAL || up <= 0.1 || !(0.99..1.01).contains(&long) {
            return Self::default();
        }
        let half = 1.0 / (x * x + y * y + (up + 1.0) * (up + 1.0)).sqrt();
        let high = (up + 1.0) * half;
        let flat = (0..5).fold(high, |v, _| v * v);
        // A low sun throws longer shades: as its way along the sheet to its way up.
        let steep = std::f32::consts::SQRT_2 / up;
        Self {
            to,
            half: [x * half, y * half, high],
            glint: GLINT * (FLAT / flat).min(1.0),
            grain: [-x * steep, -y * steep],
        }
    }
}
