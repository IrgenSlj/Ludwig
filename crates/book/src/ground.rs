//! What a painter draws for a sheet itself: the paper under its items and the edge around them.
//!
//! A sheet is a layer of paper. Its [`Ground`] is the stock's tone (opaque for paper, the sheet's veil for trace),
//! how much tooth and sheen show, and the sheet's outline: the extent with straight edges, ends torn off a roll,
//! or straight edges with tape over the corners. Torn ends are seeded by the sheet's id, so a sheet tears the same
//! way on every screen. Ink on dark paper is shown light ([`on_dark`]); the book keeps the ink as drawn.

use crate::model::{Edge, SheetHead, SheetKind};
use crate::outline::Kept;
use crate::paint::{Geom, Part, Rgba};
use crate::within::Within;
use crate::{Point2, Vec2};

/// A sheet's paper, for the painter.
#[derive(Clone, Debug, PartialEq)]
pub struct Ground {
    /// The paper's tone, with how opaque it lies: full for paper, the veil for trace.
    pub tone: Rgba,
    /// How strongly the tooth shows, 0..=1.
    pub grain: f64,
    /// How much light the surface catches, 0..=1.
    pub sheen: f64,
    /// Ink on this paper is shown light.
    pub dark: bool,
    /// The sheet casts a soft shadow (a cut edge).
    pub shadow: bool,
    /// The closed sheet outline in sheet units, empty for an endless sheet. The lower edge runs
    /// left to right, then the upper edge runs right to left at matching x coordinates.
    pub shape: Vec<Point2>,
    /// Tape across the paper's corners, part of its surface.
    pub over: Vec<Part>,
}

impl Ground {
    /// Closed footprint of the painted paper. Cut and torn edges use the same paired x coordinates.
    pub fn holds(&self, at: Point2) -> bool {
        if self.shape.is_empty() {
            return true;
        }
        let (low, high) = self.shape.split_at(self.shape.len() / 2);
        if !(low[0].x..=low[low.len() - 1].x).contains(&at.x) {
            return false;
        }
        let i = low.partition_point(|p| p.x < at.x).max(1);
        let x0 = low[i - 1].x;
        let x1 = low[i].x;
        let t = if x0 == at.x { 0.0 } else { (at.x - x0) / (x1 - x0) };
        let y = |a, b| {
            if t == 1.0 { b } else { a + (b - a) * t }
        };
        let bottom = y(low[i - 1].y, low[i].y);
        let top = y(high[high.len() - i].y, high[high.len() - 1 - i].y);
        (bottom..=top).contains(&at.y)
    }

    /// Whether stretches of ink all lie on this paper, their ends on its edge or inside: then the edge cuts them.
    /// Never on a sheet without an edge.
    pub fn cuts(&self, all: &[Kept]) -> bool {
        let on = |s: &Kept| s.nodes.windows(2).all(|w| self.holds(w[0].at.midpoint(w[1].at)));
        !self.shape.is_empty() && all.iter().all(on)
    }
}

/// Tape: a pale translucent paper.
const TAPE: Rgba = Rgba(0xf1e8_cfb8);

/// The ground of a sheet.
pub fn of(head: &SheetHead) -> Ground {
    let look = head.stock().look();
    let opacity = if head.kind == SheetKind::Trace { head.veil } else { 1.0 };
    let tone = Rgba(look.tone.0 << 8 | (opacity.within(0.0, 1.0) * 255.0).round() as u32);
    let mut g = Ground {
        tone,
        grain: look.grain,
        sheen: look.sheen,
        dark: look.dark,
        shadow: false,
        shape: Vec::new(),
        over: Vec::new(),
    };
    let Some(r) = head.rect else { return g };
    // A paper mm in sheet units where the sheet is paper; else a fraction of the sheet.
    let size = r.max - r.min;
    let mm = head.anchor.paper_per_unit().map_or(size.x.min(size.y) / 200.0, |k| 1.0 / k);
    let corners = [r.min, Point2::new(r.max.x, r.min.y), r.max, Point2::new(r.min.x, r.max.y)];
    match head.edge {
        Edge::Cut => {
            g.shadow = true;
            g.shape = corners.to_vec();
        }
        Edge::Torn => g.shape = torn(r.min, r.max, mm, seed(&head.meta.id)),
        Edge::Taped => {
            g.shape = corners.to_vec();
            let mut rng = Rng(seed(&head.meta.id) | 1);
            g.over = corners.iter().map(|&c| tape(c, r.min.midpoint(r.max), mm, &mut rng)).collect();
        }
    }
    g
}

/// FNV-1a of the id: the same torn edge and grain everywhere.
pub(crate) fn seed(id: &str) -> u32 {
    id.bytes().fold(0x811c_9dc5_u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

/// A small deterministic generator (xorshift32), giving values in -1..=1.
struct Rng(u32);

impl Rng {
    fn unit(&mut self) -> f64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        f64::from(x) / f64::from(u32::MAX) * 2.0 - 1.0
    }
}

/// A sheet torn off a roll across both ends (the top and the bottom), its sides cut straight.
fn torn(min: Point2, max: Point2, mm: f64, seed: u32) -> Vec<Point2> {
    let mut rng = Rng(seed | 1);
    let teeth = ((max.x - min.x) / (3.5 * mm)).ceil().within(4.0, 400.0) as usize;
    let amp = 1.4 * mm;
    let mut end = |y: f64, inward: f64| -> Vec<Point2> {
        let mut drift = 0.0;
        (0..=teeth)
            .map(|i| {
                let x = min.x + (max.x - min.x) * i as f64 / teeth as f64;
                drift = 0.7 * drift + 0.3 * rng.unit();
                // Fibres pull the edge in, never out past the sheet.
                let d = if i == 0 || i == teeth { 0.0 } else { amp * (0.5 + 0.35 * drift + 0.15 * rng.unit()) };
                Point2::new(x, y + inward * d)
            })
            .collect()
    };
    let mut shape = end(min.y, 1.0);
    let mut top = end(max.y, -1.0);
    top.reverse();
    shape.extend(top);
    shape
}

/// A strip of tape across a corner, laid at 45° pointing to the sheet's middle, its ends torn.
fn tape(corner: Point2, middle: Point2, mm: f64, rng: &mut Rng) -> Part {
    const H: f64 = std::f64::consts::FRAC_1_SQRT_2;
    let to = middle - corner;
    let along = Vec2::new(if to.x >= 0.0 { H } else { -H }, if to.y >= 0.0 { H } else { -H });
    let across = along.perp();
    let (half, wide) = (16.0 * mm, 5.5 * mm);
    let at = |s: f64, t: f64| corner + along * s + across * t;
    let mut ring = Vec::with_capacity(12);
    for s in [-1.0, 1.0] {
        // Each end torn in three steps across the width.
        for k in 0..4 {
            let t = if s < 0.0 { -wide + 2.0 * wide * k as f64 / 3.0 } else { wide - 2.0 * wide * k as f64 / 3.0 };
            ring.push(at(s * (half + 0.8 * mm * rng.unit()), t));
        }
    }
    Part { geom: Geom::Rings(vec![ring]), colour: TAPE }
}

/// HSL lightness of a colour, 0..=255.
fn lightness(c: Rgba) -> u32 {
    let [r, g, b] = [c.0 >> 24, c.0 >> 16 & 0xff, c.0 >> 8 & 0xff];
    (r.max(g).max(b) + r.min(g).min(b)) / 2
}

/// A dark ink as it shows on dark paper: its lightness turned over, keeping its hue, and lifted until it reads.
fn lighten(c: Rgba) -> Rgba {
    const LEAST: f64 = 170.0;
    let ch = [c.0 >> 24, c.0 >> 16 & 0xff, c.0 >> 8 & 0xff].map(f64::from);
    let shift = 255.0 - ch.iter().copied().fold(0.0, f64::max) - ch.iter().copied().fold(255.0, f64::min);
    let mut out = ch.map(|v| (v + shift).within(0.0, 255.0));
    let l = (out.iter().copied().fold(0.0, f64::max) + out.iter().copied().fold(255.0, f64::min)) / 2.0;
    if l < LEAST {
        let t = (LEAST - l) / (255.0 - l);
        out = out.map(|v| v + (255.0 - v) * t);
    }
    let [r, g, b] = out.map(|v| v.round() as u32);
    Rgba(r << 24 | g << 16 | b << 8 | (c.0 & 0xff))
}

/// An item's parts all in one ink, for a mark that is only suggested. An opaque light patch, such as a sticky note's paper,
/// stays; what lies on it is in the ink too.
pub fn in_ink(parts: &[Part], ink: Rgba) -> impl Iterator<Item = Part> {
    parts.iter().map(move |p| {
        let patch = lightness(p.colour) >= 128 && p.colour.0 & 0xff >= 0xc0 && matches!(p.geom, Geom::Rings(_));
        let colour = if patch { p.colour } else { Rgba(ink.0 & !0xff | p.colour.0 & 0xff) };
        Part { geom: p.geom.clone(), colour }
    })
}

/// An item's parts as shown on dark paper: dark inks are shown light. Marks over an opaque light patch of the
/// same item keep their colour, as does anything already light, and all of a paper that lies on the sheet with its
/// shadow (a sticky note, a piece of a collage), or that gives light. A screen print is laid on it with inks that cover.
pub fn on_dark(parts: &[Part]) -> Vec<Part> {
    let printed = |p: &Part| matches!(p.geom, Geom::Press(_));
    let own = parts.first().is_some_and(|p| p.colour == crate::collage::SHADOW || printed(p));
    let mut over_light = own || crate::light::is(parts);
    parts
        .iter()
        .filter(|p| !printed(p))
        .map(|p| {
            let light = lightness(p.colour) >= 128;
            if light && p.colour.0 & 0xff >= 0xc0 && matches!(p.geom, Geom::Rings(_)) {
                over_light = true;
            }
            if light || over_light { p.clone() } else { Part { geom: p.geom.clone(), colour: lighten(p.colour) } }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Anchor, Meta, Rect};
    use crate::order::OrderKey;
    use crate::paper::Stock;

    fn head(kind: SheetKind, edge: Edge, rect: Option<Rect>) -> SheetHead {
        let meta = Meta { id: "s".into(), version: 1, nonce: 1, deleted: false, order: OrderKey::first(), at_ms: 0 };
        SheetHead {
            meta,
            name: "S".into(),
            kind,
            anchor: Anchor::PAGE,
            paper: None,
            veil: 0.4,
            edge,
            rect,
            home: None,
            hidden: false,
            without: Vec::new(),
            was: Vec::new(),
            solids: Vec::new(),
            apart: false,
            folder: None,
            locked: false,
            opacity: 1.0,
            title: None,
            print: None,
            legend: false,
            lists: Vec::new(),
            hung: Vec::new(),
            below: 1.0,
            sun: crate::model::USUAL_SUN,
            family: None,
            shows: None,
            stands: None,
        }
    }

    const A4: Rect = Rect { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 210.0, y: 297.0 } };

    #[test]
    fn paper_is_opaque_and_trace_lies_at_its_veil() {
        let paper = of(&head(SheetKind::Paper, Edge::Cut, None));
        assert_eq!(paper.tone, Rgba(Stock::Matte.look().tone.0 << 8 | 0xff));
        assert!(paper.shape.is_empty() && !paper.shadow, "an endless sheet has no outline");
        let trace = of(&head(SheetKind::Trace, Edge::Cut, None));
        assert_eq!(trace.tone.0 & 0xff, 102);
    }

    #[test]
    fn a_torn_sheet_tears_inside_its_extent_and_the_same_way_each_time() {
        let h = head(SheetKind::Trace, Edge::Torn, Some(A4));
        let g = of(&h);
        assert_eq!(g, of(&h));
        assert!(g.shape.len() > 100);
        assert!(g.shape.iter().all(|p| p.x >= 0.0 && p.x <= 210.0 && p.y >= 0.0 && p.y <= 297.0));
        assert!(g.shape.iter().any(|p| p.y > 0.5 && p.y < 3.0), "the bottom end is ragged by a mm or two");
        let other = of(&SheetHead { meta: Meta { id: "t".into(), ..h.meta.clone() }, ..h });
        assert_ne!(g.shape, other.shape, "another sheet tears differently");
    }

    #[test]
    fn a_cut_sheet_casts_a_shadow_and_a_taped_one_has_four_strips() {
        assert!(of(&head(SheetKind::Paper, Edge::Cut, Some(A4))).shadow);
        let taped = of(&head(SheetKind::Paper, Edge::Taped, Some(A4)));
        assert_eq!((taped.shape.len(), taped.over.len()), (4, 4));
    }

    #[test]
    fn dark_paper_shows_dark_ink_light_but_keeps_a_sticky_notes_text() {
        let ink = Part { geom: Geom::Ink(vec![Point2::default(); 3]), colour: Rgba(0x1819_1dff) };
        let shown = on_dark(std::slice::from_ref(&ink));
        assert!(lightness(shown[0].colour) >= 170 && shown[0].colour.0 & 0xff == 0xff);
        let paper = Part { geom: Geom::Rings(vec![vec![Point2::default(); 4]]), colour: Rgba(0xf7e8_a4f4) };
        let note = on_dark(&[paper.clone(), ink.clone()]);
        assert_eq!(note, vec![paper, ink], "text on the note's paper stays dark");
    }
}
