//! The shape template: a plate of holes in paper mm, so a 10 mm circle is 10 mm on the sheet at any zoom. Three
//! rows: circles, small circles and squares, isometric ellipses and small squares; each hole has its size engraved
//! below it and centring marks on its axes, and the lower edge carries a mm scale. It comes in a few sizes
//! ([`super::size`]): the holes grow, the lettering and the margins do not, and the figures read the holes' true size.

use super::Kind;
use super::edge::{Edge, Sector};
use super::form::{Form, Label, Scale, Sizing, ring};
use super::ticks::decimal;
use crate::{Dir2, Point2, Vec2};
use ludwig_book::model::Hole;
use ludwig_math::angle;

/// A hole as the plate lists it.
#[derive(Clone, Copy)]
enum Cut {
    Circle(f64),
    Square(f64),
    /// An isometric ellipse by its long axis; the short one is that over √3.
    Ellipse(f64),
}

impl Cut {
    /// Its size on a plate of size `s`.
    fn size(self, s: f64) -> Vec2 {
        match self {
            Cut::Circle(d) | Cut::Square(d) => Vec2::new(d, d) * s,
            Cut::Ellipse(d) => Vec2::new(d, d / 3.0_f64.sqrt()) * s,
        }
    }
}

const ROWS: [&[Cut]; 3] = [
    &[
        Cut::Circle(36.0),
        Cut::Circle(30.0),
        Cut::Circle(25.0),
        Cut::Circle(20.0),
        Cut::Circle(15.0),
        Cut::Circle(12.0),
        Cut::Circle(10.0),
    ],
    &[
        Cut::Circle(8.0),
        Cut::Circle(6.0),
        Cut::Circle(5.0),
        Cut::Circle(4.0),
        Cut::Circle(3.0),
        Cut::Circle(2.0),
        Cut::Square(24.0),
        Cut::Square(20.0),
        Cut::Square(16.0),
        Cut::Square(12.0),
    ],
    &[
        Cut::Ellipse(24.0),
        Cut::Ellipse(20.0),
        Cut::Ellipse(16.0),
        Cut::Ellipse(12.0),
        Cut::Ellipse(10.0),
        Cut::Ellipse(8.0),
        Cut::Ellipse(6.0),
        Cut::Square(10.0),
        Cut::Square(8.0),
        Cut::Square(6.0),
        Cut::Square(4.0),
    ],
];

/// Paper mm: the plate's side margin beside its widest row (200 mm wide at size 1), its top margin, the gap between
/// holes and rows, the band under a hole for its figure, the band along the lower edge for the scale, and the
/// corner radius.
const SIDE: f64 = 11.0;
const MARGIN: f64 = 8.0;
const GAP: f64 = 5.0;
const FIGURE: f64 = 4.5;
const SCALE: f64 = 10.0;
const CORNER: f64 = 5.0;
/// A centring mark stands this far off its hole and is this long.
const MARK: (f64, f64) = (0.8, 1.6);

/// The plate at size `s`.
pub fn form(s: f64) -> Form {
    let tall = |row: &[Cut]| row.iter().map(|c| c.size(s).y).fold(0.0, f64::max);
    let span = |row: &[Cut]| row.iter().map(|c| c.size(s).x).sum::<f64>() + GAP * (row.len() - 1) as f64;
    let height = MARGIN + ROWS.iter().map(|row| tall(row) + FIGURE).sum::<f64>() + GAP * ROWS.len() as f64 + SCALE;
    let hw = ROWS.iter().map(|row| span(row)).fold(0.0, f64::max) / 2.0 + SIDE;
    let hh = height / 2.0;
    let rim = rounded(hw, hh, CORNER);
    let mut rings = vec![rim.iter().flat_map(Edge::path).collect()];
    let (mut edges, mut marks, mut labels) = (Vec::new(), Vec::new(), Vec::new());
    let mut top = hh - MARGIN;
    let mut grip = Point2::default();
    for (i, row) in ROWS.iter().enumerate() {
        let (h, span) = (tall(row), span(row));
        let y = top - h / 2.0;
        let mut x = -span / 2.0;
        for &cut in *row {
            let size = cut.size(s);
            let c = Point2::new(x + size.x / 2.0, y);
            x += size.x + GAP;
            let (ring_, edge) = match cut {
                Cut::Circle(_) => (ring(c, size.x / 2.0), Edge::Arc { c, r: size.x / 2.0, sector: None, inset: true }),
                Cut::Square(_) => (square(c, size), Edge::Hole { hole: Hole::Square, c, size }),
                Cut::Ellipse(_) => (ellipse(c, size), Edge::Hole { hole: Hole::Ellipse, c, size }),
            };
            rings.push(ring_);
            edges.push(edge);
            let (rx, ry) = (size.x / 2.0, size.y / 2.0);
            for (d, r) in [(Dir2::X, rx), (-Dir2::X, rx), (Dir2::Y, ry), (-Dir2::Y, ry)] {
                marks.push([c + d * (r + MARK.0), c + d * (r + MARK.0 + MARK.1)]);
            }
            let at = Point2::new(c.x, y - h / 2.0 - FIGURE / 2.0);
            let text = decimal((size.x * 10.0).round() as i64, -1);
            labels.push(Label { at, em: 2.2, up: Dir2::Y, text });
        }
        if i == 1 {
            grip = Point2::new((span / 2.0 + hw) / 2.0, y);
        }
        top -= h + FIGURE + GAP;
    }
    edges.extend(rim);
    let mut f = Form {
        kind: Kind::Template,
        sizing: Sizing::Paper,
        pieces: vec![rings],
        metal: Vec::new(),
        lenses: Vec::new(),
        edges,
        scales: vec![Scale {
            a: Point2::new(-hw + 2.0 * CORNER, -hh),
            b: Point2::new(hw - 4.0 * CORNER, -hh),
            inward: Dir2::Y,
            up: Dir2::Y,
        }],
        dials: Vec::new(),
        marks,
        labels,
        grip: (grip, 7.0),
        knob: Some((Point2::new(-grip.x, grip.y), 5.0)),
        size: s,
        pivot: Point2::default(),
    };
    f.labels.push(Label { at: Point2::new(hw - 2.0 * CORNER, -hh + 3.0), em: 2.2, up: Dir2::Y, text: "mm".into() });
    f
}

/// A rectangle of half sizes `hw` × `hh` about the zero with round corners of radius `r`.
fn rounded(hw: f64, hh: f64, r: f64) -> Vec<Edge> {
    let corners = [
        Point2::new(hw - r, hh - r),
        Point2::new(-hw + r, hh - r),
        Point2::new(-hw + r, -hh + r),
        Point2::new(hw - r, -hh + r),
    ];
    let dirs = [Dir2::X, Dir2::Y, -Dir2::X, -Dir2::Y];
    let mut out = Vec::with_capacity(8);
    for (i, start) in dirs.into_iter().enumerate() {
        let c = corners[i];
        let d = start.perp();
        let sector = Some(Sector { start, quarter: true });
        out.push(Edge::Arc { c, r, sector, inset: false });
        out.push(Edge::Line { a: c + d * r, b: corners[(i + 1) % 4] + d * r });
    }
    out
}

fn square(c: Point2, size: Vec2) -> Vec<Point2> {
    let (x, y) = (size.x / 2.0, size.y / 2.0);
    vec![c + Vec2::new(-x, -y), c + Vec2::new(x, -y), c + Vec2::new(x, y), c + Vec2::new(-x, y)]
}

fn ellipse(c: Point2, size: Vec2) -> Vec<Point2> {
    angle::circle(2).into_iter().map(|d| c + Vec2::new(d.x() * size.x / 2.0, d.y() * size.y / 2.0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plate_holds_every_hole_clear_of_the_others_and_its_edge_in_every_size() {
        for s in [0.75, 1.0, 1.5, 2.0] {
            let f = form(s);
            let (lo, hi) = f.bounds();
            if s == 1.0 {
                assert!((hi.x - lo.x - 200.0).abs() < 1e-9);
            }
            let boxes: Vec<(Point2, Point2)> = f.pieces[0][1..]
                .iter()
                .map(|r| {
                    r.iter().fold((Point2::new(f64::MAX, f64::MAX), Point2::new(f64::MIN, f64::MIN)), |(a, b), p| {
                        (Point2::new(a.x.min(p.x), a.y.min(p.y)), Point2::new(b.x.max(p.x), b.y.max(p.y)))
                    })
                })
                .collect();
            assert_eq!(boxes.len(), ROWS.iter().map(|r| r.len()).sum::<usize>());
            for (i, a) in boxes.iter().enumerate() {
                let inside = a.0.x > lo.x + 4.0 && a.1.x < hi.x - 4.0 && a.0.y > lo.y + SCALE && a.1.y < hi.y - 4.0;
                assert!(inside, "{s} {i}");
                for b in &boxes[i + 1..] {
                    let apart =
                        a.1.x + GAP - 1e-9 <= b.0.x || b.1.x + GAP - 1e-9 <= a.0.x || a.1.y < b.0.y || b.1.y < a.0.y;
                    assert!(apart, "{a:?} {b:?}");
                }
            }
            // The grip and the knob lie on plain plate, clear of the holes' centring marks.
            let clear = MARK.0 + MARK.1;
            let (g, r) = f.grip;
            let (k, h) = f.knob.unwrap();
            for (c, r) in [(g, r), (k, h * 2f64.sqrt())] {
                let off = |b: &(Point2, Point2)| {
                    c.x - r > b.1.x + clear || c.x + r < b.0.x - clear || c.y + r < b.0.y || c.y - r > b.1.y
                };
                assert!(boxes.iter().all(off) && c.x + r < hi.x && c.x - r > lo.x, "{s} {c:?}");
            }
        }
        let first = |s| form(s).labels[0].text.clone();
        assert_eq!([first(0.75), first(1.0), first(1.5), first(2.0)], ["27", "36", "54", "72"], "true figures");
    }
}
