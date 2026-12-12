//! The shape template: a plate of holes in paper mm, so a 10 mm circle is 10 mm on the sheet at any zoom. Three
//! rows: circles, small circles and squares, isometric ellipses and small squares; each hole has its size engraved
//! below it and centring marks on its axes, and the lower edge carries a mm scale.

use super::Kind;
use super::edge::Edge;
use super::form::{Form, Label, Scale, Sizing, ring};
use crate::V2;
use crate::angle;
use crate::model::Hole;

/// A hole as the plate lists it.
#[derive(Clone, Copy)]
enum Cut {
    Circle(f64),
    Square(f64),
    /// An isometric ellipse by its long axis; the short one is that over √3.
    Ellipse(f64),
}

impl Cut {
    fn size(self) -> V2 {
        match self {
            Cut::Circle(d) | Cut::Square(d) => V2::new(d, d),
            Cut::Ellipse(d) => V2::new(d, d / 3.0_f64.sqrt()),
        }
    }

    fn figure(self) -> f64 {
        match self {
            Cut::Circle(d) | Cut::Square(d) | Cut::Ellipse(d) => d,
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

/// Paper mm: the plate's width, its margin, the gap between holes and rows, the band under a hole for its
/// figure, the band along the lower edge for the scale, and the corner radius.
const WIDTH: f64 = 200.0;
const MARGIN: f64 = 8.0;
const GAP: f64 = 5.0;
const FIGURE: f64 = 4.5;
const SCALE: f64 = 10.0;
const CORNER: f64 = 5.0;
/// A centring mark stands this far off its hole and is this long.
const MARK: (f64, f64) = (0.8, 1.6);

pub fn form() -> Form {
    let height = MARGIN
        + ROWS.iter().map(|row| row.iter().map(|c| c.size().y).fold(0.0, f64::max) + FIGURE).sum::<f64>()
        + GAP * ROWS.len() as f64
        + SCALE;
    let (hw, hh) = (WIDTH / 2.0, height / 2.0);
    let mut rings = vec![rounded(hw, hh, CORNER)];
    let (mut edges, mut marks, mut labels) = (Vec::new(), Vec::new(), Vec::new());
    let mut top = hh - MARGIN;
    let mut grip = V2::default();
    for (i, row) in ROWS.iter().enumerate() {
        let h = row.iter().map(|c| c.size().y).fold(0.0, f64::max);
        let span = row.iter().map(|c| c.size().x).sum::<f64>() + GAP * (row.len() - 1) as f64;
        let y = top - h / 2.0;
        let mut x = -span / 2.0;
        for &cut in *row {
            let size = cut.size();
            let c = V2::new(x + size.x / 2.0, y);
            x += size.x + GAP;
            let (ring_, edge) = match cut {
                Cut::Circle(d) => (ring(c, d / 2.0), Edge::Arc { c, r: d / 2.0, half: V2::default() }),
                Cut::Square(_) => (square(c, size), Edge::Hole { hole: Hole::Square, c, size }),
                Cut::Ellipse(_) => (ellipse(c, size), Edge::Hole { hole: Hole::Ellipse, c, size }),
            };
            rings.push(ring_);
            edges.push(edge);
            let (rx, ry) = (size.x / 2.0, size.y / 2.0);
            for (d, r) in
                [(V2::new(1.0, 0.0), rx), (V2::new(-1.0, 0.0), rx), (V2::new(0.0, 1.0), ry), (V2::new(0.0, -1.0), ry)]
            {
                marks.push([c.plus(d.scale(r + MARK.0)), c.plus(d.scale(r + MARK.0 + MARK.1))]);
            }
            let at = V2::new(c.x, y - h / 2.0 - FIGURE / 2.0);
            labels.push(Label { at, em: 2.2, up: V2::new(0.0, 1.0), text: format!("{}", cut.figure() as u32) });
        }
        if i == 1 {
            grip = V2::new((span / 2.0 + hw) / 2.0, y);
        }
        top -= h + FIGURE + GAP;
    }
    let (lo, hi) = (V2::new(-hw + CORNER, -hh), V2::new(hw - CORNER, -hh));
    edges.push(Edge::Line { a: lo, b: hi });
    edges.push(Edge::Line { a: V2::new(-hw + CORNER, hh), b: V2::new(hw - CORNER, hh) });
    let mut f = Form {
        kind: Kind::Template,
        sizing: Sizing::Paper,
        pieces: vec![rings],
        metal: Vec::new(),
        edges,
        scales: vec![Scale {
            a: V2::new(-hw + 2.0 * CORNER, -hh),
            b: V2::new(hw - 4.0 * CORNER, -hh),
            inward: V2::new(0.0, 1.0),
            up: V2::new(0.0, 1.0),
        }],
        dials: Vec::new(),
        marks,
        labels,
        grip: (grip, 7.0),
        pivot: V2::default(),
    };
    f.labels.push(Label {
        at: V2::new(hw - 2.0 * CORNER, -hh + 3.0),
        em: 2.2,
        up: V2::new(0.0, 1.0),
        text: "mm".into(),
    });
    f
}

/// A rectangle of half sizes `hw` × `hh` about the zero with round corners of radius `r`.
fn rounded(hw: f64, hh: f64, r: f64) -> Vec<V2> {
    let quarter: Vec<V2> = angle::circle(1).into_iter().take(13).collect();
    let corners =
        [V2::new(hw - r, hh - r), V2::new(-hw + r, hh - r), V2::new(-hw + r, -hh + r), V2::new(hw - r, -hh + r)];
    let mut out = Vec::new();
    for (q, c) in corners.iter().enumerate() {
        for d in &quarter {
            let d = (0..q).fold(*d, |v, _| v.perp());
            out.push(c.plus(d.scale(r)));
        }
    }
    out
}

fn square(c: V2, size: V2) -> Vec<V2> {
    let (x, y) = (size.x / 2.0, size.y / 2.0);
    vec![c.plus(V2::new(-x, -y)), c.plus(V2::new(x, -y)), c.plus(V2::new(x, y)), c.plus(V2::new(-x, y))]
}

fn ellipse(c: V2, size: V2) -> Vec<V2> {
    angle::circle(2).into_iter().map(|d| c.plus(V2::new(d.x * size.x / 2.0, d.y * size.y / 2.0))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plate_holds_every_hole_clear_of_the_others_and_its_edge() {
        let f = form();
        let (lo, hi) = f.bounds();
        assert!((hi.x - lo.x - WIDTH).abs() < 1e-9);
        let boxes: Vec<(V2, V2)> = f.pieces[0][1..]
            .iter()
            .map(|r| {
                r.iter().fold((V2::new(f64::MAX, f64::MAX), V2::new(f64::MIN, f64::MIN)), |(a, b), p| {
                    (V2::new(a.x.min(p.x), a.y.min(p.y)), V2::new(b.x.max(p.x), b.y.max(p.y)))
                })
            })
            .collect();
        assert_eq!(boxes.len(), ROWS.iter().map(|r| r.len()).sum::<usize>());
        for (i, a) in boxes.iter().enumerate() {
            assert!(a.0.x > lo.x + 4.0 && a.1.x < hi.x - 4.0 && a.0.y > lo.y + SCALE && a.1.y < hi.y - 4.0, "{i}");
            for b in &boxes[i + 1..] {
                let apart =
                    a.1.x + GAP - 1e-9 <= b.0.x || b.1.x + GAP - 1e-9 <= a.0.x || a.1.y < b.0.y || b.1.y < a.0.y;
                assert!(apart, "{a:?} {b:?}");
            }
        }
        let (g, r) = f.grip;
        assert!(
            boxes.iter().all(|b| g.x - r > b.1.x || g.y + r < b.0.y || g.y - r > b.1.y),
            "the grip is on plain plate"
        );
    }
}
