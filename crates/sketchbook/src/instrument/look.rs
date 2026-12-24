//! How an instrument is shown. Its body is built in its own mm once for each [`Reading`] and placed on the sheet
//! by a [`Posed`] (origin, axis, sheet units per mm), so moving or turning it sends only the pose. What the pad
//! points out on top (a held edge, a reading, the compass, the quick rule) is a [`Shown`] in sheet units, rebuilt
//! as it changes.
//!
//! Each coat is in one look the painter knows. Acrylic is a clear tint with a lit edge and a shadow on the paper;
//! metal is turned or drawn metal, each part shaded across a bar or lit across a round; engraving is fine dark line
//! (light on dark paper); marks are what the pad points out. A lens shows what lies beneath it enlarged, drawn
//! again by the painter through it.

use super::form::{Form, Label, Lens, Sizing};
use super::ticks::{self, Graduation};
use super::{Edge, Place, Scope};
use crate::{Dir2, Point2, Vec2};
use ludwig_book::paint::{Geom, Part, Rgba, SELECT};

/// A look the painter draws a coat in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Acrylic = 1,
    Metal = 2,
    Engrave = 3,
    Mark = 4,
    Lens = 5,
    /// A lens of liquid: drawn as a lens, its light moving slowly.
    Liquid = 6,
}

/// Parts drawn in one look.
#[derive(Clone, Debug, PartialEq)]
pub struct Coat {
    pub look: Look,
    pub parts: Vec<Part>,
}

/// An instrument on the desk as the painter places its body: `code` (see [`super::Kind::code`]), the sheet point
/// its origin is at, its axis, and sheet units per instrument mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Posed {
    pub code: u32,
    pub at: Point2,
    pub axis: Dir2,
    pub k: f64,
}

/// Something pointed out over the desk, in sheet units: `code` 1–6 an instrument's mark, 7 the compass, 8 the
/// quick rule; `at` its origin.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub code: u32,
    pub at: Point2,
    pub coats: Vec<Coat>,
}

/// What an instrument's engraving reads beside its form. Two bodies of one form built for equal readings are equal,
/// so a body is rebuilt only when its reading changes (a zoom that regraduates it, another scale or paper).
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    /// Read mm per instrument mm along its scales.
    pub per_mm: f64,
    /// The scales' steps at the zoom; `None` where none fits.
    pub graduation: Option<Graduation>,
    /// The sheet's scale and the unit, beside a rule's figures.
    pub caption: Option<String>,
    pub dark: bool,
    /// The size the form is made in, so a resized body is drawn again.
    pub size: f64,
}

impl Reading {
    /// A glass instrument reads real mm where the sheet is to scale (else paper mm); a paper one reads its own mm.
    pub fn of(form: &Form, scope: &Scope) -> Reading {
        let sizing = form.sizing;
        let k = scope.k(sizing);
        let per_mm = match sizing {
            Sizing::Glass => k * scope.read_per_unit(),
            Sizing::Paper => 1.0,
        };
        let graduation = ticks::graduation(k / scope.units_per_px / per_mm);
        let unit = graduation.as_ref().map_or("mm", ticks::unit);
        let caption = (sizing == Sizing::Glass).then(|| caption(scope, unit));
        Reading { per_mm, graduation, caption, dark: scope.dark, size: form.size }
    }
}

pub const ACRYLIC: Rgba = Rgba(0xd8e6_ee5c);
const INK: Rgba = Rgba(0x2b2f_33e6);
const INK_ON_DARK: Rgba = Rgba(0xe8ec_efd9);
/// Paper behind a reading.
const HALO: Rgba = Rgba(0xfbfc_feeb);
/// Instrument mm: an engraved line's width on glass, and on a paper-sized plate (a real engraving's width).
const LINE: f64 = 0.2;
const LINE_PAPER: f64 = 0.12;
/// Screen px: a held edge's width, a reading's em and its offset from where it reads.
const HELD_PX: f64 = 2.0;
const CHIP_EM: f64 = 12.0;
const CHIP_GAP: f64 = 14.0;
/// An average figure's width in em.
const FIGURE: f64 = 0.58;
/// The instrument's own frame.
const OWN: Place = Place { at: Point2::ORIGIN, dir: Dir2::X, k: 1.0 };

/// The engraving colour for the paper under the desk.
pub fn ink(scope: &Scope) -> Rgba {
    if scope.dark { INK_ON_DARK } else { INK }
}

/// A form's body in its own mm, engraved for `reading`.
pub fn body(form: &Form, reading: &Reading) -> Vec<Coat> {
    let rings = |rs: &Vec<Vec<Point2>>, colour| Part { geom: Geom::Rings(rs.clone()), colour };
    let lens = |l: &Lens| Part { geom: Geom::Lens { c: l.c, r: l.r, power: l.power, edge: l.edge }, colour: l.tint };
    let mut coats = Vec::new();
    for (look, liquid) in [(Look::Lens, false), (Look::Liquid, true)] {
        let parts: Vec<Part> = form.lenses.iter().filter(|l| l.liquid == liquid).map(lens).collect();
        if !parts.is_empty() {
            coats.push(Coat { look, parts });
        }
    }
    if !form.pieces.is_empty() {
        coats.push(Coat { look: Look::Acrylic, parts: form.pieces.iter().map(|r| rings(r, ACRYLIC)).collect() });
    }
    if !form.metal.is_empty() {
        coats.push(Coat { look: Look::Metal, parts: form.metal.iter().map(|m| rings(&m.rings, m.colour)).collect() });
    }
    let (mut marks, mut labels) = (form.marks.clone(), form.labels.clone());
    if let Some(g) = &reading.graduation {
        for s in &form.scales {
            ticks::scale(s, reading.per_mm, g, &mut marks, &mut labels);
            if let Some(text) = &reading.caption {
                let along = (s.b - s.a) * (1.0 / s.b.distance(s.a));
                let at = s.b + along * 10.0 + s.inward * ticks::EM;
                labels.push(Label { at, em: ticks::EM, up: s.up, text: text.clone() });
            }
        }
    }
    for d in &form.dials {
        ticks::dial(d, &mut marks, &mut labels);
    }
    let colour = if reading.dark { INK_ON_DARK } else { INK };
    let width = match form.sizing {
        Sizing::Glass => LINE,
        Sizing::Paper => LINE_PAPER,
    };
    let mut parts = vec![Part { geom: Geom::Lines { segs: marks, width }, colour }];
    parts.extend(labels.iter().map(|l| label(l, &OWN, colour)));
    coats.push(Coat { look: Look::Engrave, parts });
    coats
}

/// The size knob, painted over the instrument while it is interactive.
pub fn knob(c: Point2, h: f64, place: &Place, scope: &Scope) -> Part {
    let [a, b, d, e] = [(-h, -h), (h, -h), (h, h), (-h, h)].map(|(x, y)| place.sheet(c + Vec2::new(x, y)));
    let segs = vec![[a, b], [b, d], [d, e], [e, a]];
    Part { geom: Geom::Lines { segs, width: 1.15 * scope.units_per_px }, colour: SELECT }
}

/// What the figures on a scale are: the sheet's scale where it has one, and the unit.
fn caption(scope: &Scope, unit: &str) -> String {
    match scope.real_per_unit {
        Some(real) => {
            let n = ludwig_book::scale::tidy(real / scope.paper_per_unit);
            if n >= 1.0 && n.fract() == 0.0 { format!("1:{} {unit}", n as u64) } else { unit.to_owned() }
        }
        None => unit.to_owned(),
    }
}

/// Engraved text at a place, upright toward its `up`.
pub fn label(l: &Label, place: &Place, colour: Rgba) -> Part {
    let up = place.vector(l.up.vec()) * (1.0 / place.k);
    let along = -up.perp();
    let em = l.em * place.k;
    let w = FIGURE * em * l.text.chars().count() as f64;
    let c = place.sheet(l.at);
    let tl = c - along * (w / 2.0) + up * (0.62 * em);
    let frame = [tl, tl + along * em, tl - up * em];
    let corners = [tl, tl + along * w, tl + along * w - up * em, tl - up * em];
    Part { geom: Geom::Text { frame, corners, text: l.text.clone() }, colour }
}

/// A held edge pointed out, a fixed width on screen.
pub fn held(edge: &Edge, place: &Place, units_per_px: f64) -> Part {
    let path: Vec<Point2> = edge.path().iter().map(|p| place.sheet(*p)).collect();
    let segs = path.windows(2).map(|w| [w[0], w[1]]).collect();
    Part { geom: Geom::Lines { segs, width: HELD_PX * units_per_px }, colour: SELECT }
}

/// A reading on paper beside `at`, upright on the sheet, a fixed size on screen.
pub fn chip(at: Point2, text: &str, units_per_px: f64) -> Vec<Part> {
    chip_about(at + chip_half(text, units_per_px) + Vec2::new(CHIP_GAP, CHIP_GAP) * units_per_px, text, units_per_px)
}

/// The same past `at` as seen along `out`, so that nothing behind `at` is covered: an arc about a centre is free of it.
pub fn chip_past(at: Point2, out: Dir2, text: &str, units_per_px: f64) -> Vec<Part> {
    let half = chip_half(text, units_per_px);
    let reach = out.x().abs() * half.x + out.y().abs() * half.y + CHIP_GAP * units_per_px;
    chip_about(at + out * reach, text, units_per_px)
}

fn chip_half(text: &str, units_per_px: f64) -> Vec2 {
    let em = CHIP_EM * units_per_px;
    Vec2::new(0.5 * FIGURE * em * text.chars().count() as f64 + 0.45 * em, 0.78 * em)
}

fn chip_about(c: Point2, text: &str, units_per_px: f64) -> Vec<Part> {
    let em = CHIP_EM * units_per_px;
    let half = chip_half(text, units_per_px);
    let (min, max) = (c - half, c + half);
    let corners = [min, Point2::new(max.x, min.y), max, Point2::new(min.x, max.y)];
    let tl = Point2::new(min.x + 0.45 * em, c.y + 0.68 * em);
    let frame = [tl, Point2::new(tl.x + em, tl.y), Point2::new(tl.x, tl.y - em)];
    vec![
        Part { geom: Geom::Rings(vec![corners.to_vec()]), colour: HALO },
        Part { geom: Geom::Text { frame, corners, text: text.to_owned() }, colour: SELECT },
    ]
}

/// Whole degrees of a direction, 0 to 359, for a reading.
pub fn degrees(dir: Dir2) -> String {
    let d = ludwig_math::angle::degrees(dir.vec()).round() as i64 % 360;
    format!("{d}°")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instrument::Kind;

    fn scope(units_per_px: f64) -> Scope {
        Scope { units_per_px, px_per_mm: 4.0, real_per_unit: Some(50.0), paper_per_unit: 1.0, dark: false }
    }

    #[test]
    fn a_rule_regraduates_with_the_zoom_and_a_plate_keeps_its_body() {
        let (near, far) = (scope(0.25), scope(0.5));
        let rule = |s: &Scope| Reading::of(&Form::of(Kind::Rule), s);
        assert_ne!(rule(&near), rule(&far), "a glass rule reads more of the drawing zoomed out");
        assert_eq!(rule(&near).caption.as_deref(), Some("1:50 m"));
        let plate = |s: &Scope| Reading::of(&Form::of(Kind::Template), s);
        assert_eq!(plate(&scope(0.25)), plate(&scope(0.26)), "a small zoom keeps the template's steps");
        let big = Reading::of(&Form::sized(Kind::Template, 2.0), &scope(0.25));
        assert_ne!(plate(&scope(0.25)), big, "a resized plate is drawn again");
        let body = body(&Form::of(Kind::Rule), &rule(&near));
        assert_eq!(body.iter().map(|c| c.look).collect::<Vec<_>>(), [Look::Acrylic, Look::Engrave]);
    }
}
