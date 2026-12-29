//! A scale with a size of its own along each of two directions at right angles. A line stays a line and a cubic a cubic, and an arc
//! becomes a part of an ellipse, exactly; an ellipse that comes out round is an arc again.
//!
//! It is `p ↦ about + S·(p − about)` with `S` symmetric, so its two directions are those that `S` only makes longer. Scales
//! along x and y have zeros beside them: what one leaves alone it keeps to the bit, as [`crate::place::Motion`] does.

use crate::build;
use crate::curve::{Circle, Refusal, Way};
use crate::path::{Path, Refused, Span};
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Vec2};

/// See the module's notes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    about: Point2,
    /// How much longer x gets, what each takes of the other, and how much longer y gets.
    x: f64,
    both: f64,
    y: f64,
}

impl Scale {
    /// By `x` along x and `y` along y; refused unless both are finite and above zero.
    pub fn new(about: Point2, x: f64, y: f64) -> Result<Scale, Refusal> {
        Self::turned(about, [Vec2::new(x, 0.0), Vec2::new(0.0, y)])
    }

    /// By where the directions x and y go. Refused where those two don't mirror each other over the diagonal, as no scale makes
    /// such, or where a direction shrinks to nothing or turns over.
    pub fn turned(about: Point2, [x, y]: [Vec2; 2]) -> Result<Scale, Refusal> {
        if !(x.is_finite() && y.is_finite()) {
            return Err(Refusal::OutOfSpace);
        }
        let both = 0.5 * (x.y + y.x);
        let skew = (x.y - y.x).abs() > 1e-12 * (x.length() + y.length());
        let (even, cross) = (x.x + y.y, x.x * y.y - both * both);
        if skew || even <= 0.0 || cross <= 0.0 {
            return Err(Refusal::Degenerate);
        }
        Ok(Scale { about, x: x.x, both, y: y.y })
    }

    /// The same about another point.
    pub fn about(self, about: Point2) -> Scale {
        Scale { about, ..self }
    }

    /// The point that stays where it is.
    pub fn stays(&self) -> Point2 {
        self.about
    }

    /// The one size where it has the same all round.
    pub fn even(&self) -> Option<f64> {
        let near = |a: f64, b: f64| (a - b).abs() <= 1e-12 * self.x.abs();
        (near(self.x, self.y) && near(self.both, 0.0)).then_some(self.x)
    }

    /// Where a way goes, wherever it starts.
    pub fn vector(&self, v: Vec2) -> Vec2 {
        Vec2::new(self.x * v.x + self.both * v.y, self.both * v.x + self.y * v.y)
    }

    pub fn point(&self, p: Point2) -> Point2 {
        let to = self.vector(p - self.about);
        // `about + (p − about)` could round.
        let keeps = |size: f64| size == 1.0 && self.both == 0.0;
        Point2::new(
            if keeps(self.x) { p.x } else { self.about.x + to.x },
            if keeps(self.y) { p.y } else { self.about.y + to.y },
        )
    }

    /// The path made larger or smaller, each span checked again; a refused one is named. It has the spans it had, and a whole
    /// circle is the two halves of an ellipse, as such an ellipse can be a whole circle again.
    pub fn path(&self, path: &Path, tol: Tol) -> Result<Path, Refused> {
        let refused = |why| Refused { span: 0, why };
        if let Some(circle) = path.circle() {
            let (center, r) = (self.point(circle.center()), circle.radius());
            let [long, short] = axes(self.vector(Vec2::new(r, 0.0)), self.vector(Vec2::new(0.0, r)));
            return build::ellipse(center, center + long, short.length(), tol).map_err(|r| refused(r.why));
        }
        // It lies within the tolerance of its circle, whose radius the ends have.
        let is_round = |[long, short]: [Vec2; 2]| long.length() - short.length() <= 0.5 * tol.mm();
        if let Some(Way::Ellipse { center, long, ratio, .. }) = path.ellipse().map(|whole| whole.way()) {
            let around = axes(self.vector(long), self.vector(long.perp() * ratio));
            if is_round(around) {
                let circle = Circle::new(self.point(center), around[0].length(), tol);
                return Path::from_circle(circle.map_err(refused)?, tol);
            }
        }
        let round = |center: Point2, a: Vec2, b: Vec2, ccw: bool, to: Point2| {
            let ([long, short], center) = (axes(self.vector(a), self.vector(b)), self.point(center));
            if is_round([long, short]) {
                return Span::Arc { center, to, ccw };
            }
            let ratio = short.length() / long.length();
            Span::Free { way: Way::Ellipse { center, long, ratio, ccw }, to }
        };
        let span = |s: Span| match s {
            Span::Line { to } => Span::Line { to: self.point(to) },
            Span::Arc { center, to, ccw } => {
                let r = to - center;
                round(center, r, r.perp(), ccw, self.point(to))
            }
            Span::Free { way: Way::Ellipse { center, long, ratio, ccw }, to } => {
                round(center, long, long.perp() * ratio, ccw, self.point(to))
            }
            Span::Free { way: Way::Cubic { a, b }, to } => {
                Span::Free { way: Way::Cubic { a: self.point(a), b: self.point(b) }, to: self.point(to) }
            }
        };
        Path::new(self.point(path.start()), &path.spans().map(span).collect::<Vec<_>>(), tol)
    }
}

/// The half axes of the ellipse that goes round by `a` and `b`, two of its half diameters where each runs along the curve at the
/// other's end: the long one first.
fn axes(a: Vec2, b: Vec2) -> [Vec2; 2] {
    // Twice the angle from `a` to an axis, by its cosine and sine.
    let (x, y) = (a.length_squared() - b.length_squared(), 2.0 * a.dot(b));
    let far = (x * x + y * y).sqrt();
    if far <= f64::EPSILON * (a.length_squared() + b.length_squared()) {
        return [a, b];
    }
    // The larger of the two halves by a root, and the other by that: neither loses its digits.
    let half = (0.5 * (1.0 + x.abs() / far)).sqrt();
    let other = 0.5 * y.abs() / (far * half);
    let (cos, sin) = if x >= 0.0 { (half, other.copysign(y)) } else { (other, half.copysign(y)) };
    [a * cos + b * sin, b * cos - a * sin]
}
