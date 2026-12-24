//! A view that is looked at again after a change. What a line shows hangs only on what lies over it in the view, so a line away
//! from every body that came, went or moved is as it was. The rest is found again, and all of it is equal to the bit to a
//! first look.

use super::{BESIDE, Placed, Seen, Strand, Unseen, shown};
use crate::body::Body;
use crate::near::each_close;
use ludwig_math::interval::Box3;
use ludwig_math::transform::{Frame, Transform};

/// How far round a changed body its change can reach in the view, mm: well over what is looked at beside a line.
const REACH: f64 = 10.0 * BESIDE;

/// A view of bodies, each called by a key that is another one when its shape or its place is.
pub struct Scene<K> {
    to_view: Transform,
    bodies: Vec<Kept<K>>,
    anew: usize,
}

struct Kept<K> {
    key: K,
    placed: Placed,
    strands: Vec<Strand>,
    /// Where each of them lies in the view, and what it shows.
    boxes: Vec<Box3>,
    lines: Vec<Vec<Seen>>,
}

impl<K: PartialEq + Copy> Scene<K> {
    /// The view's z points to the eye.
    pub fn new(view: &Frame) -> Self {
        Self { to_view: Transform::from_frame(view).inverse(), bodies: vec![], anew: 0 }
    }

    /// Every line of the bodies that lie behind the plane of the view, where they stand.
    pub fn look(&mut self, bodies: &[(K, &Body, Transform)]) -> Result<Vec<Seen>, Unseen> {
        let mut old: Vec<Option<Kept<K>>> = std::mem::take(&mut self.bodies).into_iter().map(Some).collect();
        let (mut now, mut fresh, mut near) = (vec![], vec![], vec![]);
        // The earlier of two lines that lie on each other is drawn, so what is kept stays in its order.
        let mut next = 0;
        for (i, (key, body, at)) in bodies.iter().enumerate() {
            let place = old[next..].iter().position(|k| k.as_ref().is_some_and(|k| k.key == *key));
            let kept = place.and_then(|n| {
                next += n + 1;
                old[next - 1].take()
            });
            fresh.push(kept.is_none());
            now.push(match kept {
                Some(kept) => kept,
                None => {
                    let (placed, strands) = Placed::new(i, body, at.then(&self.to_view))?;
                    let (boxes, lines) = (strands.iter().map(Strand::bounds).collect(), vec![vec![]; strands.len()]);
                    let new = Kept { key: *key, placed, strands, boxes, lines };
                    near.extend(new.over());
                    new
                }
            });
        }
        near.extend(old.iter().flatten().filter_map(Kept::over));

        let all: Vec<&Strand> = now.iter().flat_map(|k| &k.strands).collect();
        let boxes: Vec<Box3> = now.iter().flat_map(|k| &k.boxes).copied().collect();
        let mut again: Vec<bool> = now.iter().zip(&fresh).flat_map(|(k, new)| vec![*new; k.strands.len()]).collect();
        if again.contains(&false) {
            each_close(&boxes, &near, |s, _| again[s] = true);
        }
        let wanted: Vec<usize> = (0..all.len()).filter(|i| again[*i]).collect();
        self.anew = wanted.len();
        let placed: Vec<(&Body, &Placed)> =
            bodies.iter().zip(&now).map(|((_, body, _), k)| (*body, &k.placed)).collect();
        let mut found = shown(&placed, &all, &boxes, &wanted).into_iter();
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
        let mut all = self.placed.boxes.iter().copied().reduce(Box3::union)?;
        // The lines lie flat.
        (all.min.z, all.max.z) = (0.0, 0.0);
        Some(all.expand(REACH))
    }
}
