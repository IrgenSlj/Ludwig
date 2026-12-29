//! A region carried along a path of its figure: a handrail, a gutter, a frame. It stands upright on the path and square to
//! it, so of the drawing only its size and its way up count, and not where on the figure it is drawn.

use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::model::ItemId;
use crate::{Point2, Vec2, extent};
use ludwig_math::vec::Dir2;
use ludwig_plane::path::Path;
use ludwig_plane::place::Motion;

/// How a region goes along a path.
#[derive(Clone, Debug, PartialEq)]
pub struct Along {
    /// A path of the figure, of lines and arcs, open or closed.
    pub path: ItemId,
    /// Which way on the drawing of the region is up: the figure's own, unless the region was turned with its path.
    pub up: Vec2,
    /// What point of the drawing runs on the path, from the middle of the region's foot: how far to the right and how far up, in mm.
    pub at: Vec2,
    /// Whether the region's right lies to the left of the path as it runs.
    pub mirrored: bool,
    /// How far it climbs from the path's start to its end, evenly by the path's length, in mm; down below zero.
    pub climb: f64,
}

/// The way up on a figure.
const UP: Vec2 = Vec2 { x: 0.0, y: 1.0 };

impl Along {
    /// Upright on the path with the middle of its foot.
    pub fn new(path: ItemId) -> Self {
        Self { path, up: UP, at: Vec2::ZERO, mirrored: false, climb: 0.0 }
    }

    /// The same once the region and its path are carried through a motion on the figure: the solid is carried too.
    pub fn carried(&mut self, by: &Motion) {
        let to = by.point(Point2::ORIGIN + self.up) - by.point(Point2::ORIGIN);
        self.up = Dir2::new(to).map_or(self.up, Dir2::vec);
        self.at = self.at * by.scale();
        if by.mirrors() {
            self.at.x = -self.at.x;
        }
    }

    /// The motion that lays the region of this outline out for its path: x to its right, y up, and zero where the path runs.
    pub fn laid(&self, outline: &Path) -> Option<Motion> {
        let [left, right, low, _] = extent::upright(outline, self.up)?;
        let (a, b) = (self.up.y, self.up.x);
        Motion::similar(a, b, -Vec2::new(0.5 * (left + right) + self.at.x, low + self.at.y)).ok()
    }

    pub(crate) fn sound(&self) -> bool {
        self.at.is_finite() && self.climb.is_finite() && (self.up.length() - 1.0).abs() < 1e-9
    }
}

impl ToJson for Along {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("path", &self.path.0)
            .field_if(self.up != UP, "up", &[self.up.x, self.up.y])
            .field_if(self.at != Vec2::ZERO, "at", &[self.at.x, self.at.y])
            .field_if(self.mirrored, "mirrored", &true)
            .field_if(self.climb != 0.0, "climb", &self.climb);
    }
}

impl FromJson for Along {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let pair = |name, or: Vec2| Ok::<_, Error>(f.opt::<[f64; 2]>(name)?.map_or(or, |[x, y]| Vec2::new(x, y)));
        Ok(Self {
            path: ItemId(f.req("path")?),
            up: pair("up", UP)?,
            at: pair("at", Vec2::ZERO)?,
            mirrored: f.or("mirrored", false)?,
            climb: f.or("climb", 0.0)?,
        })
    }
}
