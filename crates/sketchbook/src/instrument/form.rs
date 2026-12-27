//! Instruments as data: each [`Form`] is one instrument in its own mm, x along its drawing edge from its zero, y a
//! quarter turn counter-clockwise. Sizes follow common drafting stock, each under the width of a small laptop's
//! screen at true size (D12): a 200 mm scale rule, a 200 mm 45° square, a 250 mm 30/60° square, a drafting head
//! with 200 and 150 mm rules, a 150 mm protractor and a shape template. Made in another size ([`super::size`]), a
//! rule is longer or shorter and no wider. The glasses and the cocktail glass are in [`super::glass`].

use super::Kind;
use super::edge::{Edge, Sector};
use super::{glass, template};
use crate::{Dir2, Point2, Vec2};
use ludwig_book::paint::Rgba;
use ludwig_math::angle;

/// How an instrument keeps its size on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sizing {
    /// Its mm are mm of glass: the same size on screen at any zoom, like a rule lying on the tablet.
    Glass,
    /// Its mm are mm of paper: it zooms with the sheet, so its holes keep their paper size.
    Paper,
}

/// An engraved scale along a straight edge, from its zero `a` toward `b`. Ticks run `inward` (a unit vector into
/// the body); figures stand upright toward `up`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    pub a: Point2,
    pub b: Point2,
    pub inward: Dir2,
    pub up: Dir2,
}

/// An engraved degree dial: ticks inward from radius `r` about `c`, every `step` degrees from `from` to `to`
/// (in the instrument's own angles), longer each 5° and figured each 10° when `step` is 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dial {
    pub c: Point2,
    pub r: f64,
    pub from: i32,
    pub to: i32,
    pub step: i32,
}

/// A metal part: rings filled as brushed metal of a base colour. A bar is one ring of four corners, the first and
/// the last across the bar at one end, and is shaded across its length; any other part is lit as a round.
#[derive(Clone, Debug, PartialEq)]
pub struct Metal {
    pub rings: Vec<Vec<Point2>>,
    pub colour: Rgba,
}

/// Fixed engraved text: centred at `at`, `em` mm high, upright toward `up`.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub at: Point2,
    pub em: f64,
    pub up: Dir2,
    pub text: String,
}

/// A round lens: what lies beneath it is shown `power` times larger about its centre, under its `tint`. A thick
/// glass edge, `edge` mm wide inside the rim (0 for none), shows it smaller there. A liquid's light moves slowly;
/// glass is still.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    pub c: Point2,
    pub r: f64,
    pub power: f64,
    pub edge: f64,
    pub tint: Rgba,
    pub liquid: bool,
}

pub const STEEL: Rgba = Rgba(0x9aa3_abff);
pub const BRASS: Rgba = Rgba(0xb08d_57ff);

/// One instrument in its own mm.
#[derive(Clone, Debug, PartialEq)]
pub struct Form {
    pub kind: Kind,
    pub sizing: Sizing,
    /// Acrylic pieces, each its rings filled even-odd (an outline and its windows).
    pub pieces: Vec<Vec<Vec<Point2>>>,
    pub metal: Vec<Metal>,
    /// Lenses, drawn first: what lies beneath shows through them enlarged.
    pub lenses: Vec<Lens>,
    /// What a stroke can be held to.
    pub edges: Vec<Edge>,
    pub scales: Vec<Scale>,
    pub dials: Vec<Dial>,
    /// Fixed engraved lines.
    pub marks: Vec<[Point2; 2]>,
    pub labels: Vec<Label>,
    /// Where a press turns the instrument: a disc, centre and radius.
    pub grip: (Point2, f64),
    /// Where a press resizes it: a square that shows the size sign, centre and half side ([`super::size`]).
    pub knob: Option<(Point2, f64)>,
    /// The size it is made in, a factor on its standard make (1 for a fixed instrument).
    pub size: f64,
    /// The point it turns about, and grows from.
    pub pivot: Point2,
}

/// Body bands of the set squares: how far the window stands in from the outline.
const BAND: f64 = 32.0;
/// The most of a set square's inradius its band takes, so that a small one keeps a window.
const BAND_MOST: f64 = 0.78;
/// A rule's width.
const WIDTH: f64 = 32.0;
/// The size knob's half side.
const KNOB: f64 = 5.0;

pub(super) fn v(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Point2> {
    vec![v(x0, y0), v(x1, y0), v(x1, y1), v(x0, y1)]
}

/// A circle of radius `r` about `c` as a ring of 96 points.
pub fn ring(c: Point2, r: f64) -> Vec<Point2> {
    angle::circle(2).into_iter().map(|d| c + d * r).collect()
}

fn line(a: Point2, b: Point2) -> Edge {
    Edge::Line { a, b }
}

impl Form {
    pub fn of(kind: Kind) -> Form {
        Form::sized(kind, 1.0)
    }

    /// An instrument made in a size ([`super::size`]); a fixed one has one size.
    pub fn sized(kind: Kind, size: f64) -> Form {
        let size = if super::size::sized(kind) { size } else { 1.0 };
        let mut f = match kind {
            Kind::Rule => rule(200.0 * size),
            Kind::Square45 => square(141.421_356_237_309_5 * size, 141.421_356_237_309_5 * size, Kind::Square45),
            Kind::Square60 => square(250.0 * size, 144.337_567_297_406_4 * size, Kind::Square60),
            Kind::Head => head(200.0 * size, 150.0 * size),
            Kind::Protractor => protractor(super::size::DIAMETER / 2.0 * size),
            Kind::Template => template::form(size),
            Kind::Glasses => glass::glasses(),
            Kind::Cocktail => glass::cocktail(),
        };
        f.size = size;
        f
    }

    /// The outline's corners in instrument mm: every point of every piece and metal part.
    pub fn bounds(&self) -> (Point2, Point2) {
        let pts = self.pieces.iter().flatten().chain(self.metal.iter().flat_map(|m| &m.rings)).flatten();
        pts.fold((v(f64::MAX, f64::MAX), v(f64::MIN, f64::MIN)), |(lo, hi), p| {
            (v(lo.x.min(p.x), lo.y.min(p.y)), v(hi.x.max(p.x), hi.y.max(p.y)))
        })
    }

    /// A point of the instrument in shares of its bounds, which name the same place on it in any size.
    pub fn share(&self, p: Point2) -> Vec2 {
        let (lo, hi) = self.bounds();
        Vec2::new((p.x - lo.x) / (hi.x - lo.x), (p.y - lo.y) / (hi.y - lo.y))
    }

    /// The point at a share of its bounds.
    pub fn at_share(&self, s: Vec2) -> Point2 {
        let (lo, hi) = self.bounds();
        v(lo.x + s.x * (hi.x - lo.x), lo.y + s.y * (hi.y - lo.y))
    }
}

pub(super) fn bare(kind: Kind, sizing: Sizing, grip: (Point2, f64), pivot: Point2) -> Form {
    Form {
        kind,
        sizing,
        pieces: Vec::new(),
        metal: Vec::new(),
        lenses: Vec::new(),
        edges: Vec::new(),
        scales: Vec::new(),
        dials: Vec::new(),
        marks: Vec::new(),
        labels: Vec::new(),
        grip,
        knob: None,
        size: 1.0,
        pivot,
    }
}

/// A flat scale rule: its drawing edge along y = 0 with the scale from its zero, the back edge also true.
fn rule(len: f64) -> Form {
    let mut f = bare(Kind::Rule, Sizing::Glass, (v(len - 16.0, WIDTH / 2.0), 9.0), Point2::default());
    f.knob = Some((v(len - 36.0, WIDTH / 2.0), KNOB));
    f.pieces.push(vec![rect(0.0, 0.0, len, WIDTH)]);
    f.edges = vec![
        line(v(0.0, 0.0), v(len, 0.0)),
        line(v(len, WIDTH), v(0.0, WIDTH)),
        line(v(len, 0.0), v(len, WIDTH)),
        line(v(0.0, WIDTH), v(0.0, 0.0)),
    ];
    f.scales.push(Scale { a: v(0.0, 0.0), b: v(len - 32.0, 0.0), inward: Dir2::Y, up: Dir2::Y });
    f
}

/// A set square with its right angle at the zero, legs `w` along x and `h` along y, and a window that keeps a band
/// of even width: the outline shrunk about its incentre.
fn square(w: f64, h: f64, kind: Kind) -> Form {
    let hyp = (w * w + h * h).sqrt();
    let r = (w + h - hyp) / 2.0; // the inradius
    let band = BAND.min(BAND_MOST * r);
    let k = (r - band) / r;
    let incentre = v(r, r);
    let inner = [v(0.0, 0.0), v(w, 0.0), v(0.0, h)].map(|p| incentre + (p - incentre) * k);
    // The signs stand clear of both scales' figures in the smallest too, there partly over the window.
    let grip = v(w - 3.2 * band, 0.42 * BAND);
    let mut f = bare(kind, Sizing::Glass, (grip, 9.0), Point2::default());
    f.knob = Some((v((grip.x - 20.0).max(14.0), grip.y), KNOB));
    f.pieces.push(vec![vec![v(0.0, 0.0), v(w, 0.0), v(0.0, h)], inner.to_vec()]);
    f.edges = vec![line(v(0.0, 0.0), v(w, 0.0)), line(v(0.0, h), v(0.0, 0.0)), line(v(w, 0.0), v(0.0, h))];
    f.edges.extend([line(inner[1], inner[0]), line(inner[0], inner[2]), line(inner[2], inner[1])]);
    f.scales.push(Scale { a: v(0.0, 0.0), b: v(w - 2.2 * band, 0.0), inward: Dir2::Y, up: Dir2::Y });
    f.scales.push(Scale { a: v(0.0, 0.0), b: v(0.0, h - 2.2 * band), inward: Dir2::X, up: Dir2::X });
    // The angles, engraved where the band is widest.
    let figure = if kind == Kind::Square45 { "45°" } else { "30°" };
    let at = v(w - 2.0 * band, 0.42 * band);
    f.labels.push(Label { at, em: 5.0, up: Dir2::Y, text: figure.into() });
    f
}

/// A drafting machine's head: a 200 mm rule along +x and a 150 mm rule along +y, their true edges meeting at the
/// zero, the bodies outside the square they make, and the protractor disc at the corner, which turns it and leaves the
/// zero free.
fn head(long: f64, short: f64) -> Form {
    let hub = v(-WIDTH / 2.0, -WIDTH / 2.0);
    let disc = 22.0; // the zero is 22.6 mm from the hub
    let mut f = bare(Kind::Head, Sizing::Glass, (hub, disc), Point2::default());
    f.knob = Some((v(24.0, hub.y), KNOB));
    f.pieces.push(vec![rect(0.0, -WIDTH, long, 0.0)]);
    f.pieces.push(vec![rect(-WIDTH, 0.0, 0.0, short)]);
    f.edges = vec![
        line(v(long, 0.0), v(0.0, 0.0)),
        line(v(0.0, 0.0), v(0.0, short)),
        line(v(0.0, 0.0), v(0.0, -WIDTH)),
        line(v(0.0, -WIDTH), v(long, -WIDTH)),
        line(v(long, -WIDTH), v(long, 0.0)),
        line(v(0.0, short), v(-WIDTH, short)),
        line(v(-WIDTH, short), v(-WIDTH, 0.0)),
        line(v(-WIDTH, 0.0), v(0.0, 0.0)),
        Edge::Arc { c: hub, r: disc, sector: None, inset: false },
    ];
    f.scales.push(Scale { a: v(0.0, 0.0), b: v(long - 24.0, 0.0), inward: -Dir2::Y, up: Dir2::Y });
    f.scales.push(Scale { a: v(0.0, 0.0), b: v(0.0, short - 24.0), inward: -Dir2::X, up: -Dir2::X });
    f.metal.push(Metal { rings: vec![ring(hub, disc), ring(hub, 7.0)], colour: STEEL });
    f.metal.push(Metal { rings: vec![ring(hub, 6.0)], colour: BRASS });
    f.dials.push(Dial { c: hub, r: disc - 2.0, from: 0, to: 345, step: 15 });
    f
}

/// A 180° protractor of radius `r`: its base on y = 0 with the centre mark at the zero, the grip above it and the
/// size knob beside the grip.
fn protractor(r: f64) -> Form {
    let mut f = bare(Kind::Protractor, Sizing::Glass, (v(0.0, 0.32 * r), 9.0), Point2::default());
    f.knob = Some((v(20.0, 0.32 * r), KNOB));
    let half: Vec<Point2> = angle::circle(2).into_iter().take(49).map(|d| Point2::ORIGIN + d * r).collect();
    f.pieces.push(vec![half]);
    f.edges = vec![
        Edge::Rays { c: Point2::default() },
        Edge::Arc { c: Point2::default(), r, sector: Some(Sector { start: Dir2::X, quarter: false }), inset: false },
        line(v(-r, 0.0), v(r, 0.0)),
    ];
    f.dials.push(Dial { c: Point2::default(), r, from: 0, to: 180, step: 1 });
    // The centre mark and the base line through it.
    f.marks = vec![[v(-4.0, 0.0), v(4.0, 0.0)], [v(0.0, 0.0), v(0.0, 6.0)], [v(-r + 12.0, 0.6), v(r - 12.0, 0.6)]];
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_square_windows_keep_an_even_band() {
        for kind in [Kind::Square45, Kind::Square60] {
            let f = Form::of(kind);
            let inner = &f.pieces[0][1];
            // Each window corner stands BAND clear of the two legs it faces.
            assert!((inner[0].x - BAND).abs() < 1e-9 && (inner[0].y - BAND).abs() < 1e-9, "{kind:?}");
            let Edge::Line { a, b } = f.edges[2] else { panic!("a hypotenuse") };
            let n = (b - a).perp() * (1.0 / b.distance(a));
            assert!(((inner[1] - a).dot(n).abs() - BAND).abs() < 1e-9, "{kind:?}");
        }
        let f = Form::of(Kind::Square45);
        let Edge::Line { a, b } = f.edges[2] else { panic!() };
        assert!((a.distance(b) - 200.0).abs() < 1e-9);
    }

    #[test]
    fn every_form_turns_about_a_point_inside_its_bounds() {
        for kind in Kind::ALL {
            let f = Form::of(kind);
            let (lo, hi) = f.bounds();
            assert!(lo.x <= f.pivot.x && f.pivot.x <= hi.x && lo.y <= f.pivot.y && f.pivot.y <= hi.y, "{kind:?}");
            let solid = !f.pieces.is_empty() || !f.metal.is_empty();
            assert!(!f.edges.is_empty() && solid, "{kind:?}");
        }
    }
}
