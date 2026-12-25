//! What a program says its call should come to, and whether it does. A call with a check that fails draws nothing.
//!
//! A length asks one item; the rest ask the solids as they would stand (LC4). A volume and a box alone let a door pass that
//! stands a metre aside, and a roof the wrong way round: a point that should be filled or empty does not.

use super::steps::named;
use super::summary::{count, number};
use crate::tool::catalogue::LUDWIG;
use ludwig_book::card::joined;
use ludwig_book::json::{Error, Fields, FromJson, Out, ToJson, Value};
use ludwig_book::model::PartId;
use ludwig_book::section::{Bulk, Held};
use ludwig_math::tol::RESOLUTION;

/// Of a volume: what the digits of a circle worked out by hand may be off by.
const SHARE: f64 = 1e-4;
/// Of a side of a box, in millimetres.
const SIDE: f64 = 0.01;

#[derive(Clone, Debug, PartialEq)]
pub enum Check {
    /// The length in sheet units, met within the model's resolution, of an item, counted from 0 in the order the call makes
    /// them, or where it makes none, changes them.
    Length { item: usize, length: f64 },
    /// Of one place of a part, in cubic millimetres; the part by its id or as `step:0`.
    Volume { part: String, volume: f64 },
    /// Round all places of a part in the space of the project: its lowest corner, then its highest.
    Box { part: String, sides: [f64; 6] },
    /// A solid has this point of the project inside.
    Filled([f64; 3]),
    /// No solid has it inside or on a face.
    Empty([f64; 3]),
}

impl Check {
    pub(super) fn of_solids(&self) -> bool {
        !matches!(self, Check::Length { .. })
    }

    pub(super) fn point(&self) -> Option<[f64; 3]> {
        match self {
            Check::Filled(p) | Check::Empty(p) => Some(*p),
            _ => None,
        }
    }
}

/// A check and what is there.
#[derive(Clone, Debug, PartialEq)]
pub struct Verdict {
    pub check: Check,
    /// The length or the volume; `None` for the others, or where nothing measures.
    pub is: Option<f64>,
    /// Why it fails, where no number tells it.
    pub why: Option<String>,
}

/// What the engine says of a book that a call would leave.
#[derive(Default)]
pub(super) struct Tried {
    /// What it leaves open.
    pub note: Option<String>,
    /// Every solid there would be; `None` where it was not asked or cannot say.
    pub solids: Option<Vec<Bulk>>,
    /// For each point it was asked for, in that order.
    pub held: Vec<Held>,
}

/// What a call comes to.
pub(super) struct Outcome<'a> {
    /// `makes` or `changes`: whose lengths these are.
    pub does: &'a str,
    pub lengths: &'a [Option<f64>],
    /// What each step made, by which a check names a part.
    pub made: &'a [Vec<String>],
    /// As in [`Tried`].
    pub solids: Option<&'a [Bulk]>,
    /// The same, for the points the checks name.
    pub held: &'a [Held],
}

impl Outcome<'_> {
    pub fn judge(&self, checks: &[Check]) -> Vec<Verdict> {
        let mut held = self.held.iter();
        checks.iter().map(|c| self.verdict(c, c.point().and_then(|_| held.next()))).collect()
    }

    fn verdict(&self, check: &Check, held: Option<&Held>) -> Verdict {
        let (is, why) = match check {
            Check::Length { item, .. } => self.length(*item),
            _ if !LUDWIG => (None, None),
            Check::Volume { part, .. } => match self.bulk(part) {
                Ok(bulk) => (Some(bulk.volume), None),
                Err(why) => (None, Some(why)),
            },
            Check::Box { part, sides } => (None, self.bulk(part).map_or_else(Some, |bulk| aside(bulk, sides))),
            Check::Filled(p) | Check::Empty(p) => (
                None,
                held.map_or_else(
                    || Some(NO_SOLIDS.to_owned()),
                    |h| misplaced(*p, h, matches!(check, Check::Filled(_))),
                ),
            ),
        };
        Verdict { check: check.clone(), is, why }
    }

    fn length(&self, item: usize) -> (Option<f64>, Option<String>) {
        let is = self.lengths.get(item).copied().flatten();
        let why = match (is, self.lengths.len()) {
            (Some(_), _) => None,
            (None, 0) => Some("the call makes and changes no item: leave the check out".to_owned()),
            (None, n) if item < n => Some(format!("item {item} has no length")),
            (None, n) => Some(format!("no item {item}: the call {} {}, counted from 0", self.does, count(n, "item"))),
        };
        (is, why)
    }

    fn bulk(&self, part: &str) -> Result<&Bulk, String> {
        let made = named(part, self.made)?;
        let id = made.as_deref().unwrap_or(part);
        let solids = self.solids.ok_or(NO_SOLIDS)?;
        solids.iter().find(|b| b.part.0 == id).ok_or_else(|| format!("`{part}` is no part with a solid"))
    }
}

const NO_SOLIDS: &str = "the engine is still loading, so no solid can be asked: send it again";

/// Why a box is not round a part.
fn aside(bulk: &Bulk, sides: &[f64; 6]) -> Option<String> {
    let part = &bulk.part.0;
    let Some(room) = bulk.room else { return Some(format!("the box of {part} is not known exactly: check points")) };
    let off = room.iter().zip(sides).any(|(is, want)| (is - want).abs() > SIDE);
    off.then(|| format!("{part} stands in {}, not {}", numbers(&room), numbers(sides)))
}

/// Why a point is not as filled or as empty as it should be.
fn misplaced(p: [f64; 3], held: &Held, filled: bool) -> Option<String> {
    let names = |all: &[PartId]| joined(&all.iter().map(|id| &*id.0).collect::<Vec<_>>(), ", ");
    match (&held.within[..], &held.on[..]) {
        ([], []) if filled => Some(format!("nothing is at {}", numbers(&p))),
        ([], on @ [_, ..]) => Some(format!("{} is on a face of {}: ask beside it", numbers(&p), names(on))),
        (within @ [_, ..], _) if !filled => Some(format!("{} is inside {}", numbers(&p), names(within))),
        _ => None,
    }
}

/// To a thousandth, as `[0, 700, 30]`.
fn numbers(all: &[f64]) -> String {
    let all: Vec<f64> = all.iter().map(|x| (x * 1000.0).round() / 1000.0).collect();
    let all: Vec<String> = all.into_iter().map(number).collect();
    format!("[{}]", joined(&all, ", "))
}

impl Verdict {
    pub fn ok(&self) -> bool {
        match (&self.check, self.is) {
            (Check::Length { length, .. }, Some(is)) => (is - length).abs() <= RESOLUTION,
            (Check::Volume { volume, .. }, Some(is)) => LUDWIG && (is - volume).abs() <= SHARE * is.abs(),
            (Check::Length { .. } | Check::Volume { .. }, None) => false,
            _ => LUDWIG && self.why.is_none(),
        }
    }
}

/// `{"item": 0, "length": 3000}`, `{"part": "step:0", "volume": 270000000}`, `{"part": ..., "box": [x, y, z, x, y, z]}`,
/// `{"filled": [x, y, z]}` or `{"empty": [x, y, z]}`.
impl FromJson for Check {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        if LUDWIG && v.get("item").is_none() {
            if let Some(p) = f.opt("filled")? {
                return Ok(Check::Filled(p));
            }
            if let Some(p) = f.opt("empty")? {
                return Ok(Check::Empty(p));
            }
            let part = f.req("part")?;
            return Ok(match f.opt("box")? {
                Some(sides) => Check::Box { part, sides },
                None => Check::Volume { part, volume: f.req("volume")? },
            });
        }
        let item: u32 = f.req("item")?;
        Ok(Check::Length { item: item as usize, length: f.req("length")? })
    }
}

/// The check with `"ok"`, and for a length or a volume `"is"` (null when nothing measures).
impl ToJson for Verdict {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        match &self.check {
            Check::Length { item, length } => o.field("item", item).field("length", length).field("is", &self.is),
            _ if !LUDWIG => &mut o,
            Check::Volume { part, volume } => o.field("part", part).field("volume", volume).field("is", &self.is),
            Check::Box { part, sides } => o.field("part", part).field("box", sides),
            Check::Filled(p) => o.field("filled", p),
            Check::Empty(p) => o.field("empty", p),
        };
        o.field("ok", &self.ok()).field_if(self.why.is_some(), "why", &self.why);
    }
}

/// Why a check failed, for a person.
pub(super) fn failure(v: &Verdict) -> String {
    let is = number(v.is.unwrap_or(0.0));
    match (&v.why, &v.check) {
        (Some(why), _) => why.clone(),
        (None, Check::Length { item, length }) => format!("item {item} is {is} long, not {}", number(*length)),
        (None, Check::Volume { part, volume }) => format!("{part} holds {is} mm³, not {}", number(*volume)),
        (None, _) => "not checked".to_owned(),
    }
}
