//! Where the solids are seen from, and which face lies under a point of the screen. The page paints with the
//! matrices this gives and sends the pointer here; it works out nothing itself.
//!
//! A view is parallel, as a drawn axonometric is, or in perspective. In a parallel one a length on the screen is one
//! length in the model wherever it lies, so a zoom is px per mm as on a sheet. In perspective the eye stands at a
//! distance from the middle, and px per mm holds at the middle: a point shows that much smaller as it is farther off
//! ([`View::off`], 1 at the middle and 0 at the eye). A parallel view is the case where every point is 1 off, so one
//! set of formulas serves both. World z is up on the screen. All of it is reckoned in f64 from the middle of the view,
//! and only what the painter takes is f32, so a model far from the origin does not tremble.
//!
//! The picture lies in a plane through the middle. It stands square to the way of the look, or upright in perspective,
//! so that upright lines stay upright: then the eye stands higher or lower than the picture's middle and looks at it aslant, as
//! with a shifted lens. Along the picture's `up` a point shows by its height and by how far it lies before the picture
//! ([`Axes::rise`]), and it is as far off as it lies before the picture ([`Axes::front`]).

mod cut;
mod light;

pub use light::spot;

use self::light::leans;
use ludwig_book::eye::{LENS, LENSES, STEEPEST, Stand};
use ludwig_book::frame::Frame;
use ludwig_book::model::{PartId, PlaceId};
use ludwig_book::{Point3, Vec3};
use ludwig_geometry::DVec3;
use ludwig_geometry::placement::Placement;
use ludwig_math::angle::direction;

use crate::region::Refusal;
use crate::solids::{Placed, Shape, Stood};
use crate::trip::Trip;

/// Px per mm, from a town to a hair.
const SCALES: [f64; 2] = [1e-5, 1e4];
/// How much of the screen the model fills when it is fitted.
const FILL: f64 = 0.86;
/// Half the width of the mark at the origin, px.
const CROSS: f64 = 16.0;
/// Degrees the view turns for each px dragged: half round for a drag across most of a window.
const TURN: f64 = 0.25;
/// The height of a standing person's eye over the ground, mm.
pub const EYE_LEVEL: f64 = 1600.0;
/// A lens is told before a picture so high, mm: the eye stands as many times the height of what it sees off as the lens is longer.
const FILM: f64 = 24.0;
/// In perspective nothing nearer the eye than this share of its way to the middle is painted or picked.
const NEAR: f64 = 0.01;
/// What a mm of height counts in the depth of a shade on the ground.
const UP: f64 = 1e-6;

/// On a walk, how far before the eye the middle of the view is, mm.
const AHEAD: f64 = 3000.0;

pub(crate) type Parts = [(PartId, Result<Placed, Refusal>)];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// The point of the model in the middle of the screen.
    middle: DVec3,
    /// Degrees the eye stands round the upright axis from +x, and above the ground.
    turn: f64,
    tilt: f64,
    /// At the middle.
    px_per_mm: f64,
    /// Width and height in px.
    size: [f64; 2],
    perspective: bool,
    /// Mm, before a picture [`FILM`] high.
    lens: f64,
    /// How much of the look's tilt the picture's plane leans, in perspective: all of it, or none and upright lines stay upright.
    /// Between them it is only on its way.
    lean: f64,
    /// How wide the picture is to how high; else it fills the screen.
    format: Option<[f64; 2]>,
    /// The section that cuts it open.
    cut: Option<cut::Plane>,
}

/// A place to look from, one tap each (V125).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    /// Straight down, as a plan is drawn: x to the right, y up.
    Top,
    /// Along y, x to the right.
    Front,
    /// From the right, y to the right.
    Side,
    /// From the front left and above, parallel: lengths along each axis compare.
    Axonometric,
    /// From the same side, as a camera there sees it: how the page opens 3D.
    Perspective,
    /// Level, at a standing person's height, in perspective.
    EyeLevel,
}

impl From {
    pub const ALL: [Self; 6] =
        [Self::Top, Self::Front, Self::Side, Self::Axonometric, Self::Perspective, Self::EyeLevel];

    /// Degrees round the upright axis and above the ground, as [`View`] has them.
    const fn way(self) -> (f64, f64) {
        match self {
            Self::Top => (-90.0, 90.0),
            Self::Front => (-90.0, 0.0),
            Self::Side => (0.0, 0.0),
            Self::Axonometric | Self::Perspective => (-120.0, 30.0),
            Self::EyeLevel => (-120.0, 0.0),
        }
    }
}

/// The picture's right and up and the way before it, and the way from its middle to the eye, as unit vectors of the model.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Axes {
    right: DVec3,
    up: DVec3,
    front: DVec3,
    eye: DVec3,
    /// By how much a point shows higher for its place off the middle: `up`, less what the eye's own height takes for each mm that it
    /// lies before the picture.
    rise: DVec3,
    /// The way to the eye, as long as brings it 1 mm before the picture.
    out: DVec3,
}

impl Axes {
    /// Where a point lies off the middle, as the picture has it: to the right, up, and before it.
    fn of(&self, d: DVec3) -> DVec3 {
        DVec3::new(self.right.dot(d), self.rise.dot(d), self.front.dot(d))
    }

    /// The point that lies so, off the middle.
    fn at(&self, d: DVec3) -> DVec3 {
        self.right * d.x + self.up * d.y + self.out * d.z
    }
}

/// What the painter needs for one occurrence of a part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// From the part's own coordinates to clip space, by columns.
    pub clip: [f32; 16],
    /// The way to the eye in the part's own coordinates: a face looks at us by its normal's share of it. In perspective
    /// it is the way from the middle, so a plane has one tone all over, as in a parallel view.
    pub eye: [f32; 3],
    /// As `clip`, for the point of the ground (height 0) that each point's shade falls on: straight under it, or along the light. Its depth
    /// is then the point's height, [`UP`] for each mm: what is below the ground throws no shadow on it.
    pub foot: [f32; 16],
}

/// The face of a solid under a point of the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Pick {
    pub part: PartId,
    pub place: PlaceId,
    /// In the mesh's order: [`Shape::faces`] has its name.
    pub face: usize,
    /// Where on it, in the model.
    pub at: DVec3,
    /// The way out of the solid there, one long; on a cut, the way to the eye.
    pub out: DVec3,
}

/// The points of the model under one point of the screen: from `through`, towards the eye.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    pub through: DVec3,
    /// The way to the eye, one long.
    pub eye: DVec3,
    /// How far from `through` the eye stands, mm; in a parallel view it is nowhere.
    pub away: Option<f64>,
    /// How much of the model a px shows at `through`, mm. Nearer the eye it is less, by the way that is left.
    pub mm_per_px: f64,
}

impl View {
    /// From the front left and above, on a screen of this many px.
    pub fn new(width: f64, height: f64) -> Self {
        let (turn, tilt) = From::Axonometric.way();
        let mut view = Self {
            middle: DVec3::ZERO,
            turn,
            tilt,
            px_per_mm: 0.1,
            size: [1.0, 1.0],
            perspective: false,
            lens: LENS,
            lean: 1.0,
            format: None,
            cut: None,
        };
        view.resize(width, height);
        view
    }

    /// Keeps what is in the middle there, and in perspective the eye; a picture of its own format shows the same. A size that is
    /// none is left alone.
    pub fn resize(&mut self, width: f64, height: f64) {
        if [width, height].iter().all(|n| n.is_finite() && *n >= 1.0) {
            let was = self.picture()[1];
            self.size = [width, height];
            if self.perspective || self.format.is_some() {
                self.px_per_mm *= self.picture()[1] / was;
            }
        }
    }

    /// How wide and how high the picture is, px: it lies in the middle of the screen and fills it one way.
    pub fn picture(&self) -> [f64; 2] {
        let [width, height] = self.size;
        let Some([wide, high]) = self.format else { return self.size };
        let tall = height.min(width * high / wide);
        [tall * wide / high, tall]
    }

    /// Looks through another lens, the eye staying where it is. A parallel view has none: from then on it is in perspective, and
    /// as much is seen at its middle.
    pub fn look_with(&mut self, lens: f64) {
        if !(LENSES[0]..=LENSES[1]).contains(&lens) {
            return;
        }
        if self.perspective {
            self.scaled(lens / self.lens);
        }
        (self.perspective, self.lens) = (true, lens);
        self.stand_up(self.lean < 0.5);
    }

    /// Keeps upright lines upright in perspective, or no longer. The eye stays and looks at the same point, but for one that looks
    /// steeper than that can be: it comes down or up as far as it must.
    pub fn stand_up(&mut self, upright: bool) {
        let was = self.axes().front.dot(self.axes().eye);
        self.lean = if upright { 0.0 } else { 1.0 };
        let steep = self.tilt.abs() - self.steepest();
        if steep > 0.0 {
            self.lean = 1.0;
            self.turned_about(self.middle, 0.0, -steep.copysign(self.tilt));
            self.lean = 0.0;
        }
        let axes = self.axes();
        if self.perspective {
            self.scaled(was / axes.front.dot(axes.eye));
        }
    }

    /// Gives the picture a format, or the whole screen again; as much is seen from its top to its bottom.
    pub fn crop(&mut self, format: Option<[f64; 2]>) {
        let was = self.picture()[1];
        self.format = format;
        self.scaled(self.picture()[1] / was);
    }

    fn scaled(&mut self, by: f64) {
        self.px_per_mm = (self.px_per_mm * by).clamp(SCALES[0], SCALES[1]);
    }

    /// How far up and down it can look, degrees.
    fn steepest(&self) -> f64 {
        if self.perspective && self.lean < 1.0 { STEEPEST } else { 90.0 }
    }

    pub(crate) fn size(&self) -> [f64; 2] {
        self.size
    }

    /// For a view on its way from one that leans to one that doesn't ([`View::lean`]).
    pub(crate) fn leant(&mut self, lean: f64) {
        self.lean = lean;
    }

    pub fn px_per_mm(&self) -> f64 {
        self.px_per_mm
    }

    fn axes(&self) -> Axes {
        let way = |deg| direction(deg).map_or((1.0, 0.0), |d| (d.x(), d.y()));
        let leans = if self.perspective { self.lean * self.tilt } else { self.tilt };
        let ((ca, sa), (ce, se), (cp, sp)) = (way(self.turn), way(self.tilt), way(leans));
        let (up, front) = (DVec3::new(-sp * ca, -sp * sa, cp), DVec3::new(cp * ca, cp * sa, sp));
        // The eye stands this much above the picture's middle for each mm that it stands before it.
        let slope = if leans == self.tilt { 0.0 } else { (se * cp - ce * sp) / (ce * cp + se * sp) };
        Axes {
            right: DVec3::new(-sa, ca, 0.0),
            up,
            front,
            eye: DVec3::new(ce * ca, ce * sa, se),
            rise: up - front * slope,
            out: front + up * slope,
        }
    }

    /// How far the eye in perspective stands before the picture, mm; `None` in a parallel view, where it is nowhere.
    fn away(&self) -> Option<f64> {
        self.perspective.then(|| self.picture()[1] * self.lens / FILM / self.px_per_mm)
    }

    /// Where it stands.
    fn eye(&self) -> Option<DVec3> {
        self.away().map(|away| self.middle + self.axes().out * away)
    }

    /// How far off a point lies that is this much nearer the eye than the picture: 1 there, 0 at the eye.
    fn off(&self, nearer: f64) -> f64 {
        self.away().map_or(1.0, |away| 1.0 - nearer / away)
    }

    /// Looks at all of the solids from a place, each time alike: through the usual lens, the picture as wide as the screen.
    pub fn stand(&mut self, at: From, parts: &Parts) {
        (self.turn, self.tilt) = at.way();
        (self.lens, self.lean, self.format) = (LENS, 1.0, None);
        self.perspective = matches!(at, From::Perspective | From::EyeLevel);
        self.fit(parts);
    }

    /// What to keep of it, to be looked from again on any screen.
    pub fn kept(&self) -> Stand {
        let m = self.middle;
        Stand {
            middle: Point3::new(m.x, m.y, m.z),
            turn: self.turn,
            tilt: self.tilt,
            height: self.picture()[1] / self.px_per_mm,
            perspective: self.perspective,
            lens: self.lens,
            upright: self.lean < 0.5,
            format: self.format,
        }
    }

    /// Looks from where a kept view did: as much is seen from the picture's top to its bottom.
    pub fn look_from(&mut self, at: &Stand) {
        self.middle = DVec3::new(at.middle.x, at.middle.y, at.middle.z);
        (self.turn, self.tilt, self.perspective) = (at.turn, at.tilt, at.perspective);
        (self.lens, self.lean, self.format) = (at.lens, if at.upright { 0.0 } else { 1.0 }, at.format);
        self.px_per_mm = (self.picture()[1] / at.height).clamp(SCALES[0], SCALES[1]);
    }

    /// Where the eye of a kept view stands; a parallel one has none.
    pub(crate) fn stood(at: &Stand) -> Option<DVec3> {
        let mut view = Self::new(1.0, 1.0);
        view.look_from(at);
        // The scale of a screen has bounds, and an eye has none.
        view.px_per_mm = view.picture()[1] / at.height;
        view.eye()
    }

    /// Stands with its eye there, turned and tilted so, on a walk that looks as `look` does. The point it would turn about is
    /// [`AHEAD`] of it, so it walks close by things and still sees them.
    pub(crate) fn walks(&mut self, eye: DVec3, [turn, tilt]: [f64; 2], look: &Stand) {
        let most = if look.upright { STEEPEST } else { 90.0 };
        let (turn, tilt) = (turn.rem_euclid(360.0), tilt.clamp(-most, most));
        self.look_from(&Stand { turn, tilt, height: AHEAD * FILM / look.lens, perspective: true, ..*look });
        if let Some(away) = self.away() {
            self.middle = eye - self.axes().out * away;
        }
    }

    /// Where it looks from, as a sheet over it has it, and how many units of the sheet half the height of the screen is.
    pub fn frame(&self) -> (Frame, f64) {
        let Axes { right, up, front, rise, .. } = self.axes();
        let (at, vec) = (|p: DVec3| Point3::new(p.x, p.y, p.z), |v: DVec3| Vec3::new(v.x, v.y, v.z));
        match self.eye() {
            Some(eye) => {
                // Straight before the eye is as far over the middle as it stands itself, and the sheet lies round the middle.
                let (half_height, shift) = (0.5 * FILM / self.lens, 2.0 * self.lens / FILM * rise.dot(front));
                let half = self.size[1] / self.picture()[1];
                (Frame::Camera { eye: at(eye), forward: vec(-front), up: vec(up), half_height, shift }, half)
            }
            None => {
                let half = 0.5 * self.size[1] / self.px_per_mm;
                (Frame::Plane { origin: at(self.middle), u: vec(right), v: vec(up) }, half)
            }
        }
    }

    /// Looks from where a sheet over the model does, `half` its units from the middle up. Not through a lens that no camera has,
    /// nor with the model leaning: the answer says whether it does.
    pub fn look_through(&mut self, frame: &Frame, half: f64, parts: &Parts) -> bool {
        let vec = |v: Vec3| DVec3::new(v.x, v.y, v.z);
        let at = |p: Point3| DVec3::new(p.x, p.y, p.z);
        let (from, front, up, slope, away) = match *frame {
            Frame::Plane { origin, u, v } => (at(origin), vec(u).cross(vec(v)), vec(v), 0.0, None),
            Frame::Camera { eye, forward, up, half_height, shift } => {
                let lens = 0.5 * FILM / (half * half_height) * self.size[1] / self.picture()[1];
                if !(LENSES[0] * 0.999..=LENSES[1] * 1.001).contains(&lens) {
                    return false;
                }
                self.lens = lens;
                // Any middle on the way gives the same picture: the one beside the middle of the solids has them in reach.
                let way = vec(forward);
                let [least, most] = extent(parts, |p| DVec3::splat(way.dot(p))).unwrap_or_default();
                let away = (0.5 * (least.x + most.x) - way.dot(at(eye))).max(1.0);
                (at(eye), -way, vec(up), -shift * half_height, Some(away))
            }
        };
        let level = front.x.hypot(front.y);
        // Straight above or below, the way round is where up points.
        let round = if level > 1e-9 { front } else { up * -front.z.signum() };
        let leans = front.z.atan2(level).to_degrees();
        (self.turn, self.tilt) = (round.y.atan2(round.x).to_degrees(), leans + slope.atan().to_degrees());
        // Level, both ways of standing give one picture: it stays as it was.
        if self.tilt.abs() > 1e-9 {
            self.lean = if slope == 0.0 { 1.0 } else { leans / self.tilt };
        }
        self.perspective = away.is_some();
        self.middle = from - self.axes().out * away.unwrap_or(0.0);
        let scale = away.map_or(self.size[1] * 0.5 / half, |away| self.picture()[1] * self.lens / FILM / away);
        self.px_per_mm = scale.clamp(SCALES[0], SCALES[1]);
        self.axes().up.dot(up) > 1.0 - 1e-6
    }

    /// Turns the model under the pointer: across round the upright axis, up and down from below to straight above. It turns
    /// about the middle of what is seen, so that stays where it is.
    pub fn orbit(&mut self, dx: f64, dy: f64, parts: &Parts) {
        self.turned(dx * TURN, dy * TURN, parts);
    }

    /// The same by degrees: the model to the right, the eye up.
    pub fn turned(&mut self, right: f64, up: f64, parts: &Parts) {
        if !(right.is_finite() && up.is_finite()) {
            return;
        }
        self.turned_about(self.pivot(parts), right, up);
    }

    /// The same about a point, which stays where it is on the screen.
    pub(crate) fn turned_about(&mut self, about: DVec3, right: f64, up: f64) {
        let was = self.axes();
        self.turn = (self.turn - right).rem_euclid(360.0);
        self.tilt = (self.tilt + up).clamp(-self.steepest(), self.steepest());
        self.middle = about + self.axes().at(was.of(self.middle - about));
    }

    /// What the model turns about: the middle of the solids while all of them are in sight, else the face in the middle of the
    /// screen, and where none is there the middle of the view.
    fn pivot(&self, parts: &Parts) -> DVec3 {
        let Some([low, high]) = extent(parts, |p| p) else { return self.middle };
        let seen = extent(parts, |p| {
            let [x, y] = self.screen(p);
            DVec3::new(x, y, self.how_far(p))
        });
        let [width, height] = self.size;
        let whole = |[a, b]: [DVec3; 2]| a.z > NEAR && a.x >= 0.0 && a.y >= 0.0 && b.x <= width && b.y <= height;
        if seen.is_some_and(whole) {
            return (low + high) / 2.0;
        }
        self.pick(parts, [width / 2.0, height / 2.0]).map_or(self.middle, |on| on.at)
    }

    /// The way round the solids, or round one of them: about the middle of its box, which stays where it is. None where there is
    /// nothing to go round.
    pub fn round(&self, parts: &Parts, right: f64) -> Option<Trip> {
        self.about(&stand(parts).collect::<Vec<_>>(), right)
    }

    /// The same about the middle of these boxes.
    pub fn about(&self, boxes: &[Corners], right: f64) -> Option<Trip> {
        let [low, high] = spread(boxes.iter().copied(), |p| p)?;
        right.is_finite().then(|| Trip::Round { from: self.kept(), about: (low + high) / 2.0, right })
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

    /// Shows all of the solids, in the middle. With none, the view stays. An eye that looks level in perspective stands
    /// at a person's height, and as far back as it takes.
    pub fn fit(&mut self, parts: &Parts) {
        self.come_near(&self.stands_in(parts));
    }

    /// The same of these boxes alone.
    pub fn come_near(&mut self, boxes: &[Corners]) {
        let (axes, boxes) = (self.axes(), boxes.iter().copied());
        let Some([low, high]) = spread(boxes.clone(), |p| axes.of(p)) else { return };
        let (mut middle, across) = ((low + high) / 2.0, high - low);
        let [width, height] = self.picture();
        if self.perspective {
            if self.tilt == 0.0 && self.cut.is_none() {
                middle.y = EYE_LEVEL;
            }
            // How far back each corner alone would have the eye stand, to lie within the screen.
            let reach = self.lens / FILM;
            let [wide, tall] = [width / height, 1.0].map(|n| 2.0 * reach / (n * FILL));
            let back = spread(boxes, |p| {
                let d = axes.of(p) - middle;
                DVec3::splat(d.z + (d.x.abs() * wide).max(d.y.abs() * tall))
            });
            let away = back.map_or(1.0, |[_, most]| most.x.max(1.0));
            self.middle = axes.at(middle);
            self.px_per_mm = (height * reach / away).clamp(SCALES[0], SCALES[1]);
            return;
        }
        self.middle = axes.at(middle);
        // A solid seen end on has no width to fit.
        let scale = (width / across.x.max(1e-9)).min(height / across.y.max(1e-9)) * FILL;
        self.px_per_mm = scale.clamp(SCALES[0], SCALES[1]);
    }

    /// The point of the model at `at` on the screen, on the plane through the middle.
    fn through(&self, [x, y]: [f64; 2]) -> DVec3 {
        let Axes { right, up, .. } = self.axes();
        self.middle + (right * (x - self.size[0] / 2.0) - up * (y - self.size[1] / 2.0)) / self.px_per_mm
    }

    /// Where a point of the model shows on the screen.
    pub fn screen(&self, p: DVec3) -> [f64; 2] {
        let d = self.axes().of(p - self.middle);
        let scale = self.px_per_mm / self.off(d.z);
        [self.size[0] / 2.0 + d.x * scale, self.size[1] / 2.0 - d.y * scale]
    }

    /// How far off a point lies: 1 at the middle, 0 at the eye, less behind it. In a parallel view all are 1 off.
    pub(crate) fn how_far(&self, p: DVec3) -> f64 {
        self.off(self.axes().front.dot(p - self.middle))
    }

    /// Whether a point is one the view shows: in perspective, before the eye, and not cut away.
    pub(crate) fn in_front(&self, p: DVec3) -> bool {
        self.how_far(p) > NEAR && self.left(p)
    }

    /// Whether a solid that stands there may show within `px` of a point of the screen: by its box.
    pub(crate) fn near(&self, shape: &Shape, stands: &Placement, at: [f64; 2], px: f64) -> bool {
        let corners = boxed(shape).map(|c| stands.transform_point(c));
        if !corners.iter().all(|c| self.in_front(*c)) {
            return true;
        }
        let shown = corners.map(|c| self.screen(c));
        (0..2).all(|k| shown.iter().any(|s| s[k] >= at[k] - px) && shown.iter().any(|s| s[k] <= at[k] + px))
    }

    /// The points of the model that show at `at`.
    pub fn sight(&self, at: [f64; 2]) -> Sight {
        let (eye, through) = (self.axes().eye, self.through(at));
        let to = self.eye().map(|eye| eye - through);
        let mm_per_px = self.px_per_mm.recip();
        Sight { through, eye: to.map_or(eye, DVec3::normalize), away: to.map(DVec3::length), mm_per_px }
    }

    /// For each part, in order, what to paint each of its places with; none for a part with no solid.
    pub fn looks(&self, parts: &Parts) -> Vec<Vec<Look>> {
        self.looks_in(parts, None)
    }

    /// The same where light comes from that way ([`View::light`]), and shades fall along it.
    pub fn looks_in(&self, parts: &Parts, light: Option<DVec3>) -> Vec<Vec<Look>> {
        let (eye, rows) = (self.axes().eye, self.rows(parts));
        let [east, north] = light.map_or([0.0; 2], leans);
        let look = |place: &Placement| {
            let basis = place.basis();
            let at = place.origin();
            let row = |axis: DVec3, k: f64, off: f64| {
                let own = basis.transpose() * axis * k;
                [own.x, own.y, own.z, off]
            };
            let clip = rows.map(|(axis, k, add)| row(axis, k, axis.dot(at - self.middle) * k + add));
            // A height counts by how far its shade falls aside.
            let fallen = DVec3::new(at.x - at.z * east, at.y - at.z * north, 0.0) - self.middle;
            let mut foot = rows.map(|(axis, k, add)| {
                let on = DVec3::new(axis.x, axis.y, -axis.x * east - axis.y * north);
                row(on, k, axis.dot(fallen) * k + add)
            });
            if light.is_some() {
                foot[2] = row(DVec3::Z, UP, at.z * UP);
            }
            let eye = basis.transpose() * eye;
            Look { clip: by_columns(clip), eye: [eye.x as f32, eye.y as f32, eye.z as f32], foot: by_columns(foot) }
        };
        let of = |placed: &Placed| placed.places.iter().map(|s| look(&s.at)).collect();
        parts.iter().map(|(_, made)| made.as_ref().map(of).unwrap_or_default()).collect()
    }

    /// Each number of a point in clip space from where it lies off the middle: along an axis, so many times, and so much more.
    fn rows(&self, parts: &Parts) -> [(DVec3, f64, f64); 4] {
        let (Axes { right, rise, front, .. }, (deep, least)) = (self.axes(), self.deep(parts));
        // What a point's share of the way to the eye takes from how far off it is.
        let nearer = self.away().map_or(0.0, |away| -1.0 / away);
        let [across, high] = self.size.map(|px| 2.0 * self.px_per_mm / px);
        let depth = self.depth_behind(parts).unwrap_or((front, deep, least));
        [(right, across, 0.0), (rise, high, 0.0), depth, (front, nearer, 1.0)]
    }

    /// The matrix from the model to clip space, by columns, for what is drawn in it beside the solids. It may lie before or
    /// behind all of them: its depth is then past the ends.
    pub fn model(&self, parts: &Parts) -> [f32; 16] {
        by_columns(self.rows(parts).map(|(axis, k, add)| {
            let own = axis * k;
            [own.x, own.y, own.z, add - own.dot(self.middle)]
        }))
    }

    /// The depth of a point on the screen, before it is divided by how far off it is: so much for each mm nearer the eye
    /// than the middle, and so much at the middle. It runs from −1 at the solids' nearest corner to 1 at the farthest,
    /// both a little inside. In perspective it begins no nearer the eye than [`NEAR`].
    fn deep(&self, parts: &Parts) -> (f64, f64) {
        let [near, far] = self.ends(parts);
        let deep = (self.off(far) + self.off(near)) / (far - near);
        (deep, -self.off(near) - deep * near)
    }

    /// How much nearer the eye than the middle the depth begins and ends.
    fn ends(&self, parts: &Parts) -> [f64; 2] {
        let front = self.axes().front;
        let depth = extent(parts, |p| DVec3::splat(front.dot(p - self.middle)));
        let (near, far) = depth.map_or((1.0, -1.0), |[low, high]| (high.x + 1.0, low.x - 1.0));
        let near = self.away().map_or(near, |away| near.min(away * (1.0 - NEAR)));
        [near, far.min(near - 1.0)]
    }

    /// The mark at 0,0,0 (M2): the ends of two lines on the ground, along x and along y, in clip space. It is as
    /// large at every zoom. Before or behind all of the solids it stays at the edge of their depth, so it is not cut.
    /// Behind an eye in perspective, or cut away, it lies off the screen.
    pub fn cross(&self, parts: &Parts) -> [[f32; 3]; 4] {
        let (axes, (lane, by, least)) = (self.axes(), self.rows(parts)[2]);
        let origin = self.how_far(DVec3::ZERO);
        if !self.in_front(DVec3::ZERO) {
            return [[2.0; 3]; 4];
        }
        [DVec3::NEG_X, DVec3::X, DVec3::NEG_Y, DVec3::Y].map(|way| {
            let end = way * (CROSS * origin / self.px_per_mm) - self.middle;
            let at = axes.of(end);
            let scale = 2.0 * self.px_per_mm / self.off(at.z);
            let across = [at.x / self.size[0], at.y / self.size[1]].map(|n| n * scale);
            let depth = ((lane.dot(end) * by + least) / self.off(at.z)).clamp(-1.0, 1.0);
            [across[0] as f32, across[1] as f32, depth as f32]
        })
    }

    /// Whether the eye stands above the ground, where the shade on it is seen.
    pub fn from_above(&self) -> bool {
        self.eye().map_or(self.tilt > 0.0, |eye| eye.z > 0.0)
    }

    /// The nearest face under a point of the screen.
    pub fn pick(&self, parts: &Parts, at: [f64; 2]) -> Option<Pick> {
        let Sight { through, eye, away, .. } = self.sight(at);
        // How far a face on the way to the eye may lie.
        let reach = away.map_or(f64::INFINITY, |away| away * (1.0 - NEAR));
        // A solid that the cut goes through there is met on the cut.
        let cut = self.until(through, eye);
        let reach = cut.map_or(reach, |cut| cut.min(reach));
        let mut best: Option<(f64, Pick)> = None;
        for (id, placed) in parts.iter().filter_map(|(id, made)| Some((id, made.as_ref().ok()?))) {
            for Stood { id: place, at: stands, .. } in placed.taken() {
                let own = stands.basis().transpose();
                let line = Line { from: own * (through - stands.origin()), eye: own * eye, reach, open: cut.is_some() };
                let Some((height, face, out)) = line.meets(&placed.shape) else { continue };
                if best.as_ref().is_none_or(|(most, _)| height > *most) {
                    let (at, out) = (through + eye * height, stands.basis() * out);
                    best = Some((height, Pick { part: id.clone(), place: *place, face, at, out }));
                }
            }
        }
        best.map(|(_, pick)| pick)
    }
}

/// The line of sight through a solid, in the solid's own coordinates.
struct Line {
    from: DVec3,
    /// The way to the eye, and how far along it a face is still seen.
    eye: DVec3,
    reach: f64,
    /// Whether that is a cut, where the inside of a solid is met too.
    open: bool,
}

impl Line {
    /// How far towards the eye the solid's nearest face lies, which it is, and the way out of the solid there.
    fn meets(&self, shape: &Shape) -> Option<(f64, usize, DVec3)> {
        let mesh = &shape.mesh;
        let point = |i: u32| DVec3::from(mesh.positions[i as usize].map(f64::from)) - self.from;
        let height = |t: &[u32; 3]| {
            let [a, b, c] = t.map(point);
            // Twice the triangle's area as seen, by the corner across from each side; a face looking away is behind, or the solid is cut
            // before it.
            let whole = (b - a).cross(c - a).dot(self.eye);
            let share = [b.cross(c), c.cross(a), a.cross(b)].map(|side| side.dot(self.eye));
            let inside = (whole > 0.0 || self.open && whole < 0.0) && share.iter().all(|s| *s * whole.signum() >= 0.0);
            inside.then(|| ((a * share[0] + b * share[1] + c * share[2]).dot(self.eye) / whole, whole < 0.0))
        };
        let seen = |t| height(t).filter(|(h, _)| *h < self.reach);
        let met = mesh.triangles.iter().enumerate().filter_map(|(i, t)| Some((seen(t)?, i)));
        let ((height, away), triangle) = met.reduce(|a, b| if b.0.0 > a.0.0 { b } else { a })?;
        let height = if away { self.reach } else { height };
        let [a, b, c] = mesh.triangles[triangle].map(point);
        let out = if away { self.eye } else { (b - a).cross(c - a).normalize_or(self.eye) };
        Some((height, mesh.face_starts.partition_point(|&start| start as usize <= triangle).checked_sub(1)?, out))
    }
}

/// The corners of a box.
pub type Corners = [DVec3; 8];

/// Those of a box from its lowest to its highest.
pub fn corners([min, max]: [[f64; 3]; 2]) -> Corners {
    std::array::from_fn(|i| DVec3::from_array(std::array::from_fn(|k| if i >> k & 1 == 0 { min[k] } else { max[k] })))
}

/// Those of a solid's box where it stands.
pub fn stands(placed: &Placed, at: &Stood) -> Corners {
    boxed(&placed.shape).map(|c| at.at.transform_point(c))
}

/// Those of a solid's box, in its own coordinates.
pub(crate) fn boxed(shape: &Shape) -> Corners {
    corners([shape.measures.min, shape.measures.max])
}

/// Those of every solid in sight.
fn stand(parts: &Parts) -> impl Iterator<Item = Corners> {
    let placed = parts.iter().filter_map(|(_, made)| made.as_ref().ok());
    placed.flat_map(|p| p.seen().map(|s| stands(p, s)))
}

/// The least and greatest of each coordinate over the corners of every placed solid's box, as `of` gives them.
fn extent(parts: &Parts, of: impl Fn(DVec3) -> DVec3) -> Option<[DVec3; 2]> {
    spread(stand(parts), of)
}

/// The same over these boxes.
fn spread(boxes: impl Iterator<Item = Corners>, of: impl Fn(DVec3) -> DVec3) -> Option<[DVec3; 2]> {
    boxes.flatten().map(of).map(|p| [p, p]).reduce(|[a, b], [c, d]| [a.min(c), b.max(d)])
}

fn by_columns(rows: [[f64; 4]; 4]) -> [f32; 16] {
    std::array::from_fn(|i| rows[i % 4][i / 4] as f32)
}
