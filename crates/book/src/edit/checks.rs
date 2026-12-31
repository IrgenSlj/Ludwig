//! What a sheet's, an item's and a view's values must be, whichever edit writes them.

use super::writer::live_sheet;
use super::{EditError, MAX_NOTE};
use crate::Point2;
use crate::family::{Family, Fit};
use crate::hatch;
use crate::model::{Body, Book, DimensionKind, Measure, Place, Sheet, View};
use crate::pen::Size;
use crate::placed;

/// How far from 1 the scale of a view's place may lie: turns are composed in floating point.
const RIGID: f64 = 1e-9;

pub(super) const NO_PART: &str = "a view shows a part of its figure: a box in model mm, wider and higher than nothing";

pub(super) fn check_place(p: &Place) -> Result<(), EditError> {
    let ok = p.a.is_finite() && p.b.is_finite() && p.t.is_finite() && p.scale() > 1e-9;
    if ok { Ok(()) } else { Err(EditError::Invalid("placement must be finite with a non-zero scale")) }
}

fn finite(points: &[Point2]) -> bool {
    points.iter().all(|p| p.is_finite())
}

fn check_scale(scale: f64) -> Result<(), EditError> {
    if scale.is_finite() && scale > 0.0 { Ok(()) } else { Err(EditError::Invalid("scale must be positive")) }
}

/// A view turns and moves; how large it shows its figure is its scale.
pub(super) fn check_rigid(p: &Place) -> Result<(), EditError> {
    let ok = (p.scale() - 1.0).abs() <= RIGID;
    if ok { Ok(()) } else { Err(EditError::Invalid("a view turns and moves; its size is its scale, the N of 1:N")) }
}

/// Why a view cannot lie on a sheet of that anchor.
pub(super) const NOT_ITS_PAPER: EditError =
    EditError::Invalid("a view lies on paper with no scale of its own, as the scale is the view's");

/// A view lies on paper and a copy on a figure. Both show a plane, and no figure shows itself, through others either.
pub(super) fn check_view(book: &Book, page: &Sheet, view: &View) -> Result<(), EditError> {
    let figure = live_sheet(book, &view.of)?;
    if !placed::is_figure(figure) {
        return Err(EditError::Invalid("a view shows a sheet on a plane, drawn in model mm"));
    }
    check_fit(figure, figure.head.family.as_ref(), &view.fit)?;
    match view.copy {
        false if placed::holds_views(&page.head.anchor) => Ok(()),
        false => Err(NOT_ITS_PAPER),
        true if !placed::is_figure(page) => Err(EditError::Invalid("a copy lies on a figure; on paper place a view")),
        true if placed::shows_sheet(book, &view.of, &page.id()) => {
            Err(EditError::Invalid("that block holds this figure, which would be in itself"))
        }
        true => Ok(()),
    }
}

pub(super) const NO_TYPE: &str =
    "only a copy has a type or values of its own; a view on paper shows the block as drawn";

/// Whether a block can be drawn at what a copy asks of it.
pub(super) fn check_fit(block: &Sheet, family: Option<&Family>, fit: &Fit) -> Result<(), EditError> {
    match family {
        _ if fit.is_drawn() => Ok(()),
        Some(family) => family.fits(block, fit, fit.kind.as_deref().unwrap_or("")).map_err(EditError::Breaks),
        None => Err(EditError::Breaks(format!("{} has no named values", block.head.name))),
    }
}

pub(super) fn check_body(body: &Body, size: Size) -> Result<(), EditError> {
    match body {
        Body::Stroke(s) => {
            if s.stabilization.is_some_and(|percent| percent > 100) {
                return Err(EditError::Invalid("stabilization is 0 to 100 percent"));
            }
            if s.samples.is_empty() {
                return Err(EditError::Invalid("a stroke needs a sample"));
            }
            // Each place no earlier than the one before it.
            let mut at = 0.0;
            if !s.kept.iter().flatten().all(|&to| to.is_finite() && std::mem::replace(&mut at, to) <= to) {
                return Err(EditError::Invalid("the stretches of a stroke follow each other along it"));
            }
            let ordered = s.turns.windows(2).all(|w| w[0].from <= w[1].from);
            if !ordered || s.turns.last().is_some_and(|t| t.from as usize >= s.samples.len()) {
                return Err(EditError::Invalid("the corners of a stroke follow each other along its samples"));
            }
            check_scale(s.scale)?;
            let ok = s.samples.iter().all(|x| {
                x.at.is_finite() && (0.0..=1.0).contains(&x.pressure) && x.tilt_deg.is_finite() && x.t_ms.is_finite()
            });
            if ok { Ok(()) } else { Err(EditError::Invalid("samples must be finite, pressure within 0..=1")) }
        }
        Body::Line(l) => {
            check_scale(l.scale)?;
            let least = if l.closed { 3 } else { 2 };
            if l.vertices.len() < least || !finite(&l.vertices) {
                return Err(EditError::Invalid("a line needs two finite vertices, a closed one three"));
            }
            Ok(())
        }
        Body::Construction(c) => {
            let unit = c.along.is_finite() && (c.along.length() - 1.0).abs() <= 1e-9;
            let ok = c.at.is_finite() && unit && c.path().is_some();
            if ok {
                Ok(())
            } else {
                Err(EditError::Invalid("a construction line has a point in model space and a direction"))
            }
        }
        // Its curves were checked when it was made.
        Body::Path(p) => check_scale(p.scale),
        Body::Hatch(f) => {
            check_scale(f.scale)?;
            hatch::fault(f, size).map_or(Ok(()), |why| Err(EditError::Invalid(why)))
        }
        Body::Note(n) => {
            let ok = n.at.is_finite() && n.extent.is_finite() && n.extent.x >= 0.0 && n.extent.y >= 0.0;
            if !(ok && n.em.is_finite() && n.em > 0.0) {
                return Err(EditError::Invalid("a note's position and size must be finite, its size not negative"));
            }
            if n.text.trim().is_empty() || n.text.len() > MAX_NOTE {
                return Err(EditError::Invalid("a note holds some text, at most 4000 bytes"));
            }
            Ok(())
        }
        Body::Dimension(d) => {
            check_scale(d.scale)?;
            let level = matches!(d.kind, DimensionKind::Level(_));
            let apart = d.a != d.b || level;
            let ok = d.a.is_finite() && d.b.is_finite() && apart && d.em.is_finite() && d.em > 0.0;
            let third = d.c.is_some() == d.kind.three() && d.c.is_none_or(|c| c.is_finite() && c != d.a);
            let along = match d.kind {
                DimensionKind::Linear(v) | DimensionKind::Level(v) => v.is_finite() && (v.length() - 1.0).abs() <= 1e-9,
                _ => true,
            };
            let measures = match d.measure() {
                Measure::Length(x) | Measure::Angle(x) => x > 0.0,
                Measure::Height(x) => x.is_finite() && d.at.is_some(),
            };
            let kept = d.on.iter().flatten().all(|on| !on.curves().is_empty()) && (d.c.is_some() || d.on[2].is_none());
            if ok
                && third
                && along
                && measures
                && kept
                && d.at.is_none_or(|p| p.is_finite())
                && d.text.len() <= MAX_NOTE
            {
                Ok(())
            } else {
                Err(EditError::Invalid(
                    "a dimension's points must be finite and apart along it, a third only for an angle or an arc \
                     length, each kept on a curve if kept at all, its direction a unit vector, its size positive, its \
                     number at most 4000 bytes; a level mark has a place to stand",
                ))
            }
        }
        Body::View(v) => match v.within {
            Some(r) if !r.is_open() || v.copy => Err(EditError::Invalid(NO_PART)),
            _ if !v.copy && !v.fit.is_drawn() => Err(EditError::Invalid(NO_TYPE)),
            _ if v.mirrored && !v.copy => Err(EditError::Invalid("a view on paper is not mirrored")),
            _ => check_scale(v.scale),
        },
        Body::Image(i) => {
            let side = 1..=crate::model::Image::MAX;
            if crate::model::Image::named(&i.hash) && side.contains(&i.w) && side.contains(&i.h) {
                Ok(())
            } else {
                Err(EditError::Invalid("an image is named by 64 lower-case hex digits, each side 1 to 16384 pixels"))
            }
        }
    }
}
