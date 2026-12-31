//! Spiral, by three points and by call (OC15f): the centre, where it begins, and where it ends. It is drawn of arcs, so what
//! trims, offsets and measures a line knows it already; how far they lie from the true curve is told.

use crate::CONTROLS;
use crate::Command;
use crate::fields;
use crate::refs::{Ref, TOL, segment};
use crate::steps::{Found, Heard, Steps, Takes, drawn, hand, kept, numbers, shown};
use crate::tool::{SAME, add};
use ludwig_book::edit::Edit;
use ludwig_book::family::mm;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_math::angle::degrees;
use ludwig_ops::table::ludwig;
use ludwig_plane::spiral::{Drawn, Fault, MOST_TURNS, Spiral};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Number, Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Outcome, Status, Tool};

pub(crate) const COMMAND: Command = Command::new(
    "A spiral of arcs, by its turns or pitch.",
    Entry::tool(&ludwig::SPIRAL, tool, Call::new(call, r#"{"center":[0,0],"from":[500,0],"to":[2000,0],"turns":3}"#))
        .controls(CONTROLS),
    &[
        fields::CENTER,
        fields::FROM,
        fields::TO,
        fields::RADIUS,
        fields::TURNS,
        fields::PITCH,
        fields::CCW,
        (
            "arcs",
            r#"{"type":"integer","minimum":12,"maximum":96,"multipleOf":2,"description":"Of how many arcs a turn is made: 16 when left out. The answer says how far they lie from the true spiral."}"#,
        ),
    ],
);

/// Of how many arcs a turn is made at first, and how many turns there are.
const ARCS: u32 = 16;
const TURNS: f64 = 3.0;
/// Such a share of a turn is no way of its own: a click is not so true, 0.1 mm at 1.5 m.
const HAIR: f64 = 1e-5;

/// How often it goes round.
#[derive(Clone, Copy, PartialEq)]
enum Goes {
    /// So many whole turns, and on to the way in which its end lies.
    To(f64),
    /// So many, whole or not.
    Round(f64),
    /// As often as keeps the turns so far apart.
    Apart(f64),
}

/// The spiral about `center` that begins at `from` and ends as far from the centre as `to`: there itself, unless its turns are
/// given in another way.
fn made(center: Point2, [from, to]: [Point2; 2], goes: Goes, ccw: bool, arcs: u32) -> Result<Drawn, Fault> {
    let (first, radius) = (from.distance(center), to.distance(center));
    let turns = match goes {
        Goes::To(whole) => {
            let way = |p: Point2| if p.distance(center) > TOL.mm() { degrees(p - center) } else { 0.0 };
            // To or from the centre itself any way is right.
            let on = if radius > TOL.mm() { way(to) - way(from) } else { 0.0 };
            let part = (if ccw { on } else { -on } / 360.0).rem_euclid(1.0);
            // An end that lies a hair short of the way it began on is on it, not a turn farther.
            (whole + if part > 1.0 - HAIR { part - 1.0 } else { part }).max(0.0)
        }
        Goes::Round(turns) => turns,
        Goes::Apart(apart) => Spiral::turns_apart(first, radius, apart),
    };
    Spiral { center, from, radius, turns: if ccw { turns } else { -turns }, arcs }.draw(TOL)
}

fn refusal(why: Fault) -> &'static str {
    match why {
        Fault::Circle => "it ends as far from the centre as it begins: that is a circle",
        Fault::Turns => "a spiral goes round up to 100 times",
        Fault::Arcs => "a turn is made of 12 to 96 arcs, an even number",
        Fault::Small => "the spiral is too small for so many arcs",
        Fault::OutOfSpace => "the spiral leaves model space",
    }
}

/// How true it is, for the person or the program, never less than it strays.
fn told(arcs: u32, stray: f64) -> String {
    format!("{arcs} arcs a turn, within {} mm of the true spiral", mm((stray * 100.0).ceil() / 100.0))
}

/// Spiral: `{"center": ref, "from": ref, "to": ref, "turns": whole}`, or `"radius"` in place of `"to"` with any `"turns"` or
/// with `"pitch"`; clockwise with `"ccw": false`.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let (drawn, arcs) = read(args, cx).map_err(|e| e.to_string())?;
    cx.notes.push(told(arcs, drawn.stray));
    Ok(vec![add(cx, cx.style.pen, cx.nib(), drawn.path)])
}

fn read(args: &Value, cx: &Cx) -> Result<(Drawn, u32), Error> {
    let fields = Fields::of(args)?;
    let curves = crate::refs::curves(cx);
    let place = |key: &str, r: Ref| {
        crate::refs::place(cx, &curves, &r).ok_or_else(|| Error::new("reference does not resolve").in_field(key))
    };
    let (center, from) = (place("center", fields.req("center")?)?, place("from", fields.req("from")?)?);
    let (turns, pitch) = (fields.opt::<f64>("turns")?, fields.opt::<f64>("pitch")?);
    let radius = fields.opt::<f64>("radius")?;
    // `ccw` alone says which way round.
    if [turns, pitch, radius].into_iter().flatten().any(|n| n < 0.0) {
        return Err(Error::new("`turns`, `pitch` and `radius` are above zero"));
    }
    let (to, goes) = match (fields.opt::<Ref>("to")?, radius, turns, pitch) {
        (Some(to), None, Some(turns), None) if turns.fract() == 0.0 => (place("to", to)?, Goes::To(turns)),
        (Some(_), None, ..) => return Err(Error::new("to a point it goes in whole `turns`; give `radius` for others")),
        (None, Some(radius), Some(turns), None) => (Point2::new(center.x + radius, center.y), Goes::Round(turns)),
        (None, Some(radius), None, Some(apart)) => (Point2::new(center.x + radius, center.y), Goes::Apart(apart)),
        (None, Some(_), ..) => return Err(Error::new("give `turns` or `pitch`, one of the two")),
        _ => return Err(Error::new("say where it ends: `to` or `radius`, one of the two")),
    };
    let arcs = fields.or("arcs", ARCS)?;
    let drawn = made(center, [from, to], goes, fields.or("ccw", true)?, arcs);
    Ok((drawn.map_err(|why| Error::new(refusal(why)))?, arcs))
}

struct SpiralTool {
    /// The centre, then where it begins.
    refs: Vec<Ref>,
    /// None while what is typed is no number of turns or no distance.
    goes: Option<Goes>,
    clockwise: bool,
    arcs: Option<u32>,
}

pub(crate) fn tool() -> Box<dyn Tool> {
    hand(SpiralTool { refs: Vec::new(), goes: Some(Goes::To(TURNS)), clockwise: false, arcs: Some(ARCS) })
}

impl SpiralTool {
    fn made(&self, center: Point2, ends: [Point2; 2], goes: Option<Goes>) -> Result<(Drawn, u32), &'static str> {
        let arcs = self.arcs.ok_or(refusal(Fault::Arcs))?;
        let goes = goes.ok_or(refusal(Fault::Turns))?;
        made(center, ends, goes, !self.clockwise, arcs).map(|drawn| (drawn, arcs)).map_err(refusal)
    }

    fn keep(&mut self, made: Result<(Drawn, u32), &'static str>, cx: &mut Cx) -> Outcome {
        match made {
            Ok((drawn, arcs)) => {
                self.refs.clear();
                kept(cx, drawn.path).saying(told(arcs, drawn.stray))
            }
            Err(why) => Outcome::refusal(why),
        }
    }

    /// One number is how many turns; more are that, how far apart they lie, and the arcs. Of the first two the new one counts.
    fn typed(&mut self, text: &str) {
        let typed = numbers(text);
        let [turns, apart, arcs] = [0, 1, 2].map(|k| typed.get(k).copied().flatten());
        let was = self.apart();
        self.goes = match (turns, apart) {
            (_, Some(apart)) if Some(apart) != was || turns.is_none() => {
                Some(Goes::Apart(apart)).filter(|_| apart > 0.0)
            }
            (Some(turns), _) if (0.0..=MOST_TURNS).contains(&turns) && turns.fract() == 0.0 => Some(Goes::To(turns)),
            _ => None,
        };
        self.arcs = match typed.len() {
            0..=2 => self.arcs,
            _ => arcs.filter(|n| (12.0..=96.0).contains(n) && n % 2.0 == 0.0).map(|n| n as u32),
        };
    }

    fn turns(&self) -> Option<f64> {
        if let Some(Goes::To(n) | Goes::Round(n)) = self.goes { Some(n) } else { None }
    }

    fn apart(&self) -> Option<f64> {
        if let Some(Goes::Apart(n)) = self.goes { Some(n) } else { None }
    }
}

impl Steps for SpiralTool {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Place(None)
    }

    fn step(&mut self, Found { at, of, curves, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        let Ok(points) = crate::refs::points(&curves, &self.refs, TOL) else {
            self.forget();
            return Outcome::clear();
        };
        let path = match points[..] {
            [center, from] => {
                let made = self.made(center, [from, at], self.goes);
                if take {
                    return self.keep(made, cx);
                }
                made.ok().map(|(drawn, _)| drawn.path)
            }
            [center] => segment(center, at, TOL).ok(),
            _ => None,
        };
        if take {
            if points.first().is_some_and(|center| center.distance(at) <= TOL.mm()) {
                return if cx.aim.exact { Outcome::refusal(SAME) } else { shown(mark, None) };
            }
            self.refs.push(of);
        }
        shown(mark, path.map(|path| drawn(cx, path)))
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        match act {
            Act::Cycle => self.clockwise = !self.clockwise,
            Act::Text { text, .. } => self.typed(text),
            // The last radius: it ends on the ray it began on, or as far round as its turns lie apart.
            Act::Measure(radius) => {
                return match crate::refs::points(&crate::refs::curves(cx), &self.refs, TOL).as_deref() {
                    Ok(&[center, from]) => {
                        let to = Point2::new(center.x + radius, center.y);
                        let goes = self.goes.map(|goes| if let Goes::To(n) = goes { Goes::Round(n) } else { goes });
                        Heard::Done(self.keep(self.made(center, [from, to], goes), cx))
                    }
                    _ => Heard::Not,
                };
            }
            _ => return Heard::Not,
        }
        Heard::Again
    }

    fn back(&mut self) {
        self.refs.pop();
    }

    fn forget(&mut self) {
        self.refs.clear();
    }

    fn begun(&self) -> bool {
        !self.refs.is_empty()
    }

    fn status(&self) -> Status {
        Status { choice: Some([usize::from(self.clockwise), 2]), ..Status::default() }
    }

    fn talk(&self, _at: &Where) -> Talk {
        let step = match self.refs.len() {
            1 => Step::Length("First radius"),
            2 => Step::Own("Last radius"),
            _ => Step::First("First radius"),
        };
        let wants = match self.refs.len() {
            0 => "Pick the centre, where it begins, then where it ends",
            1 => "Pick where it begins, or type the first radius",
            _ => "Pick where it ends, or type the last radius",
        };
        Talk::new(wants)
            .step(step)
            .way(&["ccw"], "Way", usize::from(self.clockwise), &["Counter-clockwise", "Clockwise"])
            .number(&["turns"], "Turns", Number::count(self.turns(), 0))
            .number(&["pitch"], "Apart", Number::length(self.apart()))
            .number(&["arcs"], "Arcs a turn", Number::count(self.arcs.map(f64::from), 12))
    }
}
