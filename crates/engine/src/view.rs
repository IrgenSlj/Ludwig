//! Where the solids are seen from, and which face lies under a point of the screen. The page paints with the
//! matrices this gives and sends the pointer here; it works out nothing itself.
//!
//! The view is parallel, as a drawn axonometric is: one length on the screen is one length in the model wherever it
//! lies, so a zoom is px per mm as on a sheet, and a pick is a straight line through the model. World z is up on the
//! screen. All of it is reckoned in f64 from the middle of the view, and only what the painter takes is f32, so a
//! model far from the origin does not tremble.

use ludwig_book::model::PartId;
use ludwig_geometry::DVec3;
use ludwig_geometry::placement::Placement;
use ludwig_math::angle::direction;

use crate::region::Refusal;
use crate::solids::{Placed, Shape};

/// Px per mm, from a town to a hair.
const SCALES: [f64; 2] = [1e-5, 1e4];
/// How much of the screen the model fills when it is fitted.
const FILL: f64 = 0.86;
/// Half the width of the mark at the origin, px.
const CROSS: f64 = 16.0;
/// Degrees the view turns for each px dragged.
const TURN: f64 = 0.4;

type Parts = [(PartId, Result<Placed, Refusal>)];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// The point of the model in the middle of the screen.
    middle: DVec3,
    /// Degrees the eye stands round the upright axis from +x, and above the ground.
    turn: f64,
    tilt: f64,
    px_per_mm: f64,
    /// Width and height in px.
    size: [f64; 2],
}

/// The screen's right and up, and the way to the eye, as unit vectors of the model.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Axes {
    right: DVec3,
    up: DVec3,
    eye: DVec3,
}

/// What the painter needs for one occurrence of a part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// From the part's own coordinates to clip space, by columns.
    pub clip: [f32; 16],
    /// The way to the eye in the part's own coordinates: a face looks at us by its normal's share of it.
    pub eye: [f32; 3],
    /// As `clip`, for the point of the ground (height 0) straight under each point: where the part's shade falls.
    pub foot: [f32; 16],
}

/// The face of a solid under a point of the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Pick {
    pub part: PartId,
    /// Which of its places, in the part's order.
    pub place: usize,
    /// In the mesh's order: [`Shape::faces`] has its name.
    pub face: usize,
    /// Where on it, in the model.
    pub at: DVec3,
}

impl View {
    /// From the front left and above, on a screen of this many px.
    pub fn new(width: f64, height: f64) -> Self {
        let mut view = Self { middle: DVec3::ZERO, turn: -120.0, tilt: 30.0, px_per_mm: 0.1, size: [1.0, 1.0] };
        view.resize(width, height);
        view
    }

    /// Keeps what is in the middle there. A size that is none is left alone.
    pub fn resize(&mut self, width: f64, height: f64) {
        if [width, height].iter().all(|n| n.is_finite() && *n >= 1.0) {
            self.size = [width, height];
        }
    }

    pub fn px_per_mm(&self) -> f64 {
        self.px_per_mm
    }

    fn axes(&self) -> Axes {
        let way = |deg| direction(deg).map_or((1.0, 0.0), |d| (d.x(), d.y()));
        let ((ca, sa), (ce, se)) = (way(self.turn), way(self.tilt));
        Axes {
            right: DVec3::new(-sa, ca, 0.0),
            up: DVec3::new(-se * ca, -se * sa, ce),
            eye: DVec3::new(ce * ca, ce * sa, se),
        }
    }

    /// Turns the model under the pointer: across round the upright axis, up and down from below to straight above.
    pub fn orbit(&mut self, dx: f64, dy: f64) {
        if dx.is_finite() && dy.is_finite() {
            self.turn = (self.turn - dx * TURN).rem_euclid(360.0);
            self.tilt = (self.tilt + dy * TURN).clamp(-90.0, 90.0);
        }
    }

    /// Moves the model with the pointer.
    pub fn pan(&mut self, dx: f64, dy: f64) {
        let Axes { right, up, .. } = self.axes();
        let to = self.middle + (up * dy - right * dx) / self.px_per_mm;
        if to.is_finite() {
            self.middle = to;
        }
    }

    /// Zooms by a factor, what is under `at` staying there.
    pub fn zoom(&mut self, at: [f64; 2], by: f64) {
        let scale = (self.px_per_mm * by).clamp(SCALES[0], SCALES[1]);
        if scale.is_finite() {
            let under = self.through(at);
            self.px_per_mm = scale;
            self.middle += under - self.through(at);
        }
    }

    /// Shows all of the solids, in the middle. With none, the view stays.
    pub fn fit(&mut self, parts: &Parts) {
        let axes = self.axes();
        let Some([low, high]) = extent(parts, |p| DVec3::new(axes.right.dot(p), axes.up.dot(p), axes.eye.dot(p)))
        else {
            return;
        };
        let (middle, across) = ((low + high) / 2.0, high - low);
        self.middle = axes.right * middle.x + axes.up * middle.y + axes.eye * middle.z;
        // A solid seen end on has no width to fit.
        let scale = (self.size[0] / across.x.max(1e-9)).min(self.size[1] / across.y.max(1e-9)) * FILL;
        self.px_per_mm = scale.clamp(SCALES[0], SCALES[1]);
    }

    /// The point of the model at `at` on the screen, on the plane through the middle.
    fn through(&self, [x, y]: [f64; 2]) -> DVec3 {
        let Axes { right, up, .. } = self.axes();
        self.middle + (right * (x - self.size[0] / 2.0) - up * (y - self.size[1] / 2.0)) / self.px_per_mm
    }

    /// Where a point of the model shows on the screen.
    pub fn screen(&self, p: DVec3) -> [f64; 2] {
        let (Axes { right, up, .. }, d) = (self.axes(), p - self.middle);
        [self.size[0] / 2.0 + right.dot(d) * self.px_per_mm, self.size[1] / 2.0 - up.dot(d) * self.px_per_mm]
    }

    /// For each part, in order, what to paint each of its places with; none for a part with no solid.
    pub fn looks(&self, parts: &Parts) -> Vec<Vec<Look>> {
        let axes = self.axes();
        let (near, far) = self.depth(parts);
        let ground = DVec3::new(1.0, 1.0, 0.0);
        let look = |place: &Placement| {
            let basis = place.basis();
            let deep = 2.0 / (far - near);
            // Each height of the model taken so many times.
            let clip = |keep: DVec3| -> [f32; 16] {
                let off = place.origin() * keep - self.middle;
                let row = |axis: DVec3, k: f64, add: f64| {
                    let own = basis.transpose() * (axis * keep) * k;
                    [own.x, own.y, own.z, axis.dot(off) * k + add]
                };
                let rows = [
                    row(axes.right, 2.0 * self.px_per_mm / self.size[0], 0.0),
                    row(axes.up, 2.0 * self.px_per_mm / self.size[1], 0.0),
                    row(axes.eye, deep, -1.0 - near * deep),
                    [0.0, 0.0, 0.0, 1.0],
                ];
                std::array::from_fn(|i| rows[i % 4][i / 4] as f32)
            };
            let eye = basis.transpose() * axes.eye;
            Look { clip: clip(DVec3::ONE), eye: [eye.x as f32, eye.y as f32, eye.z as f32], foot: clip(ground) }
        };
        let of = |placed: &Placed| placed.places.iter().map(look).collect();
        parts.iter().map(|(_, made)| made.as_ref().map(of).unwrap_or_default()).collect()
    }

    /// How far the solids reach towards the eye and away from it. The nearest and farthest corner stand a little inside
    /// the depth the screen can tell apart.
    fn depth(&self, parts: &Parts) -> (f64, f64) {
        let eye = self.axes().eye;
        let depth = extent(parts, |p| DVec3::splat(eye.dot(p - self.middle)));
        depth.map_or((1.0, -1.0), |[low, high]| (high.x + 1.0, low.x - 1.0))
    }

    /// The mark at 0,0,0 (PLAN M2): the ends of two lines on the ground, along x and along y, in clip space. It is as
    /// large at every zoom. Before or behind all of the solids it stays at the edge of their depth, so it is not cut.
    pub fn cross(&self, parts: &Parts) -> [[f32; 3]; 4] {
        let (Axes { right, up, eye }, (near, far)) = (self.axes(), self.depth(parts));
        [DVec3::NEG_X, DVec3::X, DVec3::NEG_Y, DVec3::Y].map(|way| {
            let off = way * (CROSS / self.px_per_mm) - self.middle;
            let across = [right.dot(off) / self.size[0], up.dot(off) / self.size[1]].map(|n| 2.0 * n * self.px_per_mm);
            let deep = (2.0 * (eye.dot(off) - near) / (far - near) - 1.0).clamp(-1.0, 1.0);
            [across[0] as f32, across[1] as f32, deep as f32]
        })
    }

    /// Whether the eye stands above the ground, where the shade on it is seen.
    pub fn from_above(&self) -> bool {
        self.tilt > 0.0
    }

    /// The nearest face under a point of the screen.
    pub fn pick(&self, parts: &Parts, at: [f64; 2]) -> Option<Pick> {
        let (axes, through) = (self.axes(), self.through(at));
        let mut best: Option<(f64, Pick)> = None;
        for (id, placed) in parts.iter().filter_map(|(id, made)| Some((id, made.as_ref().ok()?))) {
            for (n, place) in placed.places.iter().enumerate() {
                let own = place.basis().transpose();
                let line = Line { from: own * (through - place.origin()), eye: own * axes.eye };
                let Some((height, face)) = line.meets(&placed.shape) else { continue };
                if best.as_ref().is_none_or(|(most, _)| height > *most) {
                    let at = through + axes.eye * height;
                    best = Some((height, Pick { part: id.clone(), place: n, face, at }));
                }
            }
        }
        best.map(|(_, pick)| pick)
    }
}

/// The line of sight through a solid, in the solid's own coordinates.
struct Line {
    from: DVec3,
    eye: DVec3,
}

impl Line {
    /// How far towards the eye the solid's nearest face lies, and which it is.
    fn meets(&self, shape: &Shape) -> Option<(f64, usize)> {
        let mesh = &shape.mesh;
        let point = |i: u32| DVec3::from(mesh.positions[i as usize].map(f64::from)) - self.from;
        let height = |t: &[u32; 3]| {
            let [a, b, c] = t.map(point);
            // Twice the triangle's area as seen, by the corner across from each side; a face looking away is behind.
            let whole = (b - a).cross(c - a).dot(self.eye);
            let share = [b.cross(c), c.cross(a), a.cross(b)].map(|side| side.dot(self.eye));
            let inside = whole > 0.0 && share.iter().all(|s| *s >= 0.0);
            inside.then(|| (a * share[0] + b * share[1] + c * share[2]).dot(self.eye) / whole)
        };
        let met = mesh.triangles.iter().enumerate().filter_map(|(i, t)| Some((height(t)?, i)));
        let (height, triangle) = met.reduce(|a, b| if b.0 > a.0 { b } else { a })?;
        Some((height, mesh.face_starts.partition_point(|&start| start as usize <= triangle).checked_sub(1)?))
    }
}

/// The least and greatest of each coordinate over the corners of every placed solid's box, as `of` gives them.
fn extent(parts: &Parts, of: impl Fn(DVec3) -> DVec3) -> Option<[DVec3; 2]> {
    let placed = parts.iter().filter_map(|(_, made)| made.as_ref().ok());
    let corners = placed.flat_map(|p| {
        let (min, max) = (p.shape.measures.min, p.shape.measures.max);
        let corner =
            move |i: usize| DVec3::from_array(std::array::from_fn(|k| if i >> k & 1 == 0 { min[k] } else { max[k] }));
        p.places.iter().flat_map(move |place| (0..8).map(move |i| place.transform_point(corner(i))))
    });
    corners.map(of).map(|p| [p, p]).reduce(|[a, b], [c, d]| [a.min(c), b.max(d)])
}
