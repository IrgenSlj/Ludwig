//! A view that is looked at again after a change. What a line shows hangs only on what lies over it in the view, so a line away
//! from every body that came, went or moved, and from every edge that did in a body that stayed, is as it was. The rest is
//! found again, and all of it is equal to the bit to a first look. So it is when it is found a part at a time ([`Scene::look_on`]): a line that
//! is still to be found is one more that is not as it was.

use super::changed::{any, covers, deep, strands};
use super::{BESIDE, Placed, Seen, Strand, Unseen, drawn, much, shaded};
use crate::body::Body;
use crate::near::each_close;
use ludwig_math::effort::Effort;
use ludwig_math::interval::Box3;
use ludwig_math::sorted::ranked;
use ludwig_math::transform::{Frame, Transform};

/// How far round what changed its change can reach in the view, mm: well over what is looked at beside a line.
pub(super) const REACH: f64 = 10.0 * BESIDE;

/// A view of bodies, each called by a key that is another one when its shape or its place is, or whether it is clear.
pub struct Scene<K> {
    to_view: Transform,
    pub(super) bodies: Vec<Kept<K>>,
    /// Placed for a look that is not done.
    ahead: Vec<Kept<K>>,
    /// Which lines lie wholly behind another, from the first look at these bodies on.
    shaded: Option<Vec<bool>>,
    /// What it takes to find a line of this view, as it did for the last of them.
    pace: u64,
    anew: usize,
}

/// What it may take to find a line, until some are found.
const PACE: u64 = 1_000;
/// So few lines are left for the next look, which finds them with others.
const FEW: usize = 100;
/// What it takes to place a body, for each of its lines.
const PLACED: usize = 20;
/// What it takes to say of a line whether it lies behind another.
const SHADED: usize = 8;

pub(super) struct Kept<K> {
    pub(super) key: K,
    pub(super) placed: Placed,
    pub(super) strands: Vec<Strand>,
    /// Where each of them lies in the view, and what it shows.
    pub(super) boxes: Vec<Box3>,
    lines: Vec<Vec<Seen>>,
    /// Which of them are still to be found.
    left: Vec<bool>,
}

impl<K: PartialEq + Copy> Scene<K> {
    /// The view's z points to the eye.
    pub fn new(view: &Frame) -> Self {
        let to_view = Transform::from_frame(view).inverse();
        Self { to_view, bodies: vec![], ahead: vec![], shaded: None, pace: PACE, anew: 0 }
    }

    /// Every line of the bodies that lie behind the plane of the view, where they stand.
    pub fn look(&mut self, bodies: &[(K, &Body, Transform)]) -> Result<Vec<Seen>, Unseen> {
        self.look_through(bodies, |_| false)
    }

    /// The same, where what stands behind a `clear` body is seen through it, as through glass.
    pub fn look_through(
        &mut self,
        bodies: &[(K, &Body, Transform)],
        clear: impl Fn(K) -> bool,
    ) -> Result<Vec<Seen>, Unseen> {
        Ok(self.look_on(bodies, clear, &mut Effort::all())?.expect("all of it is done"))
    }

    /// The same with no more than that `effort`; `None` where it was not enough, and the next look goes on from there.
    pub fn look_on(
        &mut self,
        bodies: &[(K, &Body, Transform)],
        clear: impl Fn(K) -> bool,
        effort: &mut Effort,
    ) -> Result<Option<Vec<Seen>>, Unseen> {
        self.anew = 0;
        if !self.place(bodies, clear, effort)? || !self.find(bodies, effort)? {
            return Ok(None);
        }
        let of = |(i, k): (usize, &Kept<K>)| {
            k.lines.iter().flatten().map(|l| Seen { body: i, ..l.clone() }).collect::<Vec<_>>()
        };
        Ok(Some(self.bodies.iter().enumerate().flat_map(of).collect()))
    }

    /// Has each body where it stands, and says of each line whether what it shows is still to be found. Whether they all are there.
    fn place(
        &mut self,
        bodies: &[(K, &Body, Transform)],
        clear: impl Fn(K) -> bool,
        effort: &mut Effort,
    ) -> Result<bool, Unseen> {
        let keys = || bodies.iter().map(|body| body.0);
        if self.shaded.is_some() && self.bodies.iter().map(|kept| kept.key).eq(keys()) {
            return Ok(true);
        }
        // The earlier of two lines that lie on each other is drawn, so what is kept stays in its order.
        let (mut next, mut after) = (0, vec![]);
        for key in keys() {
            let place = self.bodies[next..].iter().position(|kept| kept.key == key);
            next += place.map_or(0, |n| n + 1);
            after.push((place.is_some(), next));
        }
        let mut made: Vec<Option<Kept<K>>> = std::mem::take(&mut self.ahead).into_iter().map(Some).collect();
        let (mut from, mut short) = (0, false);
        for (i, (key, body, at)) in bodies.iter().enumerate().filter(|(i, _)| !after[*i].0) {
            let there = made[from..].iter().position(|m| m.as_ref().is_some_and(|m| m.key == *key));
            self.ahead.extend(match there {
                Some(n) => {
                    from += n + 1;
                    made[from - 1].take()
                }
                None if effort.is_spent() => {
                    short = true;
                    None
                }
                None => Some(Kept::new(*key, Placed::new(i, body, at.then(&self.to_view), clear(*key))?, effort)),
            });
        }
        if !short {
            self.settle(&after);
        }
        Ok(!short)
    }

    /// Puts what was placed among what stays, as `after` has it: whether each was there, and how many were before it or are it.
    fn settle(&mut self, after: &[(bool, usize)]) {
        let mut old: Vec<Option<Kept<K>>> = std::mem::take(&mut self.bodies).into_iter().map(Some).collect();
        let mut made = std::mem::take(&mut self.ahead).into_iter();
        let mut stay = |(there, next): &(bool, usize)| if *there { old[next - 1].take() } else { made.next() };
        self.bodies = after.iter().map(|a| stay(a).expect("it stays, or was made")).collect();
        let (mut near, mut again, mut run) = (vec![], vec![], 0);
        for (kept, (there, next)) in self.bodies.iter_mut().zip(after) {
            run = if *there { 0 } else { run + 1 };
            if *there {
                again.extend(&kept.left);
            } else {
                // One that is not there may be the next of them, changed; any other would do too, and find more lines again.
                again.extend(kept.after(old.get_mut(next + run - 1).and_then(Option::take), &mut near));
            }
        }
        near.extend(old.iter().flatten().filter_map(Kept::over));
        if again.contains(&false) {
            let all = self.bodies.iter().flat_map(|k| k.strands.iter().zip(&k.boxes));
            let deep: Vec<Box3> = all.map(|(s, b)| deep(*b, s.depths())).collect();
            each_close(&deep, &near, |s, _| again[s] = true);
        }
        self.bodies.iter_mut().flat_map(|k| &mut k.left).zip(again).for_each(|(left, again)| *left = again);
        self.shaded = None;
    }

    /// Finds what the lines show that are left, those beside each other at once. Whether none is left.
    fn find(&mut self, bodies: &[(K, &Body, Transform)], effort: &mut Effort) -> Result<bool, Unseen> {
        let all: Vec<&Strand> = self.bodies.iter().flat_map(|k| &k.strands).collect();
        let boxes: Vec<Box3> = self.bodies.iter().flat_map(|k| &k.boxes).copied().collect();
        let mut left: Vec<bool> = self.bodies.iter().flat_map(|k| &k.left).copied().collect();
        let known = self.shaded.is_some();
        let shaded = self.shaded.get_or_insert_with(|| shaded(&all));
        let mut found: Vec<Option<Vec<Seen>>> =
            left.iter().zip(&*shaded).map(|(left, shaded)| (*left && *shaded).then(Vec::new)).collect();
        // The rest goes on without them, by its own numbers.
        let shows: Vec<usize> = (0..all.len()).filter(|i| !shaded[*i]).collect();
        let strands: Vec<&Strand> = shows.iter().map(|i| all[*i]).collect();
        let boxes: Vec<Box3> = shows.iter().map(|i| boxes[*i]).collect();
        if !known {
            effort.spend(SHADED * all.len());
            much(&strands, &boxes, effort)?;
        }
        let placed: Vec<(&Body, &Placed)> =
            bodies.iter().zip(&self.bodies).map(|((_, body, _), k)| (*body, &k.placed)).collect();
        let mut wanted: Vec<usize> = (0..shows.len()).filter(|n| left[shows[*n]]).collect();
        if !effort.is_all() {
            wanted = along(&wanted, &boxes);
        }
        while !wanted.is_empty() && !effort.is_spent() {
            let (before, many) = (effort.spent(), effort.for_each(self.pace).min(wanted.len()));
            let rest = wanted.split_off(many);
            for (n, lines) in wanted.iter().zip(drawn(&placed, &strands, &boxes, &wanted, effort)) {
                found[shows[*n]] = Some(lines);
            }
            self.pace = (effort.spent() - before) / many as u64;
            wanted = rest;
            // A few more would take as long to make ready as to find.
            if effort.for_each(self.pace) < FEW {
                break;
            }
        }
        left.iter_mut().zip(&found).for_each(|(left, found)| *left &= found.is_none());
        self.anew = found.iter().flatten().count();
        let of = self.bodies.iter_mut().flat_map(|k| k.lines.iter_mut().zip(&mut k.left));
        for ((line, is), (found, left)) in of.zip(found.into_iter().zip(&left)) {
            *is = *left;
            if let Some(found) = found {
                *line = found;
            }
        }
        Ok(!left.contains(&true))
    }

    /// How many lines the last look had to find again.
    pub fn anew(&self) -> usize {
        self.anew
    }
}

impl<K> Kept<K> {
    /// All of the view it can change; `None` for a body before the plane.
    fn over(&self) -> Option<Box3> {
        self.placed.boxes.iter().copied().reduce(Box3::union).map(any)
    }

    fn new(key: K, (placed, strands): (Placed, Vec<Strand>), effort: &mut Effort) -> Self {
        effort.spend(PLACED * (strands.len() + 1));
        let boxes = strands.iter().map(Strand::bounds).collect();
        let (lines, left) = (vec![vec![]; strands.len()], vec![true; strands.len()]);
        Self { key, placed, strands, boxes, lines, left }
    }

    /// Takes over the lines of what it was before that are still the same. Tells for each line whether it is to be found
    /// again, and adds to `near` where the others are too.
    fn after(&mut self, mut old: Option<Self>, near: &mut Vec<Box3>) -> Vec<bool> {
        let covered = old.as_ref().and_then(|old| covers(&old.placed, &self.placed));
        let (Some(old), Some(covered)) = (&mut old, covered) else {
            near.extend(self.over().into_iter().chain(old.and_then(|old| old.over())));
            return vec![true; self.strands.len()];
        };
        near.extend(covered);
        let (lines, left, was) = (&mut self.lines, &mut self.left, &mut old.lines);
        let again = strands([(&old.strands, &old.boxes), (&self.strands, &self.boxes)], near, |i, j| {
            (lines[j], left[j]) = (std::mem::take(&mut was[i]), old.left[i]);
        });
        again.iter().zip(&self.left).map(|(again, left)| *again || *left).collect()
    }
}

/// Those at these places in the order in which they lie along the longer side of the view, so that some of them that follow each other lie beside each
/// other, and only what is beside them has to be looked at.
fn along(wanted: &[usize], boxes: &[Box3]) -> Vec<usize> {
    let Some(all) = boxes.iter().copied().reduce(Box3::union) else { return vec![] };
    let wide = all.max.x - all.min.x > all.max.y - all.min.y;
    let begins = |n: &usize| if wide { boxes[*n].min.x } else { boxes[*n].min.y };
    ranked(wanted.iter().map(begins)).into_iter().map(|at| wanted[at]).collect()
}
