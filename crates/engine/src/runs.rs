//! The pieces of one curved line of a view as one path. The kernel draws a curve that is no line, arc or ellipse as cubics,
//! each as long as it is true, and what rises has a face for every half turn: a person picks and measures the whole line.

use ludwig_book::section::Line;
use ludwig_math::free::Way;
use ludwig_math::tol::Tol;
use ludwig_plane::curve::Curve;
use ludwig_plane::path::{Path, Span};

/// Ends this near are one point, mm: a thousandth of what a line of a view may be off.
const NEAR: f64 = 1e-6;
/// The sine of the most that a line may turn where two of its pieces meet. Each piece is true to a thousandth of a mm, so its
/// way at an end is not true to the last digit.
const TURN: f64 = 1e-2;

struct Run {
    line: Line,
    curves: Vec<Curve>,
}

/// `lines` with the cubics that go on in each other as one, each where its first piece was.
pub(crate) fn runs(lines: Vec<Line>) -> Vec<Line> {
    let mut all: Vec<Option<Run>> = Vec::with_capacity(lines.len());
    // Where the cubics are: the piece before is most likely the last.
    let mut curved: Vec<usize> = Vec::new();
    for line in lines {
        let curves = line.path.curves().to_vec();
        let mut run = Run { line, curves };
        let mut at = all.len();
        all.push(None);
        if run.curves.iter().all(|c| matches!(c, Curve::Free(f) if matches!(f.way(), Way::Cubic { .. }))) {
            while let Some((i, joined)) = curved.iter().enumerate().rev().find_map(|(i, slot)| {
                let before = all[*slot].as_ref()?;
                Some((i, before.with(&run)?))
            }) {
                let slot = curved.remove(i);
                all[slot] = None;
                at = at.min(slot);
                run.curves = joined;
            }
            curved.push(at);
        }
        all[at] = Some(run);
    }
    all.into_iter().flatten().map(Run::line).collect()
}

impl Run {
    /// Its curves and the other's in a row, where one goes on in the other.
    fn with(&self, other: &Run) -> Option<Vec<Curve>> {
        let (a, b) = (&self.line, &other.line);
        if (a.hidden, a.place, &a.part, &a.faces) != (b.hidden, b.place, &b.part, &b.faces) {
            return None;
        }
        let (a, b) = (&self.curves[..], &other.curves[..]);
        let ([a0, a1], [b0, b1]) = ([a.first()?, a.last()?], [b.first()?, b.last()?]);
        if goes_on(a1, b0) {
            Some([a, b].concat())
        } else if goes_on(b1, a0) {
            Some([b, a].concat())
        } else if goes_on(a1, &b1.reversed()) {
            Some([a, &back(b)].concat())
        } else {
            goes_on(&a0.reversed(), b0).then(|| [&back(a), b].concat())
        }
    }

    /// From its left end, or its lower one, as a line of one piece goes.
    fn line(self) -> Line {
        let Run { line, mut curves } = self;
        let ends = |curves: &[Curve]| Some((curves.first()?.ends()?.0, curves.last()?.ends()?.1));
        let (Some((mut from, to)), true) = (ends(&curves), curves.len() > 1) else { return line };
        if to.x.total_cmp(&from.x).then(to.y.total_cmp(&from.y)).is_lt() {
            curves = back(&curves);
            from = to;
        }
        let spans: Vec<Span> = curves.iter().map(Span::of).collect();
        let path = Path::new(from, &spans, Tol::RESOLUTION).expect("each piece was a path by itself");
        Line { path, ..line }
    }
}

/// The same from the other end.
fn back(curves: &[Curve]) -> Vec<Curve> {
    curves.iter().rev().map(Curve::reversed).collect()
}

/// Whether `b` begins where `a` ends, and the same way.
fn goes_on(a: &Curve, b: &Curve) -> bool {
    let (Some((_, end)), Some((start, _))) = (a.ends(), b.ends()) else { return false };
    (end.x - start.x).abs() < NEAR && (end.y - start.y).abs() < NEAR && {
        let (from, to) = (a.tangent(1.0), b.tangent(0.0));
        from.dot(to) > 0.0 && from.cross(to).abs() < TURN
    }
}
