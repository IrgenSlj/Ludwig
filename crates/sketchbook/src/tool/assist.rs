//! Assist (V297): what helps the hand to be exact. Ortho holds the next place level or upright, the angle steps draw a line,
//! and an instrument where it is asked to, to a round angle, and snap draws a place to an exact point near it. All three are
//! the person's settings, not the drawing's, and hold the hand alone: a place typed or called is where it was given.

use super::PointsOn;
use crate::{Point2, Vec2};
use ludwig_book::json::{Error, Fields, FromJson, Obj, Out, ToJson, Value};
use ludwig_plane::guide::Guide;
use ludwig_plane::snap::{Kind, Kinds};

/// The angle steps there are, degrees.
pub const STEPS: [u32; 6] = [5, 10, 15, 30, 45, 90];

/// An octagon for round signs: no sine at run time.
const H: f64 = core::f64::consts::FRAC_1_SQRT_2;
const ROUND: [[f64; 2]; 8] = [[1.0, 0.0], [H, H], [0.0, 1.0], [-H, H], [-1.0, 0.0], [-H, -H], [0.0, -1.0], [H, -H]];

/// A kind of snap that a person turns on and off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sign {
    pub kind: Kind,
    pub id: &'static str,
    pub name: &'static str,
}

const fn sign(kind: Kind, id: &'static str, name: &'static str) -> Sign {
    Sign { kind, id, name }
}

/// Every kind but the places along an angle step, which go with the steps, and the grid's.
pub const SIGNS: [Sign; 9] = [
    sign(Kind::End, "end", "End"),
    sign(Kind::Intersection, "intersection", "Intersection"),
    sign(Kind::Middle, "middle", "Middle"),
    sign(Kind::Centre, "centre", "Centre"),
    sign(Kind::Quadrant, "quadrant", "Quadrant"),
    sign(Kind::Perpendicular, "perpendicular", "Perpendicular"),
    sign(Kind::Tangent, "tangent", "Tangent"),
    sign(Kind::Track, "track", "Track"),
    sign(Kind::Nearest, "nearest", "Nearest"),
];

/// The lines of a kind's sign, from -1 to 1 across and up: the mark at the point, and the one in the window.
pub fn strokes(kind: Kind) -> Vec<[[f64; 2]; 2]> {
    let ring = |pts: &[[f64; 2]]| (0..pts.len()).map(|i| [pts[i], pts[(i + 1) % pts.len()]]).collect::<Vec<_>>();
    let cross = |k: f64| vec![[[-k, -k], [k, k]], [[-k, k], [k, -k]]];
    match kind {
        Kind::End => ring(&[[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]),
        Kind::Intersection => cross(1.0),
        Kind::Middle => ring(&[[-1.0, -0.8], [1.0, -0.8], [0.0, 1.0]]),
        Kind::Centre => ring(&ROUND),
        Kind::Quadrant => ring(&[[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]]),
        Kind::Perpendicular => vec![[[-1.0, -1.0], [1.0, -1.0]], [[0.0, -1.0], [0.0, 1.0]]],
        Kind::Tangent => {
            let mut lines = ring(&ROUND);
            lines.push([[-1.0, 1.0], [1.0, 1.0]]);
            lines
        }
        Kind::Nearest => ring(&[[-1.0, 1.0], [1.0, 1.0], [-1.0, -1.0], [1.0, -1.0]]),
        Kind::Track | Kind::Along => cross(0.6),
        Kind::Grid => vec![[[-1.0, 0.0], [1.0, 0.0]], [[0.0, -1.0], [0.0, 1.0]]],
    }
}

/// What helps the hand now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Assist {
    pub ortho: bool,
    /// Whether there are angle steps, and how many degrees they are apart.
    pub polar: bool,
    pub step: u32,
    /// Whether a line is drawn to them, and an instrument turned.
    pub lines: bool,
    pub instruments: bool,
    pub osnap: bool,
    /// The kinds that are on, kept while snap is off.
    pub kinds: Kinds,
    /// Whether a drawing shows how thick its lines print, or all of them thin (V396).
    pub weights: bool,
    /// Whether length and angle stand beside the pointer (V400).
    pub values: bool,
    /// Where what is picked shows its points (V442).
    pub points: PointsOn,
}

impl Default for Assist {
    fn default() -> Self {
        let kinds = Kinds::ALL.without(Kind::Grid);
        Self {
            ortho: false,
            polar: true,
            step: 15,
            lines: true,
            instruments: false,
            osnap: true,
            kinds,
            weights: false,
            values: true,
            points: PointsOn::default(),
        }
    }
}

impl Assist {
    /// With Shift down ortho is the other way round.
    pub fn shifted(self, shift: bool) -> Self {
        Self { ortho: self.ortho != shift, ..self }
    }

    /// What a place is drawn to.
    pub fn snaps(&self) -> Kinds {
        let on = if self.osnap { self.kinds } else { Kinds::NONE };
        on.with(Kind::Along)
    }

    /// The lines through `from` that a place is drawn to: under ortho the level and the upright one.
    pub fn guides(&self, from: Point2) -> Vec<Guide> {
        match self {
            Self { ortho: true, .. } => Guide::polar(from, 90),
            Self { polar: true, lines: true, step, .. } => Guide::polar(from, *step as u16),
            _ => Vec::new(),
        }
    }

    /// `at` level with `from`, or upright from it, as `hand` lies more one way or the other. The other number stays to the bit.
    pub fn square(from: Point2, hand: Point2, at: Point2) -> Point2 {
        let Vec2 { x, y } = hand - from;
        if x.abs() >= y.abs() { Point2::new(at.x, from.y) } else { Point2::new(from.x, at.y) }
    }
}

impl ToJson for Assist {
    fn write(&self, out: &mut Out) {
        self.fields(&mut out.obj());
    }
}

impl Assist {
    pub(crate) fn fields(&self, o: &mut Obj) {
        let off: Vec<&str> = SIGNS.iter().filter(|s| !self.kinds.has(s.kind)).map(|s| s.id).collect();
        o.field("ortho", &self.ortho).field("polar", &self.polar).field("step", &self.step);
        o.field("lines", &self.lines).field("instruments", &self.instruments);
        o.field("osnap", &self.osnap).field("off", &off).field("weights", &self.weights);
        o.field("values", &self.values).field("points", &self.points);
    }
}

/// As it was kept: a step or a kind that this version does not know is left out.
impl FromJson for Assist {
    fn read(v: &Value) -> Result<Self, Error> {
        let (f, d) = (Fields::of(v)?, Self::default());
        let off: Vec<String> = f.or("off", Vec::new())?;
        let off = SIGNS.iter().filter(|s| off.iter().any(|id| id == s.id));
        Ok(Self {
            ortho: f.or("ortho", d.ortho)?,
            polar: f.or("polar", d.polar)?,
            step: f.opt("step")?.filter(|step| STEPS.contains(step)).unwrap_or(d.step),
            lines: f.or("lines", d.lines)?,
            instruments: f.or("instruments", d.instruments)?,
            osnap: f.or("osnap", d.osnap)?,
            weights: f.or("weights", d.weights)?,
            values: f.or("values", d.values)?,
            points: f.or("points", d.points)?,
            kinds: off.fold(d.kinds, |kinds, s| kinds.without(s.kind)),
        })
    }
}
