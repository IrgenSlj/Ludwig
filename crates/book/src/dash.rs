//! Broken lines: a centreline cut into dashes and dots by arc length.
//!
//! Lengths are multiples of the line's mean width, so a dashed pencil line and a dashed marker line look alike, and
//! the pattern keeps its proportions at every zoom. The cut is pure geometry over [`Node`]s; [`crate::paint`] turns
//! the pieces into ink.

use crate::Point2;
use crate::json::{self, Error, FromJson, Out, ToJson, Value};
use crate::outline::Node;
use crate::pen::Dash;

mod made;
pub use made::{Layer, MOST, Made};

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

fn steps(dash: Dash) -> Vec<Step> {
    if let Dash::Made(made) = dash {
        return made.steps();
    }
    let [line, gap] = dash.lengths();
    match dash.usual() {
        Dash::Dashed => vec![Step::On(line), Step::Off(gap)],
        Dash::Dotted => vec![Step::Dot, Step::Off(gap)],
        Dash::DashDot => vec![Step::On(line), Step::Off(gap), Step::Dot, Step::Off(gap)],
        _ => Vec::new(),
    }
}

/// The names of [`Dash::ALL`], in its order.
const NAMES: [&str; 4] = ["solid", "dashed", "dotted", "dash_dot"];
/// What one is called that a hand made (V282), before its pieces.
const MADE: &str = "made";
/// How long a line or a gap may be, in hundredths of the line's width.
const LONGEST: f64 = 50_000.0;

impl Dash {
    /// The one it is a kind of: solid, dashed, dotted, or dash and dot.
    pub fn usual(self) -> Self {
        match self {
            Dash::Own { line: 0, .. } => Dash::Dotted,
            Dash::Own { dot: false, .. } => Dash::Dashed,
            Dash::Own { .. } => Dash::DashDot,
            usual => usual,
        }
    }

    /// What it is called, whatever its lengths.
    pub fn name(self) -> &'static str {
        if let Dash::Made(_) = self {
            return MADE;
        }
        Self::ALL.iter().position(|&d| d == self.usual()).map_or("", |i| NAMES[i])
    }

    pub fn named(name: &str) -> Option<Self> {
        NAMES.iter().position(|&n| n == name).map(|i| Self::ALL[i])
    }

    /// How long its line and its gap are, in line widths; a dot has no length, and nothing is broken in a solid one. One made by
    /// hand has more than these two, and none here.
    pub fn lengths(self) -> [f64; 2] {
        match self {
            Dash::Solid | Dash::Made(_) => [0.0, 0.0],
            Dash::Dashed => [6.0, 4.0],
            Dash::Dotted => [0.0, 3.0],
            Dash::DashDot => [8.0, 3.0],
            Dash::Own { line, gap, .. } => [f64::from(line) / 100.0, f64::from(gap) / 100.0],
        }
    }

    /// This kind with other lengths, in line widths; of a dotted one the gap alone counts.
    pub fn with(self, [line, gap]: [f64; 2]) -> Result<Self, &'static str> {
        let usual = self.usual();
        if usual.is_solid() {
            return Err("a solid line has no gaps");
        }
        if let Dash::Made(_) = usual {
            return Err("a line type made by hand says each of its pieces");
        }
        // As they are kept, so that what is taken here is read again.
        let (line, gap) = ((line * 100.0).round(), (gap * 100.0).round());
        // The ends are round: a gap no longer than the line is wide closes.
        if !(gap > 100.0 && gap <= LONGEST) {
            return Err("a gap is longer than the line is wide, and at most 500 times as long");
        }
        let dotted = usual == Dash::Dotted;
        if !(dotted || (1.0..=LONGEST).contains(&line)) {
            return Err("the line of a dash is at most 500 times as long as it is wide");
        }
        let line = if dotted { 0 } else { line as u16 };
        let own = Dash::Own { line, gap: gap as u16, dot: usual != Dash::Dashed };
        Ok(if own.lengths() == usual.lengths() { usual } else { own })
    }

    /// Its name, then the lengths of its own if it has any: `dashed 10 5`, `dotted 4`.
    pub fn said(self) -> String {
        if let Dash::Made(made) = self {
            return made.said();
        }
        let mut said = self.name().to_owned();
        if let Dash::Own { .. } = self {
            let [line, gap] = self.lengths();
            for l in [line, gap].into_iter().filter(|&l| l > 0.0) {
                said.push(' ');
                say(&mut said, l);
            }
        }
        said
    }

    /// Reads what [`Dash::said`] writes.
    pub fn read_said(said: &str) -> Result<Self, &'static str> {
        const FORM: &str = "a dash is solid, dashed, dotted or dash_dot, then at will how long its line and its gap are, in line \
                            widths: dashed 10 5, dotted 4; or made and up to 8 pieces, a gap below zero, a dot 0, each with \
                            its strength in percent if less than 100: made 10 -3 0 -3 6@40 -3";
        let mut words = said.split(' ');
        let name = words.next().unwrap_or_default();
        if name == MADE {
            return Made::read(words);
        }
        let usual = Self::named(name).ok_or(FORM)?;
        let mut next = || words.next().map(|w| json::from_str::<f64>(w).map_err(|_| FORM)).transpose();
        let (first, second) = (next()?, next()?);
        if words.next().is_some() {
            return Err(FORM);
        }
        match (first, second) {
            (None, _) => Ok(usual),
            (Some(gap), None) if usual == Dash::Dotted => usual.with([0.0, gap]),
            (Some(line), Some(gap)) if usual != Dash::Dotted => usual.with([line, gap]),
            _ => Err(FORM),
        }
    }
}

/// A number without its `.0`. Trimmed by a text it would bring the search of whole texts into the page's module.
fn say(to: &mut String, l: f64) {
    let l = json::to_string(&l);
    to.push_str(l.strip_suffix(".0").unwrap_or(&l));
}

impl ToJson for Dash {
    fn write(&self, out: &mut Out) {
        out.str(&self.said());
    }
}

impl FromJson for Dash {
    fn read(v: &Value) -> Result<Self, Error> {
        Self::read_said(&String::read(v)?).map_err(Error::new)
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

/// What a pattern is fitted to: a line's mean width and its length.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Measure {
    pub width: f64,
    pub length: f64,
}

impl Measure {
    pub fn of(nodes: &[Node]) -> Self {
        Self { width: width(nodes), length: length(nodes) }
    }
}

fn length(nodes: &[Node]) -> f64 {
    nodes.windows(2).map(|w| w[0].at.distance(w[1].at)).sum()
}

pub(crate) fn lerp(a: &Node, b: &Node, t: f64) -> Node {
    let between = |a: f64, b: f64| a + (b - a) * t;
    Node { at: a.at.lerp(b.at, t), r: between(a.r, b.r), press: between(a.press, b.press), t: between(a.t, b.t) }
}

/// Cuts a centreline into pieces. A solid dash, a single node or a pattern too fine to see gives the whole line
/// as one run.
pub fn split(nodes: &[Node], dash: Dash) -> Vec<Piece> {
    cut(nodes, &steps(dash), 0.0, Measure::of(nodes))
}

/// [`split`] for one layer of a line type, on a stretch that begins `before` along a line of the measure `whole`: the pattern
/// goes on over a cut.
pub(crate) fn split_from(nodes: &[Node], Layer { lead, dash, .. }: Layer, before: f64, whole: Measure) -> Vec<Piece> {
    // It begins `lead` further on, so the line begins that much before the end of a turn.
    let late = if lead > 0.0 { (sample(dash).iter().sum::<f64>() - lead) * whole.width } else { 0.0 };
    cut(nodes, &steps(dash), before + late, whole)
}

/// How many times its width a line's pattern is laid by in 3D, where lines are a pixel wide whatever their pen: a house on a
/// screen shows a fine line's dashes so.
const FAR: f64 = 4.0;

/// The runs of a broken line as 3D shows them, each a centreline: a dot is a short run, and a short line keeps two turns of
/// its pattern at least, where its own length has them.
pub(crate) fn seen(nodes: &[Node], dash: Dash) -> Vec<Vec<Node>> {
    let whole = Measure::of(nodes);
    let steps: Vec<Step> = steps(dash).into_iter().map(|s| if let Step::Dot = s { Step::On(1.0) } else { s }).collect();
    let period =
        whole.width * steps.iter().map(|s| if let Step::On(l) | Step::Off(l) = s { *l } else { 0.0 }).sum::<f64>();
    let width = whole.width * (whole.length / (2.0 * period)).clamp(1.0, FAR);
    let runs = cut(nodes, &steps, 0.0, Measure { width, ..whole });
    runs.into_iter().filter_map(|p| if let Piece::Run(run) = p { Some(run) } else { None }).collect()
}

fn cut(nodes: &[Node], steps: &[Step], before: f64, whole: Measure) -> Vec<Piece> {
    let w = whole.width;
    let long = |s: Step| if let Step::On(l) | Step::Off(l) = s { l * w } else { 0.0 };
    let period: f64 = steps.iter().map(|&s| long(s)).sum();
    if steps.is_empty() || nodes.len() < 2 || !period.is_finite() || period <= 0.0 || whole.length / period > MAX_PIECES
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
    if before > 0.0 {
        // The step the line is in there; a dot just passed is the stretch before's.
        let mut past = before % period;
        while past >= long(steps[i]) {
            past -= long(steps[i]);
            i = (i + 1) % steps.len();
        }
        left = long(steps[i]) - past;
        run = matches!(steps[i], Step::On(_)).then(|| vec![nodes[0]]);
    } else {
        enter(&mut i, &mut left, &mut run, &mut out, nodes[0]);
    }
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
        (0..=10).map(|i| Node { at: Point2::new(len * i as f64 / 10.0, 0.0), r, press: 0.5, t: 0.0 }).collect()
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

    /// Lengths of its own (V240): what is said is read again, and the usual ones are no others.
    #[test]
    fn a_dash_has_the_lengths_it_is_given() {
        let own = Dash::Dashed.with([10.0, 5.5]).unwrap();
        assert_eq!((own.said().as_str(), own.usual(), own.name()), ("dashed 10 5.5", Dash::Dashed, "dashed"));
        let pieces: Vec<_> = split(&straight(100.0, 0.5), own).iter().map(span).collect();
        assert!((pieces[1].0 - 15.5).abs() < 1e-9 && (pieces[1].1 - 25.5).abs() < 1e-9, "{pieces:?}");
        let said = ["solid", "dashed", "dotted 4", "dash_dot 12.25 3", "dashed 0.5 2"];
        assert_eq!(said.map(|s| Dash::read_said(s).unwrap().said()), said);
        assert_eq!(Dash::read_said("dash_dot 8 3"), Ok(Dash::DashDot));
        assert_eq!(Dash::read_said("dotted 4").unwrap().lengths(), [0.0, 4.0]);
        for wrong in
            ["solid 3 3", "dashed 6", "dashed 6 1", "dashed 0 4", "dotted 1 4", "dashed 6 4 2", "dashed x 4", "wavy"]
        {
            assert!(Dash::read_said(wrong).is_err(), "{wrong}");
        }
        // Rounded, this gap is as long as the line is wide, and what is kept would not be read again.
        assert!(Dash::Dashed.with([6.0, 1.004]).is_err() && Dash::Dashed.with([0.004, 4.0]).is_err());
    }

    /// Cut anywhere, a line of any width keeps its pattern: the dashes on both sides of a cut are one dash.
    #[test]
    fn the_pattern_goes_on_over_a_cut() {
        let nodes: Vec<Node> = (0..=40)
            .map(|i| Node { at: Point2::new(2.5 * i as f64, 0.0), r: 0.2 + 0.02 * i as f64, press: 0.5, t: 0.0 })
            .collect();
        for dash in [Dash::Dashed, Dash::Dotted, Dash::DashDot] {
            let whole: Vec<_> = split(&nodes, dash).iter().map(span).collect();
            for places in [vec![13.7], vec![0.4, 8.0, 8.1, 31.25], (1..80).map(|i| 0.5 * i as f64).collect()] {
                let ends: Vec<f64> = std::iter::once(0.0).chain(places).chain([40.0]).collect();
                let kept: Vec<[f64; 2]> = ends.windows(2).map(|w| [w[0], w[1]]).collect();
                let mut joined: Vec<(f64, f64)> = Vec::new();
                for s in crate::outline::stretches(&nodes, &kept) {
                    let start = s.nodes[0].at.x;
                    for (a, b) in split_from(&s.nodes, dash.layers()[0], s.before, s.whole).iter().map(span) {
                        match joined.last_mut() {
                            Some(last) if a == start && b > a && (last.1 - a).abs() < 1e-9 && last.1 > last.0 => {
                                last.1 = b
                            }
                            _ => joined.push((a, b)),
                        }
                    }
                }
                let near = |(p, q): (&(f64, f64), &(f64, f64))| (p.0 - q.0).abs() < 1e-9 && (p.1 - q.1).abs() < 1e-9;
                assert!(joined.len() == whole.len() && joined.iter().zip(&whole).all(near), "{joined:?}\n{whole:?}");
            }
        }
    }

    #[test]
    fn a_cut_at_the_end_of_a_dash_leaves_no_ink_after_it() {
        // Width 1: the first dash ends at 6, just where the line is cut.
        let after = crate::outline::stretches(&straight(100.0, 0.5), &[[0.0, 0.6], [0.6, 10.0]]).remove(1);
        let pieces = split_from(&after.nodes, Dash::Dashed.layers()[0], after.before, after.whole);
        assert_eq!((after.before, span(&pieces[0])), (6.0, (10.0, 16.0)));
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
            Node { at: Point2::new(0.0, 0.0), r: 1.0, press: 0.5, t: 0.0 },
            Node { at: Point2::new(9.0, 0.0), r: 1.0, press: 0.5, t: 0.0 },
            Node { at: Point2::new(9.0, 9.0), r: 1.0, press: 0.5, t: 0.0 },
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
        let one = vec![Node { at: Point2::default(), r: 1.0, press: 0.5, t: 0.0 }];
        assert_eq!(split(&one, Dash::Dotted), vec![Piece::Run(one.clone())]);
    }
}
