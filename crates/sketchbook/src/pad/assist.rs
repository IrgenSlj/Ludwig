//! Assist in the pad ([`crate::tool::Assist`]): F8 ortho, F10 the angle steps, F3 snap, each a word in the command line too, and
//! one window for the three.

use super::Pad;
use super::command::PadError;
use super::life::Instant;
use super::line::Told;
use crate::tool::talk::plain;
use crate::tool::{Assist, SIGNS, STEPS, strokes};
use ludwig_book::json::{Error, Fields, FromJson, Out, ToJson, Value};
use ludwig_ops::CommandSpec;
use ludwig_ops::table::ludwig as l;
use ludwig_plane::snap::{Kind, Kinds};

pub(super) static ASSIST: &[Instant] = &[
    (&l::ORTHO, Some(|p, _| p.turn_assist(&l::ORTHO, None))),
    (&l::POLAR, Some(|p, _| p.turn_assist(&l::POLAR, None))),
    (&l::OSNAP, Some(|p, _| p.turn_assist(&l::OSNAP, None))),
    (&l::LINE_WEIGHTS, Some(|p, _| p.turn_assist(&l::LINE_WEIGHTS, None))),
    (&l::AT_POINTER, Some(|p, _| p.turn_assist(&l::AT_POINTER, None))),
    (&l::ASSIST, Some(|p, _| p.show_assist())),
];

/// The kinds a click on a solid takes, in the order the 3D module has them (`ludwig_engine::sight::Catch`).
const ON_SOLIDS: [Kind; 4] = [Kind::End, Kind::Middle, Kind::Centre, Kind::Nearest];

const NO_STEP: &str = "The angle steps are 5, 10, 15, 30, 45 or 90.";

/// What of it changes; what is not said stays.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reassist {
    pub ortho: Option<bool>,
    pub polar: Option<bool>,
    /// The angle steps go on with it, unless the same says that they are off.
    pub step: Option<u32>,
    pub lines: Option<bool>,
    pub instruments: Option<bool>,
    pub osnap: Option<bool>,
    pub kind: Option<(Kind, bool)>,
}

impl FromJson for Reassist {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let kind = f.opt::<String>("kind")?.map(|id| {
            let sign =
                SIGNS.iter().find(|s| s.id == id).ok_or_else(|| Error::new("a kind of snap").in_field("kind"))?;
            Ok((sign.kind, f.req("on")?))
        });
        Ok(Self {
            ortho: f.opt("ortho")?,
            polar: f.opt("polar")?,
            step: f.opt("step")?,
            lines: f.opt("lines")?,
            instruments: f.opt("instruments")?,
            osnap: f.opt("osnap")?,
            kind: kind.transpose()?,
        })
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Assisting {
    pub now: Assist,
    pub open: bool,
}

/// What the window and its key show.
#[derive(Clone, Debug, PartialEq)]
pub struct AssistView {
    pub now: Assist,
    pub open: bool,
    /// The kinds of the next place: those that are on, or the one asked for it.
    pub snaps: Kinds,
    /// Every kind of snap with its sign; none while the window is shut.
    pub signs: Vec<SignView>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SignView {
    pub id: &'static str,
    pub name: &'static str,
    pub lines: Vec<[[f64; 2]; 2]>,
}

/// Every kind of snap with its sign.
pub(super) fn signs() -> Vec<SignView> {
    SIGNS.iter().map(|s| SignView { id: s.id, name: s.name, lines: strokes(s.kind) }).collect()
}

/// The row whose name these words begin with, and the last of them: what it becomes.
fn named(text: &str) -> Option<(&'static CommandSpec, String)> {
    let (name, to) = text.rsplit_once(' ')?;
    let name = plain(name);
    let rows = [&l::ORTHO, &l::POLAR, &l::OSNAP, &l::LINE_WEIGHTS, &l::AT_POINTER];
    let row = rows.into_iter().find(|row| [row.id, row.name].map(plain).contains(&name))?;
    Some((row, plain(to)))
}

/// An angle step as it is typed: `30`, `30°`.
fn degrees(step: &str) -> Option<u32> {
    step.trim_end_matches('°').parse().ok()
}

/// Whether the row is one of the three, which work the same with a drawing in sight and without one.
pub(super) fn is_assist(row: &CommandSpec) -> bool {
    [&l::ORTHO, &l::POLAR, &l::OSNAP, &l::LINE_WEIGHTS, &l::AT_POINTER, &l::POINTS, &l::ASSIST].contains(&row)
}

impl Pad {
    fn show_assist(&mut self) {
        self.assist.open = !self.assist.open;
        self.changed.chrome = true;
    }

    /// Turns one of the three on or off, or round.
    fn turn_assist(&mut self, row: &CommandSpec, on: Option<bool>) {
        let now = &mut self.assist.now;
        let one = match row {
            row if *row == l::ORTHO => &mut now.ortho,
            row if *row == l::POLAR => &mut now.polar,
            row if *row == l::LINE_WEIGHTS => &mut now.weights,
            row if *row == l::AT_POINTER => &mut now.values,
            _ => &mut now.osnap,
        };
        *one = on.unwrap_or(!*one);
        self.assisted();
    }

    /// Whether the lines of a drawing of the model show thin, in every view.
    pub(super) fn shows_thin(&self) -> bool {
        std::ptr::eq(self.program, &ludwig_ops::modes::LUDWIG) && !self.assist.now.weights
    }

    /// The tool in hand looks again at the place where the pointer is.
    fn assisted(&mut self) {
        self.changed.chrome = true;
        self.see_again();
    }

    pub(super) fn set_assist(&mut self, by: Reassist) -> Result<(), PadError> {
        if by.step.is_some_and(|step| !STEPS.contains(&step)) {
            return Err(PadError::Invalid(NO_STEP));
        }
        let now = &mut self.assist.now;
        *now = Assist {
            ortho: by.ortho.unwrap_or(now.ortho),
            polar: by.polar.unwrap_or(now.polar || by.step.is_some()),
            step: by.step.unwrap_or(now.step),
            lines: by.lines.unwrap_or(now.lines),
            instruments: by.instruments.unwrap_or(now.instruments),
            osnap: by.osnap.unwrap_or(now.osnap),
            kinds: match by.kind {
                Some((kind, true)) => now.kinds.with(kind),
                Some((kind, false)) => now.kinds.without(kind),
                None => now.kinds,
            },
            weights: now.weights,
            values: now.values,
            points: now.points,
        };
        self.assisted();
        Ok(())
    }

    /// One of the three with what it becomes, typed: `ortho on`, `polar 30`. The name alone is a command as any other.
    pub(super) fn assist_typed(&mut self, text: &str) -> Option<Told> {
        let (row, to) = named(text)?;
        match to.as_str() {
            "on" => self.turn_assist(row, Some(true)),
            "off" => self.turn_assist(row, Some(false)),
            step if *row == l::POLAR => {
                let step = degrees(step);
                let done = step.map(|step| self.set_assist(Reassist { step: Some(step), ..Reassist::default() }));
                if !matches!(done, Some(Ok(()))) {
                    return Some(Err(NO_STEP.into()));
                }
            }
            _ => return None,
        }
        self.assist_said(row).map(Ok)
    }

    /// Whether these are two words that go together, among others: `ortho on`, `polar 30`.
    pub(super) fn is_assist(text: &str) -> bool {
        named(text).is_some_and(|(row, to)| matches!(&*to, "on" | "off") || *row == l::POLAR && degrees(&to).is_some())
    }

    /// How one of the three stands.
    pub(super) fn assist_said(&self, row: &CommandSpec) -> Option<String> {
        let now = self.assist.now;
        let on = match row {
            row if *row == l::ORTHO => now.ortho,
            row if *row == l::POLAR && now.polar => return Some(format!("{} {}°", row.name, now.step)),
            row if *row == l::POLAR => false,
            row if *row == l::OSNAP => now.osnap,
            row if *row == l::LINE_WEIGHTS => now.weights,
            row if *row == l::AT_POINTER => now.values,
            row if *row == l::POINTS => return Some(self.points_said().into()),
            _ => return None,
        };
        Some(format!("{} {}", row.name, if on { "on" } else { "off" }))
    }

    pub(super) fn assist_view(&self) -> AssistView {
        let Assisting { now, open } = self.assist;
        let signs = if open { signs() } else { Vec::new() };
        AssistView { now, open, snaps: self.places.helped(now).snaps(), signs }
    }
}

impl ToJson for SignView {
    fn write(&self, out: &mut Out) {
        out.obj().field("id", &self.id).field("name", &self.name).field("lines", &self.lines);
    }
}

impl ToJson for AssistView {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        self.now.fields(&mut o);
        // What a click on a solid leaves out, a bit each: the page hands it on to the 3D module.
        let snaps = self.snaps;
        let out = (0..).zip(ON_SOLIDS).fold(0u32, |out, (i, kind)| if snaps.has(kind) { out } else { out | 1 << i });
        o.field_if(out != 0, "out", &out);
        o.field("open", &self.open).field_if(self.open, "steps", &STEPS).field_if(self.open, "signs", &self.signs);
    }
}

#[test]
fn the_call_context_is_independent_of_the_hand() {
    let mut pad = Pad::new(super::Config {
        project: "p".into(),
        seed: 3,
        epoch_ms: 0.0,
        catalogue: crate::tool::catalogue::Catalogue::pad(),
    });
    let entry = pad.entry;
    let before = pad.call_cx(entry).assist;
    pad.set_assist(Reassist { ortho: Some(true), step: Some(45), osnap: Some(false), ..Default::default() }).unwrap();
    assert_eq!(pad.call_cx(entry).assist, before);
}
