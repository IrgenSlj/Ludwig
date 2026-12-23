//! Paths in a drawing file: lines and arcs as one polyline, a circle as a circle, and between them each ellipse and each
//! run of cubics as an entity of its own, for the format's polyline has no word for them.

use super::{Draw, Look};
use crate::model::Place;
use crate::pen::Dash;
use ludwig_math::num as maths;
use ludwig_plane::curve::{Curve, Free, Way};
use ludwig_plane::path::Path;
use std::f64::consts::TAU;

impl Draw<'_> {
    /// Whether it took more than one entity.
    pub(super) fn path(&mut self, look: &Look, path: &Path, place: &Place, pen: (Dash, f64)) -> bool {
        if let Some(c) = path.circle() {
            self.start("CIRCLE", look, pen);
            self.out.group(100, "AcDbCircle");
            self.out.point(10, place.apply(c.center()));
            self.out.real(40, c.radius() * place.scale());
            return false;
        }
        let mut runs = 0;
        for run in path.curves().chunk_by(|a, b| kind(a) == kind(b)) {
            runs += 1;
            match kind(&run[0]) {
                Kind::Plain => self.polyline(look, run, place, pen, path.closed() && run.len() == path.curves().len()),
                Kind::Oval(..) => self.oval(look, run, place, pen),
                Kind::Bent => self.spline(look, run, place, pen),
            }
        }
        runs > 1
    }

    /// Each arc is told by its bulge, the tangent of a quarter of its sweep.
    fn polyline(&mut self, look: &Look, run: &[Curve], place: &Place, pen: (Dash, f64), closed: bool) {
        self.start("LWPOLYLINE", look, pen);
        self.out.group(100, "AcDbPolyline");
        self.out.group(90, run.len() + usize::from(!closed));
        self.out.group(70, u8::from(closed));
        for curve in run {
            let Some((at, _)) = curve.ends() else { continue };
            self.out.flat(10, place.apply(at));
            if let Curve::Arc(a) = curve {
                let quarter = a.sweep() / 4.0;
                self.out.real(42, maths::sin(quarter) / maths::cos(quarter));
            }
        }
        if let Some((_, end)) = run.last().and_then(Curve::ends).filter(|_| !closed) {
            self.out.flat(10, place.apply(end));
        }
    }

    /// Pieces of one ellipse end to end. The format's runs counter-clockwise from its longer axis.
    fn oval(&mut self, look: &Look, run: &[Curve], place: &Place, pen: (Dash, f64)) {
        let pieces = || run.iter().filter_map(free);
        let Some(first) = pieces().next() else { return };
        let Way::Ellipse { center, mut long, mut ratio, ccw } = first.way() else { return };
        let turned: f64 = pieces().map(Free::sweep).sum();
        let mut from = if ccw { first.from() } else { first.from() + turned };
        if ratio > 1.0 {
            (long, ratio, from) = (long.perp() * ratio, 1.0 / ratio, from - TAU / 4.0);
        }
        // Rounded sums of a whole turn may lie a hair off it.
        let whole = (turned.abs() - TAU).abs() < 1e-9;
        let from = if whole { 0.0 } else { from.rem_euclid(TAU) };
        self.start("ELLIPSE", look, pen);
        self.out.group(100, "AcDbEllipse");
        let at = place.apply(center);
        self.out.point(10, at);
        self.out.point(11, crate::Point2::ORIGIN + (place.apply(center + long) - at));
        self.out.real(40, ratio);
        self.out.real(41, from);
        self.out.real(42, from + if whole { TAU } else { turned.abs() });
    }

    /// Cubics end to end: a spline of the third degree whose inner knots count three times keeps each as it is.
    fn spline(&mut self, look: &Look, run: &[Curve], place: &Place, pen: (Dash, f64)) {
        self.start("SPLINE", look, pen);
        self.out.group(100, "AcDbSpline");
        // Flat, of the third degree.
        self.out.groups(&[(70, "8"), (71, "3")]);
        self.out.group(72, 3 * run.len() + 5);
        self.out.group(73, 3 * run.len() + 1);
        self.out.group(74, 0);
        for knot in 0..=run.len() {
            let ends = knot == 0 || knot == run.len();
            for _ in 0..if ends { 4 } else { 3 } {
                self.out.group(40, knot);
            }
        }
        for (i, piece) in run.iter().filter_map(free).enumerate() {
            let Way::Cubic { a, b } = piece.way() else { continue };
            let start = Some(piece.start()).filter(|_| i == 0);
            start.into_iter().chain([a, b, piece.end()]).for_each(|p| self.out.point(10, place.apply(p)));
        }
    }
}

fn free(curve: &Curve) -> Option<&Free> {
    if let Curve::Free(free) = curve { Some(free) } else { None }
}

/// What goes in one entity with its neighbours of the same kind.
#[derive(PartialEq)]
enum Kind {
    Plain,
    /// The ellipse.
    Oval(Way),
    Bent,
}

fn kind(curve: &Curve) -> Kind {
    match free(curve).map(Free::way) {
        None => Kind::Plain,
        Some(Way::Cubic { .. }) => Kind::Bent,
        Some(oval) => Kind::Oval(oval),
    }
}
