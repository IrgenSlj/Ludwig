//! What stands on a level goes along when the level does (LC3, V236): the rule of the grid's lines, for heights. A solid goes with
//! the level it stands on. One that reaches from there up to a level that stays, or up to the slab there, keeps its top, so walls
//! and columns grow and shrink; a slab hangs under its level, and a roof lies over the lowest level that it covers.

use super::stairs::Climb;
use crate::combine::live;
use crate::refs::TOL;
use crate::solids::Fault;
use crate::solids::shift::{given, locked, normal, shifted, stepped};
use ludwig_book::about::Role;
use ludwig_book::edit::Edit;
use ludwig_book::extent;
use ludwig_book::frame::Frame;
use ludwig_book::level::{Level, LevelId};
use ludwig_book::model::{Book, Part, PartPlace};
use ludwig_book::part::How;
use ludwig_book::solids::said;
use ludwig_sketchbook::Vec3;
use ludwig_sketchbook::tool::Cx;

/// A slab that carries a level: its underside, how far it reaches across and up the model, and how far it rises.
struct Slab {
    under: f64,
    lies: [[f64; 2]; 2],
    by: f64,
}

/// The levels that move, each with its new height.
pub(super) struct Rise<'a> {
    book: &'a Book,
    to: &'a [(LevelId, f64)],
    slabs: Vec<Slab>,
}

/// The edits that take along what stands on these levels, each to its new height.
pub(super) fn moved(cx: &mut Cx, to: &[(LevelId, f64)]) -> Result<Vec<Edit>, Fault> {
    let book = cx.book;
    let mut rise = Rise { book, to, slabs: Vec::new() };
    rise.slabs = live(cx).flat_map(|part| rise.carries(part, locked(cx, part))).collect();
    // One depth is that of the whole solid, so it grows only where all its places do.
    let grows =
        |part: &Part, p: &PartPlace| rise.ends(part, p).is_some_and(|[foot, top]| (top - foot).abs() > TOL.mm());
    let short = live(cx).filter(|part| {
        rise.deep(part).is_none() && part.def.places.iter().any(|p| cx.book.bound(part, p) && grows(part, p))
    });
    let short: Vec<&Part> = short.collect();
    if !short.is_empty() {
        cx.notes.push(format!(
            "keeps its height, for it cannot grow alike in all its places: {}",
            said(short.iter().copied(), true)
        ));
    }
    let mut stairs: Vec<(&Part, Climb)> = live(cx).filter_map(|p| Some((p, Climb::of(cx, &rise, p)?))).collect();
    // A landing half way up would else be a stair of two steps by itself.
    let corners: Vec<&str> = stairs.iter().flat_map(|(_, climb)| climb.corner()).map(|p| p.meta.id.as_str()).collect();
    stairs.retain(|(part, _)| !corners.contains(&part.meta.id.as_str()));
    let other = |part: &Part| {
        !corners.contains(&part.meta.id.as_str()) && !stairs.iter().any(|(s, _)| s.meta.id == part.meta.id)
    };
    let deep = |part: &Part| rise.deep(part).filter(|_| other(part)).map(|(_, deep)| deep);
    if live(cx).filter(|part| rise.any_bound(part)).filter_map(deep).any(|deep| deep.abs() <= TOL.mm()) {
        return Err(Fault::Figure("a solid between two levels would have no height left"));
    }
    let mut edits = shifted(cx, &|part, place| rise.goes(part, place).filter(|_| other(part)), &deep)?;
    let (mut anew, mut wells) = (Vec::new(), Vec::new());
    for (part, climb) in stairs.iter().filter(|(_, climb)| climb.goes()) {
        let (treads, corner) = climb.laid(part, &mut cx.notes)?;
        wells.extend(climb.well(cx, part, &treads, &corner));
        anew.push((*part, treads, None));
        anew.extend(climb.corner().iter().zip(corner).map(|(part, places)| (*part, places, None)));
    }
    edits.extend(given(cx, anew)?);
    edits.extend(wells);
    Ok(edits)
}

impl<'a> Rise<'a> {
    /// How far a level goes.
    pub(super) fn by(&self, level: &Level) -> f64 {
        self.to.iter().find(|(id, _)| id.0 == level.meta.id).map_or(0.0, |(_, to)| to - level.def.height)
    }

    /// The slabs a part is, where it goes with its level.
    fn carries(&self, part: &'a Part, locked: bool) -> Vec<Slab> {
        let one = |place: &PartPlace| {
            let [under, _] =
                extent::heights(self.book, part, place.pose).filter(|_| part.role(place) == Some(Role::Slab))?;
            let by = self.book.level_of(part, Some(place)).map_or(0.0, |l| self.by(l));
            let by = if !locked && self.book.bound(part, place) { by } else { 0.0 };
            Some(Slab { under, lies: lies(self.book, part, place)?, by })
        };
        part.def.places.iter().filter_map(one).collect()
    }

    /// How far what a solid reaches up to goes: a level at its top, or the slab over it. `None` where its top is free.
    fn over(&self, part: &Part, place: &PartPlace, top: f64) -> Option<f64> {
        let meets = |at: f64| (at - top).abs() <= TOL.mm();
        if let Some(level) = self.book.live_levels().find(|l| meets(l.def.height)) {
            return Some(self.by(level));
        }
        let lies = lies(self.book, part, place)?;
        let covers = |slab: &&Slab| (0..2).all(|i| slab.lies[i][0] < lies[i][1] && lies[i][0] < slab.lies[i][1]);
        self.slabs.iter().filter(|s| meets(s.under)).find(covers).map(|s| s.by)
    }

    /// How far the foot and the top of a solid go at one of its places.
    fn ends(&self, part: &Part, place: &PartPlace) -> Option<[f64; 2]> {
        let [foot, top] = extent::heights(self.book, part, place.pose)?;
        let own = || self.book.level_of(part, Some(place)).map_or(0.0, |l| self.by(l));
        let role = part.role(place);
        Some(match role {
            Some(Role::Wall | Role::Column) | None => {
                let own = own();
                [own, self.over(part, place, top).unwrap_or(own)]
            }
            Some(Role::Beam) => [self.over(part, place, top).unwrap_or_else(own); 2],
            Some(Role::Roof) if !part.level_said(place) => {
                let mut covered: Option<&Level> = None;
                for level in self.book.live_levels().filter(|l| (foot - TOL.mm()..top).contains(&l.def.height)) {
                    covered = covered.filter(|c| c.def.height < level.def.height).or(Some(level));
                }
                [covered.map_or_else(own, |l| self.by(l)); 2]
            }
            _ => [own(); 2],
        })
    }

    /// Which end of a solid lies on its own plane, 0 the foot and 1 the top, and how deep it is then; `None` where that stays. Where
    /// nothing binds it, it is how deep it would be, by which it is said to stay.
    fn deep(&self, part: &Part) -> Option<(usize, f64)> {
        let How::Depth(was) = part.def.how else { return None };
        let mut all = None;
        let bound = self.any_bound(part);
        for place in part.def.places.iter() {
            let up = normal(&place.pose.frame)?.z * was.signum();
            let [foot, top] = self.ends(part, place)?;
            if up.abs() < UPRIGHT || (top - foot).abs() <= TOL.mm() || self.book.bound(part, place) != bound {
                return None;
            }
            let now = (usize::from(up < 0.0), was + (top - foot) * was.signum());
            if was.abs() + (top - foot) <= TOL.mm() {
                return Some((now.0, 0.0));
            }
            if all.is_some_and(|(end, deep): (usize, f64)| end != now.0 || (deep - now.1).abs() > TOL.mm()) {
                return None;
            }
            all = all.or(Some(now));
        }
        all
    }

    fn any_bound(&self, part: &Part) -> bool {
        part.def.places.iter().any(|p| self.book.bound(part, p))
    }

    fn goes(&self, part: &Part, place: &PartPlace) -> Option<Frame> {
        let ends = self.ends(part, place)?;
        let by = self.deep(part).map_or(ends[0], |(end, _)| ends[end]);
        (by != 0.0).then(|| stepped(&place.pose.frame, Vec3::new(0.0, 0.0, by)))
    }
}

/// How far a solid reaches along the model's two axes.
pub(super) fn lies(book: &Book, part: &Part, place: &PartPlace) -> Option<[[f64; 2]; 2]> {
    let along = |x, y| extent::along(book, part, place.pose, Vec3::new(x, y, 0.0));
    Some([along(1.0, 0.0)?, along(0.0, 1.0)?])
}

/// The cosine from which on a solid stands upright.
pub(super) const UPRIGHT: f64 = 1.0 - 1e-12;
