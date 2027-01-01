//! A view that is looked at again after a change. What a line shows hangs only on what lies over it in the view, so a line away
//! from every body that came, went or moved, and from every edge that did in a body that stayed, is as it was. The rest is
//! found again, and all of it is equal to the bit to a first look.

use super::changed::{any, covers, deep, strands};
use super::{BESIDE, Placed, Seen, Strand, Unseen, shown};
use crate::body::Body;
use crate::near::each_close;
use ludwig_math::interval::Box3;
use ludwig_math::transform::{Frame, Transform};

/// How far round what changed its change can reach in the view, mm: well over what is looked at beside a line.
pub(super) const REACH: f64 = 10.0 * BESIDE;

/// A view of bodies, each called by a key that is another one when its shape or its place is, or whether it is clear.
pub struct Scene<K> {
    to_view: Transform,
    pub(super) bodies: Vec<Kept<K>>,
    anew: usize,
}

pub(super) struct Kept<K> {
    pub(super) key: K,
    pub(super) placed: Placed,
    pub(super) strands: Vec<Strand>,
    /// Where each of them lies in the view, and what it shows.
    pub(super) boxes: Vec<Box3>,
    lines: Vec<Vec<Seen>>,
}

impl<K: PartialEq + Copy> Scene<K> {
    /// The view's z points to the eye.
    pub fn new(view: &Frame) -> Self {
        Self { to_view: Transform::from_frame(view).inverse(), bodies: vec![], anew: 0 }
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
        let mut old: Vec<Option<Kept<K>>> = std::mem::take(&mut self.bodies).into_iter().map(Some).collect();
        let (mut now, mut fresh) = (vec![], vec![]);
        // The earlier of two lines that lie on each other is drawn, so what is kept stays in its order.
        let mut next = 0;
        for (i, (key, body, at)) in bodies.iter().enumerate() {
            let place = old[next..].iter().position(|k| k.as_ref().is_some_and(|k| k.key == *key));
            let kept = place.and_then(|n| {
                next += n + 1;
                old[next - 1].take()
            });
            // One that is not there may be the next of them, changed; any other would do too, and find more lines again.
            fresh.push(kept.is_none().then_some(next + fresh.iter().rev().take_while(|f| Option::is_some(f)).count()));
            now.push(match kept {
                Some(kept) => kept,
                None => {
                    let (placed, strands) = Placed::new(i, body, at.then(&self.to_view), clear(*key))?;
                    let (boxes, lines) = (strands.iter().map(Strand::bounds).collect(), vec![vec![]; strands.len()]);
                    Kept { key: *key, placed, strands, boxes, lines }
                }
            });
        }
        let (mut near, mut again) = (vec![], vec![]);
        for (kept, was) in now.iter_mut().zip(fresh) {
            again.extend(match was {
                None => vec![false; kept.strands.len()],
                Some(was) => kept.after(old.get_mut(was).and_then(Option::take), &mut near),
            });
        }
        near.extend(old.iter().flatten().filter_map(Kept::over));

        let all: Vec<&Strand> = now.iter().flat_map(|k| &k.strands).collect();
        let boxes: Vec<Box3> = now.iter().flat_map(|k| &k.boxes).copied().collect();
        if again.contains(&false) {
            let deep: Vec<Box3> = all.iter().zip(&boxes).map(|(s, b)| deep(*b, s.depths())).collect();
            each_close(&deep, &near, |s, _| again[s] = true);
        }
        let wanted: Vec<usize> = (0..all.len()).filter(|i| again[*i]).collect();
        self.anew = wanted.len();
        let placed: Vec<(&Body, &Placed)> =
            bodies.iter().zip(&now).map(|((_, body, _), k)| (*body, &k.placed)).collect();
        let mut found = shown(&placed, &all, &boxes, &wanted)?.into_iter();
        let slots = now.iter_mut().flat_map(|k| &mut k.lines);
        for (slot, _) in slots.zip(again).filter(|(_, again)| *again) {
            *slot = found.next().expect("one for each that is wanted");
        }
        self.bodies = now;
        let of = |(i, k): (usize, &Kept<K>)| {
            k.lines.iter().flatten().map(|l| Seen { body: i, ..l.clone() }).collect::<Vec<_>>()
        };
        Ok(self.bodies.iter().enumerate().flat_map(of).collect())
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

    /// Takes over the lines of what it was before that are still the same. Tells for each line whether it is to be found
    /// again, and adds to `near` where the others are too.
    fn after(&mut self, mut old: Option<Self>, near: &mut Vec<Box3>) -> Vec<bool> {
        let covered = old.as_ref().and_then(|old| covers(&old.placed, &self.placed));
        let (Some(old), Some(covered)) = (&mut old, covered) else {
            near.extend(self.over().into_iter().chain(old.and_then(|old| old.over())));
            return vec![true; self.strands.len()];
        };
        near.extend(covered);
        let (lines, was) = (&mut self.lines, &mut old.lines);
        strands([(&old.strands, &old.boxes), (&self.strands, &self.boxes)], near, |i, j| {
            lines[j] = std::mem::take(&mut was[i]);
        })
    }
}
