//! What a painter draws for an item: filled ink outlines, hatch rings and marks, note paper and text, each with a
//! colour.
//!
//! Geometry is in sheet units with the item's placement applied, so a painter needs only the view transform. The
//! colour of each medium lives here, once, so every client paints the same ink.

use crate::V2;
use crate::dash::{self, Piece};
use crate::fill::{self, Mark};
use crate::model::{Body, Fill, Item, Note, Place, Sticky};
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

/// The colours a pen offers besides its medium's own, by name: ink and graphite, then bright hues held a little
/// short of full colour so they sit on paper.
pub const PALETTE: [(&str, Colour); 9] = [
    ("Ink", Colour(0x1e_2026)),
    ("Graphite", Colour(0x5b_6068)),
    ("Cobalt", Colour(0x32_66c4)),
    ("Teal", Colour(0x1c_8f88)),
    ("Leaf", Colour(0x4d_963c)),
    ("Saffron", Colour(0xd9_951c)),
    ("Vermilion", Colour(0xd9_542e)),
    ("Rose", Colour(0xc9_497a)),
    ("Violet", Colour(0x6f_52be)),
];

/// The paper of a sticky note.
pub fn sticky(s: Sticky) -> Colour {
    match s {
        Sticky::Butter => Colour(0xf7_e8a4),
        Sticky::Rose => Colour(0xf6_cad6),
        Sticky::Mint => Colour(0xcb_ebd6),
        Sticky::Sky => Colour(0xcc_e0f7),
    }
}

/// What a selection is outlined in.
pub const SELECT: Rgba = Rgba(0x3266_c4ff);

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
    /// A closed outline stroked thin and dashed (a lasso, a selection).
    Frame(Vec<V2>),
    /// Lines of text. `frame` is the first line's top left, then that point moved one em along the line and one
    /// em down the page, all placed: the painter sets text at size 1 in that frame. `corners` bound it.
    Text { frame: [V2; 3], corners: [V2; 4], text: String },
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
            Geom::Text { frame, corners, .. } => Box::new(frame.iter().chain(corners).copied()),
        }
    }

    /// The part moved by `d`.
    pub fn moved(&self, d: V2) -> Part {
        let f = |p: &V2| p.plus(d);
        let all = |ps: &[V2]| ps.iter().map(f).collect();
        let geom = match &self.geom {
            Geom::Ink(p) => Geom::Ink(all(p)),
            Geom::Frame(p) => Geom::Frame(all(p)),
            Geom::Rings(rings) => Geom::Rings(rings.iter().map(|r| all(r)).collect()),
            Geom::Lines { segs, width } => {
                Geom::Lines { segs: segs.iter().map(|s| s.map(|p| f(&p))).collect(), width: *width }
            }
            Geom::Dots { at, r } => Geom::Dots { at: all(at), r: *r },
            Geom::Text { frame, corners, text } => {
                Geom::Text { frame: frame.map(|p| f(&p)), corners: corners.map(|p| f(&p)), text: text.clone() }
            }
        };
        Part { geom, colour: self.colour }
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
        Body::Note(n) => note(n, pen, &place),
    }
}

/// What a note draws: a sticky note's paper with a faint shadow, then its text in the pen's colour.
pub fn note(n: &Note, pen: Pen, place: &Place) -> Vec<Part> {
    let mut out = Vec::new();
    let corners = n.corners().map(|p| place.apply(p));
    if let Some(s) = n.sticky {
        let lift = V2::new(0.12 * n.em, -0.18 * n.em);
        let shadow = n.corners().map(|p| place.apply(p.plus(lift))).to_vec();
        out.push(Part { geom: Geom::Rings(vec![shadow]), colour: Rgba(0x1e20_2618) });
        out.push(Part { geom: Geom::Rings(vec![corners.to_vec()]), colour: Rgba(sticky(s).0 << 8 | 0xf4) });
    }
    let at = n.text_at();
    let frame = [at, V2::new(at.x + n.em, at.y), V2::new(at.x, at.y - n.em)].map(|p| place.apply(p));
    out.push(Part { geom: Geom::Text { frame, corners, text: n.text.clone() }, colour: Rgba(colour(pen).0 | 0xff) });
    out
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
