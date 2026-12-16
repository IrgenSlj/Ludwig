//! Broken lines: a centreline cut into dashes and dots by arc length.
//!
//! Lengths are multiples of the line's mean width, so a dashed pencil line and a dashed marker line look alike, and
//! the pattern keeps its proportions at every zoom. The cut is pure geometry over [`Node`]s; [`crate::paint`] turns
//! the pieces into ink.

use crate::Point2;
use crate::outline::Node;
use crate::pen::Dash;

/// More pieces than this and the line is drawn solid: the pattern would be finer than anyone could see.
pub(crate) const MAX_PIECES: f64 = 20_000.0;

/// A piece of a broken line.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    /// A dash: a centreline to outline.
    Run(Vec<Node>),
    /// A dot at a point, as wide as the line.
    Dot(Point2),
}

/// One step of a pattern, in line widths.
#[derive(Clone, Copy, Debug)]
enum Step {
    On(f64),
    Off(f64),
    Dot,
}

fn steps(dash: Dash) -> &'static [Step] {
    match dash {
        Dash::Solid => &[],
        Dash::Dashed => &[Step::On(6.0), Step::Off(4.0)],
        Dash::Dotted => &[Step::Dot, Step::Off(3.0)],
        Dash::DashDot => &[Step::On(8.0), Step::Off(3.0), Step::Dot, Step::Off(3.0)],
    }
}

/// The pattern as drawn and gap lengths in turn, in line widths, a dot drawn as 0: what a client strokes with
/// round ends to show a sample of the line (the pieces here have round ends too). Empty: solid.
pub fn sample(dash: Dash) -> Vec<f64> {
    steps(dash).iter().map(|s| if let Step::On(l) | Step::Off(l) = s { *l } else { 0.0 }).collect()
}

/// The pattern an analytic line `length` long and `width` wide is stroked with, in line widths as [`sample`]
/// gives it; empty where it is solid or the pattern would be too fine to see.
pub fn stroked(dash: Dash, width: f64, length: f64) -> Vec<f64> {
    let pattern = sample(dash);
    let period = pattern.iter().sum::<f64>() * width;
    if length <= period * MAX_PIECES { pattern } else { Vec::new() }
}

/// The mean width of a centreline.
pub fn width(nodes: &[Node]) -> f64 {
    if nodes.is_empty() {
        return 0.0;
    }
    2.0 * nodes.iter().map(|n| n.r).sum::<f64>() / nodes.len() as f64
}

fn length(nodes: &[Node]) -> f64 {
    nodes.windows(2).map(|w| w[0].at.distance(w[1].at)).sum()
}

fn lerp(a: &Node, b: &Node, t: f64) -> Node {
    Node { at: a.at.lerp(b.at, t), r: a.r + (b.r - a.r) * t }
}

/// Cuts a centreline into pieces. A solid dash, a single node or a pattern too fine to see gives the whole line
/// as one run.
pub fn split(nodes: &[Node], dash: Dash) -> Vec<Piece> {
    let steps = steps(dash);
    let w = width(nodes);
    let period: f64 = steps.iter().map(|s| if let Step::On(l) | Step::Off(l) = s { *l } else { 0.0 }).sum::<f64>() * w;
    if steps.is_empty()
        || nodes.len() < 2
        || !period.is_finite()
        || period <= 0.0
        || length(nodes) / period > MAX_PIECES
    {
        return vec![Piece::Run(nodes.to_vec())];
    }
    let mut out = Vec::new();
    let mut i = 0;
    let mut left = 0.0; // what remains of step i, in sheet units
    let mut run: Option<Vec<Node>> = None;
    // Enters step i at `at`: starts a dash, places a dot, or begins a gap.
    let enter = |i: &mut usize, left: &mut f64, run: &mut Option<Vec<Node>>, out: &mut Vec<Piece>, at: Node| loop {
        match steps[*i] {
            Step::On(l) => {
                *run = Some(vec![at]);
                *left = l * w;
                return;
            }
            Step::Off(l) => {
                *left = l * w;
                return;
            }
            Step::Dot => {
                out.push(Piece::Dot(at.at));
                *i = (*i + 1) % steps.len();
            }
        }
    };
    enter(&mut i, &mut left, &mut run, &mut out, nodes[0]);
    for pair in nodes.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let len = a.at.distance(b.at);
        if len <= 0.0 {
            continue;
        }
        let mut done = 0.0;
        while len - done >= left {
            done += left;
            let at = lerp(a, b, done / len);
            if let Some(mut r) = run.take() {
                r.push(at);
                out.push(Piece::Run(r));
            }
            i = (i + 1) % steps.len();
            enter(&mut i, &mut left, &mut run, &mut out, at);
        }
        left -= len - done;
        if let Some(r) = &mut run
            && r.last().is_some_and(|l| l.at != b.at)
        {
            r.push(*b);
        }
    }
    // A dash that would begin exactly at the end has no length.
    if let Some(r) = run.filter(|r| r.len() > 1) {
        out.push(Piece::Run(r));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn straight(len: f64, r: f64) -> Vec<Node> {
        (0..=10).map(|i| Node { at: Point2::new(len * i as f64 / 10.0, 0.0), r }).collect()
    }

    fn span(p: &Piece) -> (f64, f64) {
        match p {
            Piece::Run(n) => (n[0].at.x, n[n.len() - 1].at.x),
            Piece::Dot(at) => (at.x, at.x),
        }
    }

    #[test]
    fn solid_is_one_run() {
        let nodes = straight(100.0, 0.5);
        assert_eq!(split(&nodes, Dash::Solid), vec![Piece::Run(nodes)]);
    }

    #[test]
    fn dashes_follow_the_width() {
        // Width 1: dashes 6 long, gaps 4, over 100 units: ten dashes starting at 0, 10, 20, …
        let pieces = split(&straight(100.0, 0.5), Dash::Dashed);
        assert_eq!(pieces.len(), 10);
        for (k, p) in pieces.iter().enumerate() {
            let (a, b) = span(p);
            assert!((a - 10.0 * k as f64).abs() < 1e-9 && (b - a - 6.0).abs() < 1e-9, "{k}: {a} {b}");
        }
    }

    #[test]
    fn dash_dot_alternates() {
        let pieces = split(&straight(30.0, 0.5), Dash::DashDot);
        let kinds: Vec<bool> = pieces.iter().map(|p| matches!(p, Piece::Dot(_))).collect();
        assert_eq!(kinds, [false, true, false, true, false]);
        assert!((span(&pieces[1]).0 - 11.0).abs() < 1e-9);
    }

    #[test]
    fn dots_are_three_widths_apart_and_follow_corners() {
        let nodes = vec![
            Node { at: Point2::new(0.0, 0.0), r: 1.0 },
            Node { at: Point2::new(9.0, 0.0), r: 1.0 },
            Node { at: Point2::new(9.0, 9.0), r: 1.0 },
        ];
        let at: Vec<Point2> = split(&nodes, Dash::Dotted)
            .into_iter()
            .map(|p| match p {
                Piece::Dot(at) => at,
                Piece::Run(_) => panic!("dotted makes dots only"),
            })
            .collect();
        assert_eq!(at, [Point2::new(0.0, 0.0), Point2::new(6.0, 0.0), Point2::new(9.0, 3.0), Point2::new(9.0, 9.0)]);
    }

    #[test]
    fn too_fine_or_too_short_stays_whole() {
        let fine = straight(1e9, 1e-6);
        assert_eq!(split(&fine, Dash::Dashed).len(), 1);
        let one = vec![Node { at: Point2::default(), r: 1.0 }];
        assert_eq!(split(&one, Dash::Dotted), vec![Piece::Run(one.clone())]);
    }
}
