//! A 2D point or vector in sheet units, stored as `[x, y]`.

use crate::json::{Error, FromJson, Out, ToJson, Value};

/// A 2D point or vector.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V2 {
    pub x: f64,
    pub y: f64,
}

impl V2 {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
    pub fn plus(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y)
    }
    pub fn minus(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y)
    }
    pub fn scale(self, k: f64) -> Self {
        Self::new(self.x * k, self.y * k)
    }
    pub fn dot(self, o: Self) -> f64 {
        self.x * o.x + self.y * o.y
    }
    pub fn cross(self, o: Self) -> f64 {
        self.x * o.y - self.y * o.x
    }
    pub fn len(self) -> f64 {
        self.dot(self).sqrt()
    }
    pub fn dist(self, o: Self) -> f64 {
        self.minus(o).len()
    }
    /// The point `t` of the way from `self` to `o`.
    pub fn lerp(self, o: Self, t: f64) -> Self {
        self.plus(o.minus(self).scale(t))
    }
    /// The vector turned a quarter turn counter-clockwise (y up).
    pub fn perp(self) -> Self {
        Self::new(-self.y, self.x)
    }
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

impl From<[f64; 2]> for V2 {
    fn from([x, y]: [f64; 2]) -> Self {
        Self { x, y }
    }
}

impl From<V2> for [f64; 2] {
    fn from(v: V2) -> Self {
        [v.x, v.y]
    }
}

impl ToJson for V2 {
    fn write(&self, out: &mut Out) {
        [self.x, self.y].write(out);
    }
}

impl FromJson for V2 {
    fn read(v: &Value) -> Result<Self, Error> {
        <[f64; 2]>::read(v).map(Self::from)
    }
}

/// Holds a number between two bounds. `f64::clamp` checks its bounds with a panic message that
/// prints them, which links the whole float printer into the wasm module; this does not. A NaN
/// goes to `lo` rather than spreading.
pub(crate) trait Within {
    fn within(self, lo: f64, hi: f64) -> f64;
}

impl Within for f64 {
    fn within(self, lo: f64, hi: f64) -> f64 {
        self.max(lo).min(hi)
    }
}

#[cfg(test)]
mod tests {
    use super::Within;

    #[test]
    fn within_holds_a_number_between_its_bounds() {
        assert_eq!(2.0.within(0.0, 1.0), 1.0);
        assert_eq!((-2.0).within(0.0, 1.0), 0.0);
        assert_eq!(0.25.within(0.0, 1.0), 0.25);
        assert_eq!(f64::NAN.within(0.0, 1.0), 0.0);
        assert_eq!(f64::INFINITY.within(4.0, 400.0), 400.0);
    }
}
