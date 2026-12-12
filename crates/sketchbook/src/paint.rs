//! What a painter draws for an item: filled ink outlines, hatch rings and marks, note boxes, each with a colour.
//!
//! Geometry is in sheet units with the item's placement applied, so a painter needs only the view transform. The
//! colour of each medium lives here, once, so every client paints the same ink.

use crate::V2;
use crate::dash::{self, Piece};
use crate::fill::{self, Mark};
use crate::model::{Body, Fill, Item};
use crate::outline::{self, Node};
use crate::pen::{Colour, Medium, Pen, Size};

/// A colour as `0xRRGGBBAA`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba(pub u32);

/// The ink colour of a medium. Translucent media overlap darker, as on paper.
pub fn ink(m: Medium) -> Rgba {
    Rgba(match m {
        Medium::Graphite => 0x4f53_58e6,
        Medium::Fineliner => 0x1819_1dff,
        Medium::Brush => 0x1819_1df2,
        Medium::Ochre => 0x8f66_1ae6,
        Medium::BluePen => 0x2b4c_8cff,
        Medium::RedPencil => 0xa84a_2ce6,
        Medium::Marker => 0x6669_6f59,
    })
}

/// The colours a pen offers besides its medium's own, by name.
pub const PALETTE: [(&str, Colour); 7] = [
    ("Ink", Colour(0x18_191d)),
    ("Graphite", Colour(0x4f_5358)),
    ("Clay", Colour(0xa8_4a2c)),
    ("Olive", Colour(0x5e_6a3c)),
    ("Blue", Colour(0x2b_4c8c)),
    ("Ochre", Colour(0x8f_661a)),
    ("Grey", Colour(0x8a_8e95)),
];

/// What a pen draws in: its colour if it has one, else its medium's; always with the medium's opacity.
pub fn colour(pen: Pen) -> Rgba {
    let base = ink(pen.medium);
    match pen.colour {
        Some(c) => Rgba((c.0 & 0xff_ffff) << 8 | (base.0 & 0xff)),
        None => base,
    }
}

/// The tint under a hatch, so a fill reads as a region before its lines do.
fn tint(c: Rgba) -> Rgba {
    Rgba((c.0 & 0xffff_ff00) | 0x14)
}

/// Screen px a hatch line is wide at the zoom the fill was drawn at, at size medium.
const HATCH_PX: f64 = 0.9;

/// One thing to draw.
#[derive(Clone, Debug, PartialEq)]
pub enum Geom {
    /// A closed outline, filled with the non-zero rule.
    Ink(Vec<V2>),
    /// Closed rings, filled together with the even-odd rule.
    Rings(Vec<Vec<V2>>),
    /// Separate segments stroked at a width in sheet units.
    Lines { segs: Vec<[V2; 2]>, width: f64 },
    /// Round dots of a radius in sheet units.
    Dots { at: Vec<V2>, r: f64 },
    /// A closed outline stroked thin (a note's box until text is drawn).
    Frame(Vec<V2>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub geom: Geom,
    pub colour: Rgba,
}

impl Part {
    /// Every point of the part, for bounds.
    pub fn points(&self) -> Box<dyn Iterator<Item = V2> + '_> {
        match &self.geom {
            Geom::Ink(p) | Geom::Frame(p) | Geom::Dots { at: p, .. } => Box::new(p.iter().copied()),
            Geom::Rings(rings) => Box::new(rings.iter().flatten().copied()),
            Geom::Lines { segs, .. } => Box::new(segs.iter().flatten().copied()),
        }
    }
}

/// The ink of a centreline (already placed), broken by the pen's dash.
pub fn line(nodes: &[Node], pen: Pen) -> Vec<Part> {
    let colour = colour(pen);
    let pieces = dash::split(nodes, pen.dash);
    let mut dots = Vec::new();
    let mut out: Vec<Part> = Vec::with_capacity(pieces.len());
    for p in pieces {
        match p {
            Piece::Run(run) => out.push(Part { geom: Geom::Ink(outline::outline(&run)), colour }),
            Piece::Dot(at) => dots.push(at),
        }
    }
    if !dots.is_empty() {
        out.push(Part { geom: Geom::Dots { at: dots, r: dash::width(nodes) / 2.0 }, colour });
    }
    out
}

/// What to draw for an item, with its placement applied.
pub fn item(item: &Item, line: &[Node]) -> Vec<Part> {
    let place = item.place;
    let pen = item.pen();
    match &item.body {
        Body::Stroke(_) | Body::Line(_) => self::line(line, pen),
        Body::Fill(f) => fill(f, pen, &|p| place.apply(p), place.scale()),
        Body::Note(n) => {
            let (a, e) = (n.at, n.extent);
            let corners = [a, V2::new(a.x + e.x, a.y), a.plus(e), V2::new(a.x, a.y + e.y)];
            vec![Part { geom: Geom::Frame(corners.iter().map(|c| place.apply(*c)).collect()), colour: colour(pen) }]
        }
    }
}

/// What a fill draws: its region tinted, then its hatch; a solid fill is one translucent region.
pub fn fill(f: &Fill, pen: Pen, place: &dyn Fn(V2) -> V2, k: f64) -> Vec<Part> {
    let c = colour(pen);
    let size: Size = pen.size;
    let rings: Vec<Vec<V2>> = fill::rings(f).map(|r| r.iter().map(|p| place(*p)).collect()).collect();
    if f.pattern == fill::Pattern::Solid {
        return vec![Part { geom: Geom::Rings(rings), colour: Rgba((c.0 & 0xffff_ff00) | 0x8c) }];
    }
    let width = HATCH_PX * size.factor() * f.scale * k;
    let (mut segs, mut dots) = (Vec::new(), Vec::new());
    for m in fill::hatch(f, size) {
        match m {
            Mark::Dash(a, b) => segs.push([place(a), place(b)]),
            Mark::Dot(p) => dots.push(place(p)),
        }
    }
    let mut out = vec![Part { geom: Geom::Rings(rings), colour: tint(c) }];
    if !segs.is_empty() {
        out.push(Part { geom: Geom::Lines { segs, width }, colour: c });
    }
    if !dots.is_empty() {
        out.push(Part { geom: Geom::Dots { at: dots, r: width }, colour: c });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_medium_has_a_visible_ink() {
        for m in Medium::ALL {
            assert!(ink(m).0 & 0xff >= 0x40, "{m:?}");
            assert!(tint(ink(m)).0 & 0xff < ink(m).0 & 0xff);
        }
    }

    #[test]
    fn a_colour_keeps_the_medium_opacity() {
        let pen = Pen { medium: Medium::Marker, colour: Some(Colour(0xa8_4a2c)), ..Pen::default() };
        assert_eq!(colour(pen), Rgba(0xa84a_2c59));
        assert_eq!(colour(Pen { colour: None, ..pen }), ink(Medium::Marker));
    }

    #[test]
    fn a_dashed_line_is_several_inks() {
        let nodes: Vec<Node> = (0..=20).map(|i| Node { at: V2::new(i as f64, 0.0), r: 0.5 }).collect();
        let solid = line(&nodes, Pen::default());
        assert_eq!(solid.len(), 1);
        let dashed = line(&nodes, Pen { dash: crate::pen::Dash::Dashed, ..Pen::default() });
        assert_eq!(dashed.len(), 2);
        let dotted = line(&nodes, Pen { dash: crate::pen::Dash::Dotted, ..Pen::default() });
        assert!(matches!(&dotted[..], [Part { geom: Geom::Dots { at, .. }, .. }] if at.len() == 7));
    }
}
