//! A piece of paper of a collage (PLAN A2): a hatch whose fill is paper. Its rings are where the scissors went, exactly;
//! its colour is the pen's. What shows is derived here: a soft shadow, the paper with what it is made of in it, and along
//! a torn edge the pale fibres the tear lays bare.
//!
//! A tear moves the line it follows by a field that depends on the place alone, so the two halves of a torn paper have the same
//! edge, and a piece cut again keeps its old tear. Fibres are laid the same way: they belong to the paper, not to its outline.
//! Integer hashing and plain arithmetic, so the same on every target.

use crate::grain::{ease, hash3, lerp};
use crate::hatch;
use crate::json::names;
use crate::model::{Fill, Hatch};
use crate::paint::{Geom, Part, Rgba, colour};
use crate::pen::{Colour, Opacity, Pen};
use crate::{Point2, Vec2};
use ludwig_math::area::polygon_area;
use ludwig_plane::snip::Ring;

/// What a paper is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Texture {
    /// Smooth card, one even colour.
    #[default]
    Card,
    /// Wrapping paper: short fibres, light and dark.
    Kraft,
    /// Newsprint: grey flecks.
    News,
    /// Tissue: long soft creases. It is see-through by its opacity.
    Tissue,
}

names!(Texture { Card: "card", Kraft: "kraft", News: "news", Tissue: "tissue" });

/// The paper a piece is of, and which of its edges are torn; the others are cut.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cutout {
    pub texture: Texture,
    /// Runs of torn edges, each `[ring, from, to]`: the edges `from..to` of a ring, the outer ring being 0.
    pub torn: Vec<[u32; 3]>,
}

impl Fill {
    /// This fill as `old`'s item takes it: which edges are torn is said of an outline, so a piece keeps its own.
    #[must_use]
    pub fn onto(&self, old: Option<&Fill>) -> Fill {
        let Fill::Paper(Cutout { texture, .. }) = *self else { return self.clone() };
        let torn = if let Some(Fill::Paper(own)) = old { own.torn.clone() } else { Vec::new() };
        Fill::Paper(Cutout { texture, torn })
    }
}

/// A paper of the drawer the hand takes from: its colour, what it is made of and how see-through it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Craft {
    White,
    Black,
    #[default]
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Pink,
    Kraft,
    News,
    RoseTissue,
    SkyTissue,
}

names!(Craft {
    White: "white",
    Black: "black",
    Red: "red",
    Orange: "orange",
    Yellow: "yellow",
    Green: "green",
    Blue: "blue",
    Pink: "pink",
    Kraft: "kraft",
    News: "newsprint",
    RoseTissue: "rose_tissue",
    SkyTissue: "sky_tissue",
});

impl Craft {
    /// The drawer, top to bottom.
    pub const ALL: [Craft; 12] = [
        Craft::White,
        Craft::Black,
        Craft::Red,
        Craft::Orange,
        Craft::Yellow,
        Craft::Green,
        Craft::Blue,
        Craft::Pink,
        Craft::Kraft,
        Craft::News,
        Craft::RoseTissue,
        Craft::SkyTissue,
    ];

    /// The pen that gives a piece its colour. Tissue is seen through.
    pub fn pen(self) -> Pen {
        let (rgb, texture) = self.look();
        let through = if texture == Texture::Tissue { Opacity::new(0.55) } else { None };
        Pen { colour: Some(Colour(rgb)), opacity: through.unwrap_or_default(), ..Pen::default() }
    }

    /// Its colour and what it is made of.
    pub const fn look(self) -> (u32, Texture) {
        match self {
            Craft::White => (0xf7_f5ee, Texture::Card),
            Craft::Black => (0x2b_2b2e, Texture::Card),
            Craft::Red => (0xc9_432f, Texture::Card),
            Craft::Orange => (0xe5_8330, Texture::Card),
            Craft::Yellow => (0xf0_c23f, Texture::Card),
            Craft::Green => (0x4f_8c55, Texture::Card),
            Craft::Blue => (0x2f_62ab, Texture::Card),
            Craft::Pink => (0xe9_a0b4, Texture::Card),
            Craft::Kraft => (0xbd_9363, Texture::Kraft),
            Craft::News => (0xdc_d8cb, Texture::News),
            Craft::RoseTissue => (0xec_7f9b, Texture::Tissue),
            Craft::SkyTissue => (0x6f_b0dc, Texture::Tissue),
        }
    }
}

/// The shadow under a paper that lies on the sheet. What begins with it keeps its colours on a dark sheet.
pub const SHADOW: Rgba = Rgba(0x1e20_2618);

/// How far a tear strays from its line, its samples along the line, and how wide its bare fibres are, in paper mm.
const STRAY: f64 = 1.1;
const STEP: f64 = 0.7;
const BARE: f64 = 1.3;
/// The most samples of one torn edge, and the most cells of fibres in a piece: a larger one takes them coarser.
const MOST: f64 = 2_000.0;
const CELLS: f64 = 4_000.0;

/// Why the torn runs do not fit the rings, or `None`.
pub(crate) fn fault(h: &Hatch, cut: &Cutout) -> Option<&'static str> {
    let edges = |ring: u32| match ring {
        0 => Some(h.boundary.len()),
        n => h.holes.get(n as usize - 1).map(Vec::len),
    };
    let fits = |&[ring, from, to]: &[u32; 3]| from < to && edges(ring).is_some_and(|n| to as usize <= n);
    (!cut.torn.iter().all(fits)).then_some("a torn run names edges its ring does not have")
}

/// A piece's rings for the scissors: its bends as chords, the paper on the left of each, and which edges are torn.
pub fn rings(h: &Hatch, cut: &Cutout) -> Vec<Ring> {
    let ring = |(i, corners): (usize, Vec<(Point2, u32)>)| {
        let is = |e: u32| cut.torn.iter().any(|&[r, from, to]| r as usize == i && (from..to).contains(&e));
        let mut ring: Ring = corners.into_iter().map(|(p, e)| (p, is(e))).collect();
        let at: Vec<Point2> = ring.iter().map(|c| c.0).collect();
        if (polygon_area(&at) > 0.0) != (i == 0) {
            // Turned round, an edge begins at its other corner.
            let first = ring[ring.len() - 1].1;
            for k in (1..ring.len()).rev() {
                ring[k].1 = ring[k - 1].1;
            }
            ring[0].1 = first;
            ring.reverse();
        }
        ring
    };
    hatch::chords(h, h.scale).into_iter().enumerate().map(ring).collect()
}

/// A piece of paper with these rings, the outer one first.
pub fn piece(rings: Vec<Ring>, texture: Texture, scale: f64) -> Hatch {
    let mut torn: Vec<[u32; 3]> = Vec::new();
    for (i, ring) in rings.iter().enumerate() {
        for (e, _) in ring.iter().enumerate().filter(|(_, c)| c.1) {
            let (i, e) = (i as u32, e as u32);
            match torn.last_mut() {
                Some([r, _, to]) if *r == i && *to == e => *to += 1,
                _ => torn.push([i, e, e + 1]),
            }
        }
    }
    let mut rings = rings.into_iter().map(|r| r.into_iter().map(|c| c.0).collect());
    let boundary = rings.next().unwrap_or_default();
    let fill = Fill::Paper(Cutout { texture, torn });
    Hatch { fill, boundary, holes: rings.collect(), spans: Vec::new(), scale }
}

/// A smooth value in -1..=1 at a place, `p` in cells: the same place always gives the same.
fn noise(p: Point2, salt: u32) -> f64 {
    let (x, y) = (p.x.floor(), p.y.floor());
    let at = |dx: i32, dy: i32| {
        let [v, ..] = hash3((x as i32).wrapping_add(dx) as u32, (y as i32).wrapping_add(dy) as u32, salt);
        f64::from(v) / f64::from(u32::MAX) * 2.0 - 1.0
    };
    let (u, v) = (ease(p.x - x), ease(p.y - y));
    lerp(lerp(at(0, 0), at(1, 0), u), lerp(at(0, 1), at(1, 1), u), v)
}

/// Where a tear takes a point of its line; `mm` is a paper mm in the piece's units.
fn strayed(p: Point2, mm: f64) -> Point2 {
    let cell = |c: f64| Point2::new(p.x / (c * mm), p.y / (c * mm));
    let along = |salt| 0.65 * noise(cell(6.0), salt) + 0.35 * noise(cell(1.7), salt + 1);
    p + Vec2::new(along(1), along(3)) * (STRAY * mm)
}

/// One ring as it shows: its edge, and where the paper's colour begins, which is further in along a tear.
struct Shown {
    edge: Vec<Point2>,
    face: Vec<Point2>,
}

/// A ring with its torn edges strayed and bared.
fn show(ring: &Ring, mm: f64) -> Shown {
    let n = ring.len();
    let (mut edge, mut bare) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for i in 0..n {
        let ((a, torn), b) = (ring[i], ring[(i + 1) % n].0);
        // A tear starts and ends on the line, at the corner it shares with an edge that was cut.
        let free = torn && ring[(i + n - 1) % n].1;
        edge.push(if free { strayed(a, mm) } else { a });
        bare.push(if free { width(a, mm) } else { 0.0 });
        if torn {
            let k = (a.distance(b) / (STEP * mm)).ceil().clamp(1.0, MOST) as usize;
            for j in 1..k {
                let p = a.lerp(b, j as f64 / k as f64);
                edge.push(strayed(p, mm));
                bare.push(width(p, mm));
            }
        }
    }
    let m = edge.len();
    let face = (0..m).map(|i| {
        let way = edge[(i + 1) % m] - edge[(i + m - 1) % m];
        let l = way.length();
        if bare[i] == 0.0 || l == 0.0 { edge[i] } else { edge[i] + way.perp() * (bare[i] / l) }
    });
    Shown { face: face.collect(), edge }
}

/// How wide the bare fibres are at a place.
fn width(p: Point2, mm: f64) -> f64 {
    let cell = Point2::new(p.x / (2.3 * mm), p.y / (2.3 * mm));
    BARE * mm * (0.55 + 0.45 * noise(cell, 5))
}

/// A colour most of the way to the white of bare fibres.
fn pale(c: Rgba) -> Rgba {
    let up = |shift: u32, to: u32| (((c.0 >> shift & 0xff) + 4 * to) / 5) << shift;
    Rgba(up(24, 0xfc) | up(16, 0xfa) | up(8, 0xf4) | c.0 & 0xff)
}

/// Marks of what the paper is made of, in its own units, those wholly on the piece: a colour, a width and segments each.
fn fibres(h: &Hatch, texture: Texture, mm: f64) -> Vec<(Rgba, f64, Vec<[Point2; 2]>)> {
    // The cell one fibre lies in, how long they are, how wide, and the two colours.
    let (cell, short, long, wide, tones) = match texture {
        Texture::Card => return Vec::new(),
        Texture::Kraft => (2.6, 0.7, 2.4, 0.14, [Rgba(0x4a2f_1240), Rgba(0xffef_d650)]),
        Texture::News => (1.9, 0.2, 0.9, 0.16, [Rgba(0x3a3a_3a48), Rgba(0xffff_ff58)]),
        Texture::Tissue => (9.0, 5.0, 16.0, 0.22, [Rgba(0x3020_3022), Rgba(0xffff_ff48)]),
    };
    let Some(b) = crate::hit::Bounds::of(h.boundary.iter().copied()) else { return Vec::new() };
    let size = b.max - b.min;
    let mut cell = cell * mm;
    while (size.x / cell + 2.0) * (size.y / cell + 2.0) > CELLS {
        cell *= 1.5;
    }
    let mut out = tones.map(|tone| (tone, wide * mm, Vec::new()));
    let part = |v: u32| f64::from(v & 0xffff) / 65_536.0;
    let mut y = (b.min.y / cell).floor();
    while y * cell <= b.max.y {
        let mut x = (b.min.x / cell).floor();
        while x * cell <= b.max.x {
            let [u, v, w] = hash3(x as i32 as u32, y as i32 as u32, texture as u32 + 11);
            let mid = Point2::new((x + part(u)) * cell, (y + part(v)) * cell);
            let way = Vec2::new(part(u >> 16) - 0.5, part(v >> 16) - 0.5);
            let l = way.length();
            if l > 0.0 {
                let half = way * (mm * lerp(short, long, part(w)) / (2.0 * l));
                let seg = [mid - half, mid + half];
                if seg.iter().chain([&mid]).all(|&p| hatch::contains(h, p)) {
                    out[(w >> 31) as usize].2.push(seg);
                }
            }
            x += 1.0;
        }
        y += 1.0;
    }
    out.into_iter().filter(|(.., segs)| !segs.is_empty()).collect()
}

/// What a piece draws: `place` lays its points on the sheet and `k` is how much larger it lies there.
pub(crate) fn parts(h: &Hatch, cut: &Cutout, pen: Pen, place: &dyn Fn(Point2) -> Point2, k: f64) -> Vec<Part> {
    let mm = hatch::PX_PER_MM * h.scale;
    let tone = colour(pen);
    let (mut edges, mut faces) = (Vec::new(), Vec::new());
    for ring in rings(h, cut) {
        let shown = show(&ring, mm);
        if ring.iter().any(|c| c.1) {
            faces.push(shown.face);
        } else {
            faces.push(shown.edge.clone());
        }
        edges.push(shown.edge);
    }
    let lay = |rings: &[Vec<Point2>], by: Vec2| -> Vec<Vec<Point2>> {
        rings.iter().map(|r| r.iter().map(|&p| place(p) + by).collect()).collect()
    };
    // The light comes from the top left of the sheet, however the piece lies.
    let lift = Vec2::new(0.45, -0.85) * (mm * k);
    let mut out = vec![
        Part { geom: Geom::Rings(lay(&edges, lift)), colour: SHADOW },
        Part { geom: Geom::Rings(lay(&edges, lift * 0.4)), colour: SHADOW },
        Part { geom: Geom::Rings(lay(&faces, Vec2::ZERO)), colour: tone },
    ];
    if faces != edges {
        // The band between the edge and the face, so a see-through paper is no thicker there.
        let band = lay(&edges, Vec2::ZERO).into_iter().chain(lay(&faces, Vec2::ZERO)).collect();
        out.push(Part { geom: Geom::Rings(band), colour: pale(tone) });
    }
    for (colour, width, segs) in fibres(h, cut.texture, mm) {
        let segs = segs.into_iter().map(|s| s.map(place)).collect();
        out.push(Part { geom: Geom::Lines { segs, width: width * k }, colour });
    }
    out
}
