//! A view of the solids that is cut open by the plane of a section (V400): what stands before the plane is not seen, and the eye may go
//! round as in any other. The cut lies in the depth of the picture, which begins at the plane, so a painter needs nothing for it but the
//! matrices it is given; the faces of the cut are those of the section's own drawing.

use ludwig_book::eye::LENS;
use ludwig_book::frame::Frame;
use ludwig_geometry::DVec3;

use super::{Corners, NEAR, Parts, View, extent, stand};

/// How much of a mm the eye must come nearer the plane for each mm of its look, or the plane is seen on edge and cuts nothing.
const EDGE: f64 = 1e-3;

/// What a view is cut by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Plane {
    on: DVec3,
    /// Away from who looks at the section, one long.
    into: DVec3,
}

impl Plane {
    fn of(frame: &Frame) -> Option<Self> {
        let Frame::Plane { origin, u, v } = frame else { return None };
        let into = v.cross(*u);
        let into = DVec3::new(into.x, into.y, into.z).try_normalize()?;
        Some(Self { on: DVec3::new(origin.x, origin.y, origin.z), into })
    }

    /// How far behind the plane a point lies, mm; less than none before it.
    fn behind(&self, p: DVec3) -> f64 {
        self.into.dot(p - self.on)
    }
}

impl View {
    /// Is cut by the plane of a section from now on, or no longer. The eye stays where it is.
    pub fn cut(&mut self, by: Option<&Frame>) {
        self.cut = by.and_then(Plane::of);
    }

    /// Looks straight at the plane of a section and is cut by it: in perspective, with all that lies behind it in sight.
    pub fn stand_before(&mut self, frame: &Frame, parts: &Parts) {
        self.cut(Some(frame));
        self.format = None;
        self.look_through(frame, 1.0, parts);
        (self.perspective, self.lens, self.lean) = (true, LENS, 1.0);
        self.fit(parts);
    }

    /// The plane that cuts it now. From behind it, or along it, the solids are seen whole.
    fn open(&self) -> Option<Plane> {
        self.cut.filter(|cut| match self.eye() {
            Some(eye) => cut.behind(eye) < -EDGE,
            None => cut.into.dot(self.axes().eye) < -EDGE,
        })
    }

    /// Whether the plane cuts it now.
    pub fn is_open(&self) -> bool {
        self.open().is_some()
    }

    /// Whether a point is not cut away.
    pub(super) fn left(&self, p: DVec3) -> bool {
        self.open().is_none_or(|cut| cut.behind(p) >= -EDGE)
    }

    /// How far along a line of sight, from `through` towards the eye, the plane lies: nothing nearer is seen.
    pub(super) fn until(&self, through: DVec3, eye: DVec3) -> Option<f64> {
        let cut = self.open()?;
        let nearer = cut.into.dot(eye);
        Some(if nearer < 0.0 { -cut.behind(through) / nearer } else { f64::NEG_INFINITY })
    }

    /// What is left of these boxes, for the view to be fitted to: each corner before the plane is brought back to it.
    pub(super) fn left_of(&self, mut boxes: Vec<Corners>) -> Vec<Corners> {
        if let Some(cut) = self.cut {
            let some = |b: &Corners| b.iter().any(|p| cut.behind(*p) > 0.0);
            if boxes.iter().any(some) {
                boxes.retain(some);
            }
            for p in boxes.iter_mut().flatten() {
                *p -= cut.into * cut.behind(*p).min(0.0);
            }
        }
        boxes
    }

    /// The depth of a point in clip space, as [`View::rows`] has it, where the view is cut: it begins at the plane instead of the solids' nearest
    /// corner. For a point P mm behind the plane and w off it is 2sP − w, so divided by w it is −1 all over the plane, and s has it
    /// reach 1 at the farthest.
    pub(super) fn depth_behind(&self, parts: &Parts) -> Option<(DVec3, f64, f64)> {
        let cut = self.open()?;
        let front = self.axes().front;
        let nearer = self.away().map_or(0.0, |away| -1.0 / away);
        let ends = extent(parts, |p| {
            let (off, behind) = (self.how_far(p), cut.behind(p));
            DVec3::new(off, behind, if off > NEAR { behind / off } else { 0.0 })
        });
        let [low, high] = ends.unwrap_or([DVec3::ONE, DVec3::ONE]);
        let far = match self.eye() {
            // Beside the eye a corner may lie as far off as nothing. No line of sight goes on faster than those to the picture's corners.
            Some(eye) if low.x <= NEAR => {
                let corners = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]];
                let at = corners.map(|[x, y]| cut.behind(self.through([x * self.size[0], y * self.size[1]])));
                at.into_iter().fold(f64::NEG_INFINITY, f64::max) - cut.behind(eye)
            }
            _ => high.z,
        };
        // A little more, as the farthest corner is to be seen.
        let twice = 2.0 / (far.max(1.0) * 1.001);
        Some((cut.into * twice - front * nearer, 1.0, twice * cut.behind(self.middle) - 1.0))
    }

    /// The boxes a view is fitted to.
    pub(super) fn stands_in(&self, parts: &Parts) -> Vec<Corners> {
        self.left_of(stand(parts).collect())
    }
}
