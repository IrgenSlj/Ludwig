//! The pieces of one curved line of a view as one path. The kernel draws a curve that is no line, arc or ellipse as cubics,
//! each as long as it is true, what rises has a face for every half turn, and a side drawn with a smooth curve one for each of the
//! arcs that stand for it: a person picks and measures the whole line.

use ludwig_book::section::Line;
use ludwig_math::free::Way;
use ludwig_math::tol::Tol;
use ludwig_plane::biarc::off_line;
use ludwig_plane::curve::{Curve, Seg};
use ludwig_plane::path::{Path, Span};
use std::collections::VecDeque;

/// Ends this near are one point, mm: a thousandth of what a line of a view may be off.
const NEAR: f64 = 1e-6;
/// The sine of the most that a line may turn where two of its pieces meet. Each piece is true to a thousandth of a mm, so its
/// way at an end is not true to the last digit.
const TURN: f64 = 1e-2;

struct Run {
    line: Line,
    curves: Row,
}

/// Curves in a row, each going on in the next. It takes more at either end and turns round without a copy: a line may be of very many.
#[derive(Default)]
struct Row {
    curves: VecDeque<Curve>,
    /// It is gone along from the last to the first, each from its end.
    turned: bool,
}

/// `lines` with those that go on in each other as one, each where its first piece was: the cubics, and any of a side that is made
/// in pieces, which is said beside it.
pub(crate) fn runs(lines: Vec<(Line, bool)>) -> Vec<Line> {
    let mut all: Vec<Option<Run>> = Vec::with_capacity(lines.len());
    // Where the lines are that may go on: the piece before is most likely the last.
    let mut curved: Vec<usize> = Vec::new();
    for (line, in_pieces) in lines {
        let curves = Row { curves: line.path.curves().iter().copied().collect(), turned: false };
        let mut run = Run { line, curves };
        let mut at = all.len();
        all.push(None);
        let cubic = |c: &Curve| matches!(c, Curve::Free(f) if matches!(f.way(), Way::Cubic { .. }));
        if in_pieces || run.curves.curves.iter().all(cubic) {
            while let Some((i, [turn_before, turn_run, run_first])) =
                curved.iter().enumerate().rev().find_map(|(i, slot)| Some((i, all[*slot].as_ref()?.with(&run)?)))
            {
                let slot = curved.remove(i);
                let Some(mut before) = all[slot].take() else { break };
                at = at.min(slot);
                before.line.depth = before.line.depth.filter(|d| run.line.depth.is_some_and(|e| (d - e).abs() < NEAR));
                run.line.depth = before.line.depth;
                before.curves.turned ^= turn_before;
                run.curves.turned ^= turn_run;
                let (one, next) = if run_first { (run.curves, before.curves) } else { (before.curves, run.curves) };
                run.curves = one.then(next);
            }
            curved.push(at);
        }
        all[at] = Some(run);
    }
    all.into_iter().flatten().map(Run::line).collect()
}

impl Run {
    /// How it and the other are one row, where one goes on in the other: whether it is turned round for that, whether the other is, and
    /// whether the other comes first.
    fn with(&self, other: &Run) -> Option<[bool; 3]> {
        let (a, b) = (&self.line, &other.line);
        if (a.hidden, a.place, &a.part, &a.faces) != (b.hidden, b.place, &b.part, &b.faces) {
            return None;
        }
        let ([a0, a1], [b0, b1]) = (self.curves.ends()?, other.curves.ends()?);
        if goes_on(&a1, &b0) {
            Some([false, false, false])
        } else if goes_on(&b1, &a0) {
            Some([false, false, true])
        } else if goes_on(&a1, &b1.reversed()) {
            Some([false, true, false])
        } else {
            goes_on(&a0.reversed(), &b0).then_some([true, false, false])
        }
    }

    /// From its left end, or its lower one, as a line of one piece goes.
    fn line(self) -> Line {
        let Run { line, curves } = self;
        let mut curves = curves.list();
        let ends = |curves: &[Curve]| Some((curves.first()?.ends()?.0, curves.last()?.ends()?.1));
        let (Some((mut from, to)), true) = (ends(&curves), curves.len() > 1) else { return line };
        if to.x.total_cmp(&from.x).then(to.y.total_cmp(&from.y)).is_lt() {
            curves = back(&curves);
            from = to;
        }
        let mut spans: Vec<Span> = Vec::with_capacity(curves.len());
        let mut before: Option<Seg> = None;
        for curve in &curves {
            // Straight pieces in a row are one.
            let one = before.zip(if let Curve::Seg(s) = curve { Some(*s) } else { None });
            let one = one.filter(|(a, b)| off_line(b.a(), a.a(), b.b()) < NEAR);
            let one = one.and_then(|(a, b)| Seg::new(a.a(), b.b(), Tol::RESOLUTION).ok());
            spans.truncate(spans.len() - usize::from(one.is_some()));
            let curve = one.map_or(*curve, Curve::Seg);
            before = if let Curve::Seg(s) = curve { Some(s) } else { None };
            spans.push(Span::of(&curve));
        }
        let path = Path::new(from, &spans, Tol::RESOLUTION).expect("each piece was a path by itself");
        Line { path, ..line }
    }
}

impl Row {
    /// The first and the last as it is gone along.
    fn ends(&self) -> Option<[Curve; 2]> {
        let (first, last) = (self.curves.front()?, self.curves.back()?);
        Some(if self.turned { [last.reversed(), first.reversed()] } else { [*first, *last] })
    }

    /// This and the next in a row. The shorter of them is put to the longer.
    fn then(mut self, mut next: Row) -> Row {
        if self.curves.len() < next.curves.len() {
            // From the other end the next comes first.
            self.turned ^= true;
            next.turned ^= true;
            let mut all = next.then(self);
            all.turned ^= true;
            return all;
        }
        for curve in next.list() {
            if self.turned {
                self.curves.push_front(curve.reversed());
            } else {
                self.curves.push_back(curve);
            }
        }
        self
    }

    fn list(self) -> Vec<Curve> {
        let curves: Vec<_> = self.curves.into();
        if self.turned { back(&curves) } else { curves }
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

#[cfg(test)]
mod tests {
    use super::*;
    use ludwig_math::vec::Point2;

    fn piece(from: f64, to: f64) -> Curve {
        Curve::Seg(Seg::new(Point2::new(from, 0.0), Point2::new(to, 0.0), Tol::RESOLUTION).unwrap())
    }

    fn row(from: u32, to: u32) -> Row {
        let curves = (from..to).map(|k| piece(f64::from(k), f64::from(k + 1))).collect();
        Row { curves, turned: false }
    }

    /// A row from 0 to 3 and one from 3 to 5, either longer and each held either way round, are the row from 0 to 5.
    #[test]
    fn rows_go_on_in_each_other_whichever_way_they_are_held() {
        let whole = row(0, 5).list();
        for middle in [1, 3, 4] {
            for (turn_a, turn_b) in [(false, false), (false, true), (true, false), (true, true)] {
                let held = |from, to, turned| {
                    let row = row(from, to);
                    if turned { Row { curves: back(&row.list()).into(), turned } } else { row }
                };
                let all = held(0, middle, turn_a).then(held(middle, 5, turn_b));
                assert_eq!(all.ends(), Some([whole[0], whole[4]]), "{middle} {turn_a} {turn_b}");
                assert_eq!(all.list(), whole, "{middle} {turn_a} {turn_b}");
            }
        }
    }
}
