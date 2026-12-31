//! A stair goes along with the two levels it joins (OC15c): the new height tells its steps again. It is known by what it is, a
//! part of that role whose treads climb evenly from its level to another one, so nothing about it is kept besides. Where steps
//! are missing, a landing or winders stand for them: other parts of that role, each as high as its step and beside the one before.

use super::leads::{Rise, lies};
use crate::combine::live;
use crate::extrude::closed;
use crate::refs::TOL;
use crate::solids::Fault;
use crate::solids::places::level;
use crate::solids::shift::{locked, normal};
use crate::stair::steps;
use crate::stair::well::{self, Step};
use ludwig_book::about::Role;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::level::Level;
use ludwig_book::model::{Anchor, Book, Part};
use ludwig_book::part::How;
use ludwig_book::places::{PartPlace, PlaceId, Places, Pose};
use ludwig_math::sorted::sort_by;
use ludwig_sketchbook::tool::Cx;

/// A stair as it stands: the height of its foot, that of a step, and how far the levels at its two ends go.
pub(super) struct Climb<'a> {
    foot: f64,
    rise: f64,
    by: [f64; 2],
    /// The steps of its corner, a part each, in order; the number of the first.
    corner: Vec<&'a Part>,
    first: usize,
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

/// The part that stands on `level` for a step whose top is at `top`, beside all of `near`.
fn own<'a>(cx: &Cx<'a>, level: &Level, top: f64, near: &[(&Part, &PartPlace)]) -> Option<&'a Part> {
    live(cx).find(|other| {
        let Some((on, thick)) = whole(cx, other) else { return false };
        let mut places = other.def.places.iter();
        let (Some(place), None) = (places.next(), places.next()) else { return false };
        let high = height(&place.pose.frame).is_some_and(|h| (h + thick - top).abs() <= TOL.mm());
        high && on.id() == level.id() && near.iter().all(|step| touch(cx.book, (other, place), *step) == Some(true))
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
        let step = height(&before.pose.frame)? + thick - foot;
        if step <= TOL.mm() {
            return None;
        }
        let (mut number, mut corner, mut first) = (1, Vec::new(), 0);
        for place in places {
            let top = height(&place.pose.frame)? + thick;
            let at = |n: usize| foot + step * n as f64;
            let next = ((top - foot) / step).round() as usize;
            let bare = next > number + 1;
            if next <= number || (at(next) - top).abs() > TOL.mm() || (bare && !corner.is_empty()) {
                return None;
            }
            if bare {
                first = number + 1;
                let mut last = (part, before);
                for k in first..next {
                    let near = [last, (part, place)];
                    let near = if k + 1 == next { &near[..] } else { &near[..1] };
                    let found = own(cx, from, at(k), near)?;
                    last = (found, found.def.places.first()?);
                    corner.push(found);
                }
            }
            (number, before) = (next, place);
        }
        let over = foot + step * (number + 1) as f64;
        let to = cx.book.live_levels().find(|l| (l.def.height - over).abs() <= TOL.mm())?;
        Some(Self { foot, rise: step, by: [rise.by(from), rise.by(to)], corner, first })
    }

    /// Its landing or its winders, parts of their own.
    pub(super) fn corner(&self) -> &[&'a Part] {
        &self.corner
    }

    pub(super) fn goes(&self) -> bool {
        self.by != [0.0; 2]
    }

    /// Its opening in the floor over it, as these new places of its steps need it.
    pub(super) fn well(&self, cx: &Cx, part: &Part, treads: &Places, corner: &[Places]) -> Option<Edit> {
        let mut all = on_figure(cx, part, treads, false)?;
        for (own, places) in self.corner.iter().zip(corner) {
            all.extend(on_figure(cx, own, places, true)?);
        }
        sort_by(&mut all, |a, b| a.top.total_cmp(&b.top));
        well::again(cx, part, &all, self.by[1])
    }

    /// Its treads between the levels where they go, and the steps of its corner: as many as climb like those it has. New ones go on
    /// at the top as the last ones do, and what is too many goes from there; the corner stays the steps it is, with a tread over it.
    pub(super) fn laid(&self, part: &Part, notes: &mut Vec<String>) -> Result<(Places, Vec<Places>), Fault> {
        let mut places = part.def.places.clone();
        let corner = self.first..self.first + self.corner.len();
        let more = corner.len() + 1;
        let was = places.len() + more;
        let foot = self.foot + self.by[0];
        let high = self.rise * was as f64 + self.by[1] - self.by[0];
        let pair = pair(&part.def.places, self.first.saturating_sub(1));
        // One tread alone does not say where a second would lie.
        let count = pair.map_or(was, |_| (steps(high, self.rise) as usize).max(corner.end + 1));
        let rise = high / count as f64;
        while places.len() + more > count {
            let last = places.iter().last().map(|p| p.id).ok_or(Fault::Outside)?;
            places.take(last);
        }
        while places.len() + more < count {
            let (last, [before, after]) = places.iter().last().zip(pair).ok_or(Fault::Outside)?;
            let pose = after.carried(before, last.pose).ok_or(Fault::Outside)?;
            places.copy_at(last.id, pose).ok_or(Fault::Outside)?;
        }
        let up = |number: usize| foot + rise * number as f64;
        let tops: Vec<_> =
            places.iter().map(|p| p.id).zip((1..count).filter(|n| !corner.contains(n)).map(up)).collect();
        let top = |id| tops.iter().find(|(i, _)| *i == id).map(|(_, top)| *top);
        let turned =
            self.corner.iter().zip(corner.clone()).map(|(own, k)| raised(own, &own.def.places, |_| Some(up(k))));
        let turned = turned.collect::<Result<_, _>>()?;
        let mm = |n: f64| n.round() as i64;
        let before = if count == was { String::new() } else { format!(", {was} before") };
        notes.push(format!("{} has {count} steps of {} mm{before}", part.def.name, mm(rise)));
        Ok((raised(part, &places, top)?, turned))
    }
}

/// The steps that a part is at these places, on the figure it is drawn on.
fn on_figure(cx: &Cx, part: &Part, places: &Places, corner: bool) -> Option<Vec<Step>> {
    let How::Depth(thick) = part.def.how else { return None };
    let sheet = cx.book.sheet(&part.def.of)?;
    let Anchor::View { frame, .. } = sheet.head.anchor else { return None };
    let outline = closed(sheet.item(&part.def.outline)?)?;
    let step = |p: &PartPlace| {
        let outline = level(&p.pose.frame, &frame)?.path(&outline, TOL).ok()?;
        Some(Step { outline, top: height(&p.pose.frame)? + thick, corner })
    };
    places.iter().map(step).collect()
}

/// Two treads of one flight, the one after the other: the last two, or where only one lies over the `lower` ones, two of those.
fn pair(places: &Places, lower: usize) -> Option<[Pose; 2]> {
    let all: Vec<Pose> = places.iter().map(|p| p.pose).collect();
    let flight = if all.len() >= lower + 2 { &all[lower..] } else { &all[..lower] };
    flight.last_chunk().copied()
}

/// `places` of the part, the top of each as high as said.
fn raised(part: &Part, places: &Places, top: impl Fn(PlaceId) -> Option<f64>) -> Result<Places, Fault> {
    let How::Depth(thick) = part.def.how else { return Err(Fault::Outside) };
    places.carried(|p| at(&p.pose.frame, top(p.id)? - thick)).ok_or(Fault::Outside)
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
