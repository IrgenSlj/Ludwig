//! A stair goes along with the two levels it joins (OC15c): the new height tells its steps again. It is known by what it is, a
//! part of that role whose treads climb evenly from its level to another one, so nothing about it is kept besides.

use super::leads::Rise;
use crate::refs::TOL;
use crate::solids::Fault;
use crate::solids::shift::{along, locked, normal};
use crate::stair::steps;
use ludwig_book::about::Role;
use ludwig_book::frame::Frame;
use ludwig_book::model::Part;
use ludwig_book::part::How;
use ludwig_book::places::Places;
use ludwig_sketchbook::tool::Cx;

/// A stair as it stands: the height of its foot, that of a step, and how far the levels at its two ends go.
pub(super) struct Climb {
    foot: f64,
    rise: f64,
    by: [f64; 2],
}

impl Climb {
    /// `None` for what is no stair between two levels, or is not to go.
    pub(super) fn of(cx: &Cx, rise: &Rise, part: &Part) -> Option<Self> {
        let all = || part.def.places.iter();
        let How::Depth(thick) = part.def.how else { return None };
        let stair = all().all(|p| part.role(p) == Some(Role::Stair) && cx.book.bound(part, p));
        if !stair || locked(cx, part) || thick <= 0.0 {
            return None;
        }
        let first = part.def.places.first()?;
        let from = cx.book.level_of(part, Some(first))?;
        let foot = from.def.height;
        let step = height(&first.frame)? + thick - foot;
        let mut over = foot;
        for place in all() {
            over += step;
            if (height(&place.frame)? + thick - over).abs() > TOL.mm() {
                return None;
            }
        }
        let to = cx.book.live_levels().find(|l| (l.def.height - over - step).abs() <= TOL.mm())?;
        (step > TOL.mm()).then(|| Self { foot, rise: step, by: [rise.by(from), rise.by(to)] })
    }

    pub(super) fn goes(&self) -> bool {
        self.by != [0.0; 2]
    }

    /// Its treads between the levels where they go: as many as climb with steps like those it has. New ones go on at the top as the
    /// last ones do, and what is too many goes from there.
    pub(super) fn laid(&self, part: &Part, notes: &mut Vec<String>) -> Result<Places, Fault> {
        let was = part.def.places.len();
        let foot = self.foot + self.by[0];
        let high = self.rise * (was + 1) as f64 + self.by[1] - self.by[0];
        // One tread alone does not say where a second would lie.
        let count = if was < 2 { was + 1 } else { steps(high, self.rise) as usize };
        let rise = high / count as f64;
        let How::Depth(thick) = part.def.how else { return Err(Fault::Outside) };
        let mut places = part.def.places.clone();
        while places.len() >= count {
            let last = places.iter().last().map(|p| p.id).ok_or(Fault::Outside)?;
            places.take(last);
        }
        while places.len() + 1 < count {
            let mut back = places.iter().rev();
            let (Some(last), Some(before)) = (back.next(), back.next()) else { return Err(Fault::Outside) };
            let frame = along(&last.frame, &before.frame, &last.frame).ok_or(Fault::Outside)?;
            let id = last.id;
            places.again(id, frame).ok_or(Fault::Outside)?;
        }
        let heights: Vec<f64> = (1..count).map(|k| foot + rise * k as f64 - thick).collect();
        let ids: Vec<_> = places.iter().map(|p| p.id).collect();
        let stands = |id| ids.iter().position(|i| *i == id).map(|k| heights[k]);
        let places = places.carried(|p| at(&p.frame, stands(p.id)?)).ok_or(Fault::Outside)?;
        let mm = |n: f64| n.round() as i64;
        let before = if count == was + 1 { String::new() } else { format!(", {} before", was + 1) };
        notes.push(format!("{} has {count} steps of {} mm{before}", part.def.name, mm(rise)));
        Ok(places)
    }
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
