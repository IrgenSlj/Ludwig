//! A stair goes along with the two levels it joins (OC15c): the new height tells its steps again. It is known by what it is, a
//! part of that role whose treads climb evenly from its level to another one, so nothing about it is kept besides. Where one
//! step is missing, a landing stands for it: another part of that role, as high as that step and beside the treads next to it.

use super::leads::{Rise, lies};
use crate::combine::live;
use crate::refs::TOL;
use crate::solids::Fault;
use crate::solids::shift::{along, locked, normal};
use crate::stair::steps;
use ludwig_book::about::Role;
use ludwig_book::frame::Frame;
use ludwig_book::level::Level;
use ludwig_book::model::{Book, Part};
use ludwig_book::part::How;
use ludwig_book::places::{PartPlace, PlaceId, Places};
use ludwig_sketchbook::tool::Cx;

/// A stair as it stands: the height of its foot, that of a step, and how far the levels at its two ends go.
pub(super) struct Climb<'a> {
    foot: f64,
    rise: f64,
    by: [f64; 2],
    /// Which step is a landing, and the part that is it.
    landing: Option<(usize, &'a Part)>,
}

/// A part of a stair: where it stands on a level and how thick it is.
fn whole<'a>(cx: &Cx<'a>, part: &Part) -> Option<(&'a Level, f64)> {
    let How::Depth(thick) = part.def.how else { return None };
    let stair = part.def.places.iter().all(|p| part.role(p) == Some(Role::Stair) && cx.book.bound(part, p));
    if !stair || locked(cx, part) || thick <= 0.0 {
        return None;
    }
    Some((cx.book.level_of(part, part.def.places.first())?, thick))
}

/// The part that stands on `level` for a step whose top is at `top`, between the treads before it and after it.
fn landing<'a>(cx: &Cx<'a>, level: &Level, top: f64, (part, between): (&Part, [&PartPlace; 2])) -> Option<&'a Part> {
    live(cx).find(|other| {
        let Some((own, thick)) = whole(cx, other) else { return false };
        let mut places = other.def.places.iter();
        let (Some(place), None) = (places.next(), places.next()) else { return false };
        let high = height(&place.frame).is_some_and(|h| (h + thick - top).abs() <= TOL.mm());
        high && own.id() == level.id()
            && between.iter().all(|p| touch(cx.book, (other, place), (part, p)) == Some(true))
    })
}

/// Whether two of them meet in the plan, by the boxes round them.
fn touch(book: &Book, one: (&Part, &PartPlace), other: (&Part, &PartPlace)) -> Option<bool> {
    let [a, b] = [lies(book, one.0, one.1)?, lies(book, other.0, other.1)?];
    Some((0..2).all(|i| a[i][0] <= b[i][1] + TOL.mm() && b[i][0] <= a[i][1] + TOL.mm()))
}

impl<'a> Climb<'a> {
    /// `None` for what is no stair between two levels, or is not to go.
    pub(super) fn of(cx: &Cx<'a>, rise: &Rise, part: &Part) -> Option<Self> {
        let (from, thick) = whole(cx, part)?;
        let foot = from.def.height;
        let mut places = part.def.places.iter();
        let mut before = places.next()?;
        let step = height(&before.frame)? + thick - foot;
        if step <= TOL.mm() {
            return None;
        }
        let (mut number, mut stands) = (1, None);
        for place in places {
            let top = height(&place.frame)? + thick;
            let at = |n: usize| (foot + step * n as f64 - top).abs() <= TOL.mm();
            number += 1;
            if stands.is_none() && at(number + 1) {
                stands = Some((number, landing(cx, from, top - step, (part, [before, place]))?));
                number += 1;
            }
            if !at(number) {
                return None;
            }
            before = place;
        }
        let over = foot + step * (number + 1) as f64;
        let to = cx.book.live_levels().find(|l| (l.def.height - over).abs() <= TOL.mm())?;
        Some(Self { foot, rise: step, by: [rise.by(from), rise.by(to)], landing: stands })
    }

    /// The landing of it, a part of its own.
    pub(super) fn landing(&self) -> Option<&'a Part> {
        self.landing.map(|(_, part)| part)
    }

    pub(super) fn goes(&self) -> bool {
        self.by != [0.0; 2]
    }

    /// Its treads between the levels where they go, and its landing: as many steps as climb like those it has. New ones go on at the
    /// top as the last ones do, and what is too many goes from there; the landing stays the step it is, with a tread over it.
    pub(super) fn laid(&self, part: &Part, notes: &mut Vec<String>) -> Result<(Places, Option<Places>), Fault> {
        let mut places = part.def.places.clone();
        let stands = self.landing.map(|(number, _)| number);
        let own = usize::from(stands.is_some()) + 1;
        let was = places.len() + own;
        let foot = self.foot + self.by[0];
        let high = self.rise * was as f64 + self.by[1] - self.by[0];
        let pair = pair(&part.def.places, stands);
        // One tread alone does not say where a second would lie.
        let count = pair.map_or(was, |_| (steps(high, self.rise) as usize).max(stands.map_or(0, |n| n + 2)));
        let rise = high / count as f64;
        while places.len() + own > count {
            let last = places.iter().last().map(|p| p.id).ok_or(Fault::Outside)?;
            places.take(last);
        }
        while places.len() + own < count {
            let (last, [before, after]) = places.iter().last().zip(pair).ok_or(Fault::Outside)?;
            let (id, frame) = (last.id, along(after, before, &last.frame).ok_or(Fault::Outside)?);
            places.again(id, frame).ok_or(Fault::Outside)?;
        }
        let treads = (1..count).filter(|n| Some(*n) != stands);
        let numbers: Vec<_> = places.iter().map(|p| p.id).zip(treads).collect();
        let up = |number: usize| foot + rise * number as f64;
        let number = |id| numbers.iter().find(|(i, _)| *i == id).map(|(_, number)| *number);
        let landing = match self.landing {
            Some((step, landing)) => Some(raised(landing, &landing.def.places, |_| Some(up(step)))?),
            None => None,
        };
        let mm = |n: f64| n.round() as i64;
        let before = if count == was { String::new() } else { format!(", {was} before") };
        notes.push(format!("{} has {count} steps of {} mm{before}", part.def.name, mm(rise)));
        Ok((raised(part, &places, |id| number(id).map(up))?, landing))
    }
}

/// Two treads of one flight, the one after the other: the last two, or where the upper flight has but one, two of the lower.
fn pair(places: &Places, landing: Option<usize>) -> Option<[&Frame; 2]> {
    let all: Vec<&Frame> = places.iter().map(|p| &p.frame).collect();
    let lower = landing.map_or(0, |number| number - 1);
    let flight = if all.len() >= lower + 2 { &all[lower..] } else { &all[..lower] };
    flight.last_chunk().copied()
}

/// `places` of the part, the top of each as high as said.
fn raised(part: &Part, places: &Places, top: impl Fn(PlaceId) -> Option<f64>) -> Result<Places, Fault> {
    let How::Depth(thick) = part.def.how else { return Err(Fault::Outside) };
    places.carried(|p| at(&p.frame, top(p.id)? - thick)).ok_or(Fault::Outside)
}

/// How high a plane that lies flat, seen from above, is.
fn height(frame: &Frame) -> Option<f64> {
    let Frame::Plane { origin, .. } = frame else { return None };
    (normal(frame)?.z > super::leads::UPRIGHT).then_some(origin.z)
}

fn at(frame: &Frame, height: f64) -> Option<Frame> {
    let Frame::Plane { mut origin, u, v } = *frame else { return None };
    origin.z = height;
    Some(Frame::Plane { origin, u, v })
}
