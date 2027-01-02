//! Where a view's light comes from, and the solids as the light sees them: what it does not see is in shadow.

use super::{From, Parts, View, by_columns, extent, stand};
use ludwig_book::section::Side;
use ludwig_book::shine::{Kind, Shine};
use ludwig_geometry::DVec3;
use ludwig_math::angle::direction;

/// The least that a light's way rises for a shadow to end on the ground: a little less than the lowest sun.
const LEAST: f64 = 0.017;
/// Room round what the light sees, as a share of it.
const ROOM: f64 = 1.01;
/// Texels each way of the coarsest map of what a light sees: the sky's, a quarter of the sun's (`SKY` and `SEES` in `apps/pad/brush3d.js`).
const TEXELS: f64 = 1024.0;
/// Times that the map is halved for a view from nearby, at most.
const HALVED: i32 = 12;

/// So many times as far as a solid is high its shade from the sky is followed on the ground: farther out it is too thin to see.
const REACH: f64 = 2.0;

/// The way to soft light, where it has one: from straight above.
pub const ABOVE: DVec3 = DVec3::Z;

/// Degrees from one pair of spots of the sky to the next round the upright axis: a turn that never comes back to the same place.
const ROUND: f64 = 68.753_882_025_018_93;

/// The way to spot `k` of `of` on a ball round everything, spread evenly from straight above to straight below: a face that sees all of those before
/// it is in the open. Which of them it does not see is its shade. Two that follow each other stand opposite, so a wall takes half of them.
pub fn spot(k: u32, of: u32) -> DVec3 {
    let height = 1.0 - f64::from(2 * k + 1) / f64::from(of);
    let deg = f64::from(k / 2) * ROUND + f64::from(k % 2) * 180.0;
    let turn = direction(deg).map_or((1.0, 0.0), |d| (d.x(), d.y()));
    let flat = (1.0 - height * height).max(0.0).sqrt();
    DVec3::new(flat * turn.0, flat * turn.1, height)
}

/// Two ways across the light, and square to each other. Any will do; the first goes along the ground, as an upright edge then falls along the other.
fn sides(light: DVec3) -> [DVec3; 2] {
    let across = if light.x.hypot(light.y) < 1e-9 { DVec3::X } else { DVec3::new(-light.y, light.x, 0.0).normalize() };
    [across, light.cross(across)]
}

/// The least and greatest of each coordinate of these corners as a light has them; of none, a box of 2 mm.
fn reach(corners: &[DVec3], lit: impl Fn(DVec3) -> DVec3) -> [DVec3; 2] {
    let all = corners.iter().map(|p| lit(*p)).map(|p| [p, p]);
    all.reduce(|[a, b], [c, d]| [a.min(c), b.max(d)]).unwrap_or([DVec3::NEG_ONE, DVec3::ONE])
}

/// How far aside the shade of a point falls on the ground for each mm of its height: against the way to the light, east and north.
pub(super) fn leans(light: DVec3) -> [f64; 2] {
    [light.x / light.z, light.y / light.z]
}

impl View {
    /// The ground under the solids from straight above, a square 1 px wide with room for the shade that they leave on it from the sky.
    /// That shade is made in it once, and is then the same from wherever one looks. `None` where nothing stands above the ground.
    pub fn over(parts: &Parts) -> Option<Self> {
        let [low, high] = extent(parts, |p| p).filter(|[_, high]| high.z > 0.0)?;
        Some(Self::above([low, high], 2.0 * REACH * high.z))
    }

    /// All of the solids from straight above, in a square 1 px wide: what they look like from each spot of the sky is seen from it, whatever
    /// the screen shows of them.
    pub fn whole(parts: &Parts) -> Self {
        Self::above(extent(parts, |p| p).unwrap_or([DVec3::NEG_ONE, DVec3::ONE]), 1.0)
    }

    fn above([low, high]: [DVec3; 2], room: f64) -> Self {
        let mut view = Self::new(1.0, 1.0);
        (view.turn, view.tilt) = From::Side(Side::Top).way();
        let wide = (high.x - low.x).max(high.y - low.y) + room;
        (view.middle, view.px_per_mm) = ((low + high) / 2.0, 1.0 / wide);
        view
    }

    /// The way to the light, one long; `None` for soft light, which comes from everywhere.
    pub fn light(&self, shine: &Shine) -> Option<DVec3> {
        match shine.kind {
            Kind::Soft => None,
            Kind::Drawing => {
                let axes = self.axes();
                Some((axes.eye - axes.right + axes.eye.cross(axes.right)).normalize())
            }
            Kind::Sun => {
                let [turn, height] = shine.sun.map(|deg| direction(deg).map_or((1.0, 0.0), |d| (d.x(), d.y())));
                Some(DVec3::new(height.0 * turn.0, height.0 * turn.1, height.1))
            }
        }
    }

    /// Whether the shadows that this light throws on the ground are seen.
    pub fn throws(&self, light: DVec3) -> bool {
        light.z > LEAST && self.from_above()
    }

    /// What each of so many spots of the sky sees of all solids, the upper half of twice as many on the ball ([`spot`]): the way there, and the matrix from
    /// the model to it, by columns, as wide and as deep as they are from there. From straight opposite, across and deep are the other way round.
    pub fn skies(parts: &Parts, many: u32) -> Vec<(DVec3, [f32; 16])> {
        let corners: Vec<DVec3> = stand(parts).flatten().collect();
        let seen = |k| {
            let way = spot(k, 2 * many);
            let [across, up] = sides(way);
            let lit = |p: DVec3| DVec3::new(across.dot(p), up.dot(p), -way.dot(p));
            let [low, high] = reach(&corners, lit);
            let (mid, half) = ((low + high) / 2.0, ((high - low) / 2.0).max(DVec3::ONE) * ROOM);
            let row = |way: DVec3, k: usize| [way.x / half[k], way.y / half[k], way.z / half[k], -mid[k] / half[k]];
            (way, by_columns([row(across, 0), row(up, 1), row(-way, 2), [0.0, 0.0, 0.0, 1.0]]))
        };
        (0..many).map(seen).collect()
    }

    /// How far aside a shadow falls on the ground for each mm that what throws it is lifted; none in soft light.
    pub fn aside(&self, light: Option<DVec3>) -> [f64; 2] {
        light.map_or([0.0; 2], leans)
    }

    /// The matrix from this view's clip space to that of the light, by columns: there across and up are the light's own, and the
    /// depth goes away from the light past all that may throw a shadow. It is as wide as the model, or half of that, or a quarter, as long as
    /// what the screen shows of the solids has room, and lies by whole texels from the model's zero: so the edge of a shadow stands still while
    /// the view turns and shifts.
    pub fn falls(&self, parts: &Parts, light: DVec3) -> [f32; 16] {
        self.falls_each(parts, [light])[0]
    }

    /// The same for each of these lights. The solids are walked once for all of them: of a house with thousands of places that is nearly all the work.
    pub fn falls_each(&self, parts: &Parts, lights: impl IntoIterator<Item = DVec3>) -> Vec<[f32; 16]> {
        let corners: Vec<DVec3> = stand(parts).flatten().collect();
        let (ends, deep) = (self.ends(parts), self.rows(parts)[2]);
        lights.into_iter().map(|light| self.falls_on(&corners, ends, deep, light)).collect()
    }

    /// `corners` are those of all solids, `ends` where the depth begins and ends, and `deep` the row of the view's matrix for it.
    fn falls_on(&self, corners: &[DVec3], ends: [f64; 2], deep: (DVec3, f64, f64), light: DVec3) -> [f32; 16] {
        let axes = self.axes();
        let [across, up] = sides(light);
        let lit = |p: DVec3| DVec3::new(across.dot(p), up.dot(p), -light.dot(p));
        let [low, high] = reach(corners, lit);
        // Only what the screen shows need be fine: its eight corners as the light has them.
        let half = self.size.map(|px| px / (2.0 * self.px_per_mm));
        let corner = |i: usize| {
            let side = |bit: usize| if i >> bit & 1 == 0 { -1.0 } else { 1.0 };
            let deep = ends[i >> 2];
            let off = self.off(deep);
            lit(self.middle + axes.at(DVec3::new(side(0) * half[0] * off, side(1) * half[1] * off, deep)))
        };
        let seen = (1..8).map(corner).fold([corner(0); 2], |[a, b], p| [a.min(p), b.max(p)]);
        let (mut mid, mut half_wide) = ((low + high) / 2.0, ((high - low) / 2.0).max(DVec3::ONE) * ROOM);
        for k in 0..2 {
            let (from, to) = (low[k].max(seen[0][k]), high[k].min(seen[1][k]));
            let texel = |wide: f64| 2.0 * wide / TEXELS;
            if to > from {
                // Laid by whole texels it is up to half of one aside.
                let fits = |wide: f64| (to - from) / 2.0 * ROOM + texel(wide) <= wide;
                let halved = (1..=HALVED).map(|n| half_wide[k] * 0.5_f64.powi(n)).take_while(|wide| fits(*wide)).last();
                if let Some(wide) = halved {
                    (mid[k], half_wide[k]) = ((from + to) / 2.0, wide);
                }
            }
            mid[k] = (mid[k] / texel(half_wide[k])).round() * texel(half_wide[k]);
        }
        // A row of the light's matrix is so much of each way of the model from the middle, and a last number. The view's clip space gives
        // those ways back: across and high by its scale; how near the eye and the 1 by its depth and how far off it is.
        let [wide, tall] = self.size.map(|px| px / (2.0 * self.px_per_mm));
        let (lane, by, least) = deep;
        // Where a section cuts the view, its depth goes on across and up too.
        let [aside, high, deep] = [axes.right, axes.up, axes.out].map(|way| lane.dot(way) * by);
        let nearer = self.away().map_or(0.0, |away| -1.0 / away);
        // depth = deep * z + least * 1 and off = nearer * z + 1.
        let whole = deep - least * nearer;
        let row = |way: DVec3, add: f64, by: f64| {
            let near = way.dot(axes.out);
            let (z, one) = ((near - add * nearer) / whole, (add * deep - near * least) / whole);
            [(way.dot(axes.right) - z * aside) * wide * by, (way.dot(axes.up) - z * high) * tall * by, z * by, one * by]
        };
        by_columns([
            row(across, across.dot(self.middle) - mid.x, 1.0 / half_wide.x),
            row(up, up.dot(self.middle) - mid.y, 1.0 / half_wide.y),
            row(-light, -light.dot(self.middle) - mid.z, 1.0 / half_wide.z),
            row(DVec3::ZERO, 1.0, 1.0),
        ])
    }
}
