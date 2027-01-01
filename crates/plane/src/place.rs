//! Motions of the plane: moves, turns, uniform scales and mirrors of points, curves and paths.
//!
//! A motion keeps one point fixed and works about it: `p ↦ about + L·(p − about) + by`, where `L` is a turn times a
//! scale, mirrored or not. `L` is stored as numbers, never as an angle, so quarter turns, mirrors across horizontal,
//! vertical and 45° lines, and power-of-two scales have exact entries (0, ±1, ±2ⁿ). Then:
//! - the fixed point maps to itself exactly, and so does every point on a horizontal or vertical mirror line;
//! - a coordinate an exact row leaves alone is kept to the bit, and equal coordinates stay equal, so a horizontal or
//!   vertical segment stays horizontal or vertical under a quarter turn or an axis mirror;
//! - about the origin, a quarter turn or an axis mirror only swaps and negates.
//!
//! Points map one by one, so ends shared bit for bit stay shared and a closed path stays closed. A mirror changes an
//! arc's sense. A mapped curve is checked again as when it was made, so a motion that shrinks a curve below the
//! tolerance or carries it out of model space is refused.

use crate::curve::{Arc, Circle, Curve, Free, Refusal, Seg, Way};
use crate::path::{Path, Refused, Span};
use ludwig_math::tol::{Tol, in_extent};
use ludwig_math::vec::{Dir2, Point2, Vec2};

/// A move, turn, uniform scale or mirror; see the module's notes for which are exact.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// The point the linear part keeps fixed.
    about: Point2,
    /// The linear part, by rows.
    rows: [[f64; 2]; 2],
    /// The factor lengths are multiplied by.
    scale: f64,
    /// Added last.
    by: Vec2,
}

impl Motion {
    /// The motion that leaves every point where it is.
    pub const IDENTITY: Motion =
        Motion { about: Point2::ORIGIN, rows: [[1.0, 0.0], [0.0, 1.0]], scale: 1.0, by: Vec2::ZERO };

    /// A move by `by`.
    pub fn moved(by: Vec2) -> Motion {
        Motion { by, ..Motion::IDENTITY }
    }

    /// A turn about `about` by the turn `by`, `(cos a, sin a)` (from `ludwig_math::angle`: exact at quarter turns).
    pub fn turned(about: Point2, by: Dir2) -> Motion {
        let (c, s) = (by.x(), by.y());
        Motion { about, rows: [[c, -s], [s, c]], ..Motion::IDENTITY }
    }

    /// A uniform scale by `k` about `about`; refused unless `k` is finite and above zero.
    pub fn scaled(about: Point2, k: f64) -> Result<Motion, Refusal> {
        match k {
            _ if !k.is_finite() => Err(Refusal::OutOfSpace),
            _ if k <= 0.0 => Err(Refusal::Degenerate),
            _ => Ok(Motion { about, rows: [[k, 0.0], [0.0, k]], scale: k, by: Vec2::ZERO }),
        }
    }

    /// Puts the first of `from` on the first of `onto` and turns its second towards the other's; with `fit` it also scales, so the
    /// second lands on it. Refused where either two lie within the tolerance of each other.
    pub fn aligned(from: [Point2; 2], onto: [Point2; 2], fit: bool, tol: Tol) -> Result<Motion, Refusal> {
        let [u, v] = [from, onto].map(|[a, b]| b - a);
        let (long, wide) = (u.length(), v.length());
        if !(long.is_finite() && wide.is_finite()) {
            return Err(Refusal::OutOfSpace);
        }
        if long <= tol.mm() || wide <= tol.mm() {
            return Err(Refusal::Degenerate);
        }
        let turn = Dir2::new(Vec2::new(u.dot(v), u.cross(v))).ok_or(Refusal::Degenerate)?;
        let k = if fit { wide / long } else { 1.0 };
        let (c, s) = (turn.x() * k, turn.y() * k);
        Ok(Motion { about: from[0], rows: [[c, -s], [s, c]], scale: k, by: onto[0] - from[0] })
    }

    /// The mirror across the line through `a` and `b`, two points in model space farther apart than the tolerance.
    pub fn mirrored(a: Point2, b: Point2, tol: Tol) -> Result<Motion, Refusal> {
        if ![a.x, a.y, b.x, b.y].into_iter().all(in_extent) {
            return Err(Refusal::OutOfSpace);
        }
        let d = b - a;
        if d.length() <= tol.mm() {
            return Err(Refusal::Degenerate);
        }
        // The reflection's entries, cos 2φ and sin 2φ of the line's angle φ, as ratios: exact on the axes and at 45°.
        let l2 = d.x * d.x + d.y * d.y;
        let (c, s) = ((d.x * d.x - d.y * d.y) / l2, (2.0 * d.x * d.y) / l2);
        Ok(Motion { about: a, rows: [[c, s], [s, -c]], ..Motion::IDENTITY })
    }

    /// The similarity `p ↦ (a + ib)·p + by`, with points as complex numbers: a turn and a uniform scale about the
    /// origin, then a move. This is how an item's place is stored; refused unless its numbers are finite and the
    /// scale is above zero.
    pub fn similar(a: f64, b: f64, by: Vec2) -> Result<Motion, Refusal> {
        let scale = Vec2::new(a, b).length();
        if ![a, b, scale, by.x, by.y].iter().all(|v| v.is_finite()) {
            Err(Refusal::OutOfSpace)
        } else if scale == 0.0 {
            Err(Refusal::Degenerate)
        } else {
            Ok(Motion { rows: [[a, -b], [b, a]], scale, by, ..Motion::IDENTITY })
        }
    }

    /// The same after a mirror over the x axis: `(x, y) ↦ (a + ib)·(x − iy) + by`.
    pub fn flipped(a: f64, b: f64, by: Vec2) -> Result<Motion, Refusal> {
        Ok(Motion { rows: [[a, b], [b, -a]], ..Motion::similar(a, b, by)? })
    }

    /// The motion as `similar`'s numbers `(a, b, by)`, or `None` for a mirror, which no such similarity makes.
    pub fn as_similar(&self) -> Option<(f64, f64, Vec2)> {
        if self.mirrors() {
            return None;
        }
        let [[a, _], [b, _]] = self.rows;
        let fixed = |row: [f64; 2], own: f64| own - (row[0] * self.about.x + row[1] * self.about.y);
        let [rx, ry] = self.rows;
        Some((a, b, Vec2::new(fixed(rx, self.about.x), fixed(ry, self.about.y)) + self.by))
    }

    /// Whether the motion mirrors: it turns counter-clockwise into clockwise.
    pub fn mirrors(&self) -> bool {
        let [[a, b], [c, d]] = self.rows;
        a * d - b * c < 0.0
    }

    /// The factor lengths are multiplied by.
    pub fn scale(&self) -> f64 {
        self.scale
    }

    /// How a vector turns or reflects, independent of the origin and translation.
    pub fn vector(&self, v: Vec2) -> Vec2 {
        let [[a, b], [c, d]] = self.rows;
        Vec2::new(a * v.x + b * v.y, c * v.x + d * v.y)
    }

    /// Where `p` goes.
    pub fn point(&self, p: Point2) -> Point2 {
        let d = p - self.about;
        // A row that keeps its own coordinate keeps it exactly, where `about + (p − about)` could round.
        let along = |row: [f64; 2], own: f64, at: f64, keeps: bool| {
            if keeps { own } else { at + (row[0] * d.x + row[1] * d.y) }
        };
        let [rx, ry] = self.rows;
        Point2::new(
            along(rx, p.x, self.about.x, rx == [1.0, 0.0]) + self.by.x,
            along(ry, p.y, self.about.y, ry == [0.0, 1.0]) + self.by.y,
        )
    }

    /// The curve moved, checked again with the tolerance.
    pub fn curve(&self, c: &Curve, tol: Tol) -> Result<Curve, Refusal> {
        let p = |q| self.point(q);
        match c {
            Curve::Seg(s) => Seg::new(p(s.a()), p(s.b()), tol).map(Curve::Seg),
            Curve::Arc(a) => {
                Arc::new(p(a.center()), p(a.start()), p(a.end()), a.ccw() != self.mirrors(), tol).map(Curve::Arc)
            }
            Curve::Circle(k) => Circle::new(p(k.center()), k.radius() * self.scale, tol).map(Curve::Circle),
            Curve::Free(f) => Free::new(p(f.start()), self.way(f.way()), p(f.end()), tol).map(Curve::Free),
        }
    }

    /// What a free curve follows, moved.
    pub fn way(&self, way: Way) -> Way {
        way.moved(|p| self.point(p), self.mirrors())
    }

    /// The path moved, each span checked again with the tolerance; a refused one is named.
    pub fn path(&self, path: &Path, tol: Tol) -> Result<Path, Refused> {
        if let Some(circle) = path.circle() {
            let moved = Circle::new(self.point(circle.center()), circle.radius() * self.scale, tol)
                .map_err(|why| Refused { span: 0, why })?;
            return Path::from_circle(moved, tol);
        }
        let spans: Vec<Span> = path
            .spans()
            .map(|s| match s {
                Span::Line { to } => Span::Line { to: self.point(to) },
                Span::Arc { center, to, ccw } => {
                    Span::Arc { center: self.point(center), to: self.point(to), ccw: ccw != self.mirrors() }
                }
                Span::Free { way, to } => Span::Free { way: self.way(way), to: self.point(to) },
            })
            .collect();
        Path::new(self.point(path.start()), &spans, tol)
    }
}
