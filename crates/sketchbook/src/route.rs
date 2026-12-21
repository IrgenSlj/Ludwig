//! Which sheet each stretch of a straight line falls on.
//!
//! Papers lie over each other on the desk, and a line may run over several. [`route`] cuts it where the topmost sheet
//! that takes ink changes, at the outlines the painter shows, torn edges included. A cut is one point shared by both
//! stretches, and the line drawn the other way gives the same points to the bit.

use crate::ground::Ground;
use crate::model::SheetHead;
use crate::{Point2, Vec2};
use ludwig_math::predicates::{Orientation, orient2d, orient2d_det};
use ludwig_math::tol::Tol;

/// What a sheet does with a line laid on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Takes {
    /// Keeps the ink, however clear the sheet is.
    Ink,
    /// Locked, and hides what lies below: this stretch is not drawn.
    Nothing,
    /// Locked, but what lies below shows: the ink goes there.
    Through,
}

impl Takes {
    /// `None` for a sheet that is not there to be drawn on: hidden or deleted.
    pub fn of(head: &SheetHead) -> Option<Self> {
        if head.hidden || head.meta.deleted {
            None
        } else if !head.locked {
            Some(Takes::Ink)
        } else if head.covers() {
            Some(Takes::Nothing)
        } else {
            Some(Takes::Through)
        }
    }
}

/// One shown sheet of the stack.
#[derive(Clone, Copy, Debug)]
pub struct Surface<'a> {
    pub ground: &'a Ground,
    /// The sheet shown moved by this, in sheet units.
    pub shift: Vec2,
    pub takes: Takes,
}

/// Where a stretch falls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lands {
    /// On this sheet, by its place in the stack given.
    On(usize),
    /// On no sheet that takes ink or stops it.
    Desk,
    /// On a locked sheet that hides what lies below.
    Blocked,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub from: Point2,
    pub to: Point2,
    pub on: Lands,
}

/// The stretches of the line from `a` to `b` over `stack`, bottom sheet first. Neighbours differ in where they fall;
/// a cut closer to another, or to an end, than the kernel's resolution is dropped.
pub fn route(a: Point2, b: Point2, stack: &[Surface]) -> Vec<Stretch> {
    let turned = (b.x, b.y) < (a.x, a.y);
    let (p, q) = if turned { (b, a) } else { (a, b) };
    let mut cuts = Vec::new();
    for s in stack {
        crossings(p, q, s, &mut cuts);
    }
    let along = |c: &Point2| (*c - p).dot(q - p);
    ludwig_math::sorted::sort_by(&mut cuts, |a, b| along(a).total_cmp(&along(b)));

    let apart = |a: Point2, b: Point2| a.distance(b) > Tol::RESOLUTION.mm();
    let mut out: Vec<Stretch> = Vec::new();
    let mut from = p;
    let inner = cuts.into_iter().filter(|c| apart(*c, q));
    for to in inner.chain([q]) {
        if !apart(from, to) && to != q {
            continue;
        }
        let on = lands(from.midpoint(to), stack);
        match out.last_mut() {
            Some(last) if last.on == on => last.to = to,
            _ => out.push(Stretch { from, to, on }),
        }
        from = to;
    }
    if turned {
        out.reverse();
        for s in &mut out {
            std::mem::swap(&mut s.from, &mut s.to);
        }
    }
    out
}

/// Where ink at `at` falls: the topmost sheet there that takes it or stops it.
fn lands(at: Point2, stack: &[Surface]) -> Lands {
    for (i, s) in stack.iter().enumerate().rev() {
        if s.takes == Takes::Through || !s.ground.holds(at - s.shift) {
            continue;
        }
        return if s.takes == Takes::Ink { Lands::On(i) } else { Lands::Blocked };
    }
    Lands::Desk
}

/// The points strictly between `p` and `q` where the line meets the sheet's outline: a corner on the line as it is,
/// else the crossing with an edge.
fn crossings(p: Point2, q: Point2, s: &Surface, out: &mut Vec<Point2>) {
    if s.takes == Takes::Through {
        return;
    }
    let ring = &s.ground.shape;
    let within = |c: Point2| (c - p).dot(q - p) > 0.0 && (q - c).dot(q - p) > 0.0;
    for (i, &e) in ring.iter().enumerate() {
        let (e, f) = (e + s.shift, ring[(i + 1) % ring.len()] + s.shift);
        let (at_e, at_f) = (orient2d(p, q, e), orient2d(p, q, f));
        if at_e == Orientation::Zero {
            out.extend(within(e).then_some(e));
        } else if at_f != Orientation::Zero && at_e != at_f {
            let (dp, dq) = (orient2d_det(e, f, p), orient2d_det(e, f, q));
            if (dp > 0.0) != (dq > 0.0) {
                out.push(p.lerp(q, dp / (dp - dq)));
            }
        }
    }
}
