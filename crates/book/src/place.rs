//! Where an item lies on its sheet: turned, sized and moved.

use crate::{Point2, Vec2};

/// A similarity placing an item on its sheet: `p ↦ (a + ib)·p + t`, with points as complex numbers. Rotation and
/// scale without trigonometry; identity is `[1, 0, 0, 0]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub a: f64,
    pub b: f64,
    pub t: Vec2,
}

impl Place {
    pub const IDENTITY: Place = Place { a: 1.0, b: 0.0, t: Vec2::ZERO };

    pub fn translate(t: Vec2) -> Self {
        Self { t, ..Self::IDENTITY }
    }
    /// Uniform scale by `k` about `centre`.
    pub fn scale_about(k: f64, centre: Point2) -> Self {
        Self { a: k, b: 0.0, t: centre.to_vec() - centre.to_vec() * k }
    }
    pub fn apply(&self, p: Point2) -> Point2 {
        Point2::new(self.a * p.x - self.b * p.y + self.t.x, self.b * p.x + self.a * p.y + self.t.y)
    }
    /// The point the place takes to `p`, `(p − t) / (a + ib)`; `None` for a place that collapses.
    pub fn unapply(&self, p: Point2) -> Option<Point2> {
        let (n, v) = (self.a * self.a + self.b * self.b, p - (Point2::ORIGIN + self.t));
        let q = Point2::new((self.a * v.x + self.b * v.y) / n, (self.a * v.y - self.b * v.x) / n);
        q.is_finite().then_some(q)
    }
    /// A direction turned with it, as long as it was.
    pub fn turn(&self, v: Vec2) -> Vec2 {
        let k = self.scale();
        if k > 0.0 { Vec2::new(self.a * v.x - self.b * v.y, self.b * v.x + self.a * v.y) * (1.0 / k) } else { v }
    }
    /// The linear scale factor.
    pub fn scale(&self) -> f64 {
        Vec2::new(self.a, self.b).length()
    }
    /// `self` applied after `inner`.
    pub fn after(&self, inner: &Place) -> Place {
        Place {
            a: self.a * inner.a - self.b * inner.b,
            b: self.a * inner.b + self.b * inner.a,
            t: self.apply(Point2::ORIGIN + inner.t).to_vec(),
        }
    }
    pub fn is_identity(&self) -> bool {
        *self == Self::IDENTITY
    }
    /// The motion that carries what lies on `from` to where it lies on `to`.
    pub fn between(from: &Place, to: &Place) -> Place {
        let n = from.a * from.a + from.b * from.b;
        let (a, b) = ((to.a * from.a + to.b * from.b) / n, (to.b * from.a - to.a * from.b) / n);
        let turned = Place { a, b, t: Vec2::ZERO }.apply(Point2::ORIGIN + from.t);
        Place { a, b, t: to.t - turned.to_vec() }
    }
}

impl Default for Place {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl From<[f64; 4]> for Place {
    fn from([a, b, x, y]: [f64; 4]) -> Self {
        Self { a, b, t: Vec2::new(x, y) }
    }
}

impl From<Place> for [f64; 4] {
    fn from(p: Place) -> Self {
        [p.a, p.b, p.t.x, p.t.y]
    }
}
