//! The sketchbook model: a book holds sheets, a sheet holds items (strokes, lines, hatches, notes, dimensions).
//!
//! Every sheet head and item carries [`Meta`]: an id, a version bumped on each change, a random tie-break redrawn
//! on each change, a deleted flag (a tombstone, never removed) and an order key. Two copies merge item by item
//! with [`Meta::wins_over`], so every peer reaches the same book whatever order changes arrive in.

pub use crate::along::Along;
use crate::burn::Burn;
use crate::collage::Cutout;
use crate::eye::Eye;
pub use crate::finish::{End, Finish, Rim, Shell};
use crate::frame::Frame;
use crate::grid::Grid;
use crate::hatch::Pattern;
use crate::json::names;
pub use crate::layer::{Layer, LayerId, Layered};
use crate::level::Level;
use crate::light::Light;
pub use crate::list::List;
use crate::matter::Matter;
pub use crate::note::{BASELINE, CAPITAL, NOTE_LINE, Note, Sticky};
use crate::order::OrderKey;
use crate::paper::Stock;
pub use crate::part::{By, Definition, Half, How, Part, PartId, Turn, WHOLE_TURN, With};
pub use crate::pen::{Colour, Dash, Medium, Opacity, Outline, Pen, Size};
pub use crate::pipe::Pipe;
pub use crate::place::Place;
use crate::placed;
pub use crate::places::{PartPlace, PlaceId, Places};
use crate::prints::{Print, PrintId};
use crate::refs::CurveRef;
use crate::screen::Pulled;
use crate::spans::{self, SpanNames};
use crate::title::Title;
use crate::types::PartType;
use crate::view::Home;
use crate::within::Within;
use crate::{Dir2, Point2, Vec2};
use ludwig_material::pattern::Family;
pub use ludwig_math::area::Span;
use ludwig_math::tol::{EXTENT, RESOLUTION, Tol};
use ludwig_plane::path;
use ludwig_plane::snap::On;

/// The format tag written into every book.
pub const FORMAT: &str = "ludwig.sketch/1";

/// A sheet's id, chosen by the client (unique within the book).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SheetId(pub String);

/// An item's id, chosen by the client (unique within its sheet).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ItemId(pub String);

/// The name the items of a group share, on one sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupId(pub String);

/// Merge state of a sheet head or an item.
#[derive(Clone, Debug, PartialEq)]
pub struct Meta {
    pub id: String,
    /// Bumped by one on every change, undo and redo included.
    pub version: u32,
    /// Redrawn at random on every change; breaks ties between equal versions.
    pub nonce: u32,
    pub deleted: bool,
    /// Paint order within the sheet (sheet order within the book).
    pub order: OrderKey,
    /// Client time of the last change, ms since the Unix epoch. Informative; never decides a merge.
    pub at_ms: u64,
}

impl Meta {
    /// Whether `other`, of the same id, is this very state: each change makes a new version or nonce.
    pub(crate) fn same(&self, other: &Meta) -> bool {
        (self.version, self.nonce) == (other.version, other.nonce)
    }

    /// Whether this state replaces `other` (same id) in a merge: the higher version wins, then the lower nonce.
    /// Equal version and nonce with different content (a 1 in 2^32 accident) is settled by the caller.
    pub fn wins_over(&self, other: &Meta) -> Option<bool> {
        match self.version.cmp(&other.version) {
            std::cmp::Ordering::Greater => Some(true),
            std::cmp::Ordering::Less => Some(false),
            std::cmp::Ordering::Equal if self.nonce != other.nonce => Some(self.nonce < other.nonce),
            std::cmp::Ordering::Equal => None,
        }
    }
}

/// Where a stroke's pressure came from. A mouse or trackpad reports a constant, so its pressure is not stored and
/// the outline derives weight from speed instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressure {
    Device,
    Simulated,
}

names!(Pressure { Device: "device", Simulated: "simulated" });

/// One input sample, stored as `[x, y, pressure, tilt_deg, t_ms]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// Position in sheet units.
    pub at: Point2,
    /// 0..=1; ignored when the stroke's pressure is simulated.
    pub pressure: f64,
    /// Angle from upright, degrees (0 = upright pen).
    pub tilt_deg: f64,
    /// Time since the stroke started, ms.
    pub t_ms: f64,
}

impl From<[f64; 5]> for Sample {
    fn from([x, y, pressure, tilt_deg, t_ms]: [f64; 5]) -> Self {
        Self { at: Point2::new(x, y), pressure, tilt_deg, t_ms }
    }
}

impl From<Sample> for [f64; 5] {
    fn from(s: Sample) -> Self {
        [s.at.x, s.at.y, s.pressure, s.tilt_deg, s.t_ms]
    }
}

/// What a stroke's hand was held to. The samples are still what the pen drew; the guide says what it followed, so a
/// reader (or the agent) can take the intended line rather than the wobble.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Guide {
    #[default]
    Hand,
    /// Along a straight edge through `a` and `b` (a rule, a set square, a protractor's ray).
    Ruler { a: Point2, b: Point2 },
    /// Around a centre: a compass needle, a round template hole, a protractor's arc.
    Compass { centre: Point2, radius: f64 },
    /// Round a template hole that is not round: `size` along `axis` (a unit vector) and across it.
    Template { hole: Hole, centre: Point2, axis: Vec2, size: Vec2 },
}

/// The shape of a template hole that is not a circle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hole {
    Square,
    Ellipse,
}

names!(Hole { Square: "square", Ellipse: "ellipse" });

impl Guide {
    pub fn is_hand(&self) -> bool {
        *self == Guide::Hand
    }
}

/// Which part of the ink touches a drafting edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EdgeAlignment {
    #[default]
    Outer,
    Centerline,
    Inner,
}

names!(EdgeAlignment { Outer: "outer", Centerline: "centerline", Inner: "inner" });

/// Alignment captured at the start of a guided stroke. An inset boundary faces into a hole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EdgeInk {
    pub alignment: EdgeAlignment,
    pub inset: bool,
}

/// Where a guided stroke goes on along another edge of its instrument: from the sample at the corner on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GuideTurn {
    pub from: u32,
    pub guide: Guide,
}

/// A hand-drawn stroke: the raw samples as the device gave them.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub pressure: Pressure,
    /// Sheet units per screen pixel when it was drawn, so a stroke drawn zoomed in stays fine.
    pub scale: f64,
    pub samples: Vec<Sample>,
    pub guide: Guide,
    /// The corners it went round, in order. Empty for a stroke along one edge.
    pub turns: Vec<GuideTurn>,
    /// Present on ink aligned against a physical instrument edge.
    pub edge_ink: Option<EdgeInk>,
    /// Positional stabilization percent. Absent for the medium's original response.
    pub stabilization: Option<u32>,
    /// The stretches of the stroke on this sheet, where it crossed papers: each from one place on its centreline to
    /// another ([`crate::outline::stretch`]), in order. The samples are the whole stroke's, so the ink does not thin or
    /// jump at a cut. Empty for a stroke that is all here.
    pub kept: Vec<[f64; 2]>,
}

/// Straight segments through tapped points (line mode). The vertices are the geometry; the width is the medium's,
/// constant.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub vertices: Vec<Point2>,
    /// Joins the last vertex back to the first.
    pub closed: bool,
    /// Sheet units per screen pixel when it was drawn.
    pub scale: f64,
}

/// A construction line: straight, without end both ways, or from its point on. It is there to snap to and to measure from, so
/// it has no width, and no page, view, copy or print shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Construction {
    pub at: Point2,
    /// A unit vector.
    pub along: Vec2,
    /// Both ways, or from `at` along `along` alone.
    pub both: bool,
}

impl Construction {
    /// Through `at` to `to`; `None` when the two are one point.
    pub fn through(at: Point2, to: Point2, both: bool) -> Option<Self> {
        (at.distance(to) > RESOLUTION).then(|| Dir2::new(to - at))?.map(|d| Self { at, along: d.vec(), both })
    }

    pub fn placed(&self, place: &Place) -> Self {
        let along = place.apply(Point2::ORIGIN + self.along) - place.apply(Point2::ORIGIN);
        Self { at: place.apply(self.at), along: Dir2::new(along).map_or(self.along, Dir2::vec), both: self.both }
    }

    /// The line as far as model space goes: a segment from its point on, and one before it to its point. So its point is an
    /// end to snap to, and no middle lies where one would be picked. `None` for a point at the edge of model space or beyond.
    pub fn path(&self) -> Option<path::Path> {
        let far = |d: Vec2| {
            let room = |x: f64, d: f64| if d == 0.0 { f64::INFINITY } else { (EXTENT * d.signum() - x) / d };
            let p = self.at + d * room(self.at.x, d.x).min(room(self.at.y, d.y));
            Point2::new(p.x.within(-EXTENT, EXTENT), p.y.within(-EXTENT, EXTENT))
        };
        let (on, at) = (path::Span::Line { to: far(self.along) }, path::Span::Line { to: self.at });
        let inside = self.at.x.abs() < EXTENT && self.at.y.abs() < EXTENT;
        let made = if self.both {
            path::Path::new(far(-self.along), &[at, on], Tol::RESOLUTION)
        } else {
            path::Path::new(self.at, &[on], Tol::RESOLUTION)
        };
        made.ok().filter(|_| inside)
    }
}

/// Exact segments and arcs end to end, as Ludwig's 2D tools draw them on a plan, in model mm from its origin. The
/// curves are the geometry, checked when made; the width is the medium's, constant.
#[derive(Clone, Debug, PartialEq)]
pub struct Path {
    pub path: path::Path,
    /// Sheet units per screen pixel when it was drawn.
    pub scale: f64,
    /// What each span is called, which a cut leaves alone.
    pub names: SpanNames,
    /// What Fillet or Chamfer drew between two separate lines: done again there, it changes this one.
    pub corner: bool,
}

impl Path {
    /// A path as drawn, its spans named in order.
    pub fn new(path: path::Path, scale: f64) -> Self {
        Path { path, scale, names: SpanNames::default(), corner: false }
    }

    /// The two ends of a path that is one straight line.
    pub fn straight(&self) -> Option<[Point2; 2]> {
        let mut spans = self.path.spans();
        match (spans.next(), spans.next()) {
            (Some(path::Span::Line { to }), None) => Some([self.path.start(), to]),
            _ => None,
        }
    }

    /// The two ends of the span called `name`, when that is straight.
    pub fn side(&self, name: usize) -> Option<[Point2; 2]> {
        let (i, mut from) = (self.index(name)?, self.path.start());
        for (k, span) in self.path.spans().enumerate() {
            if k == i {
                return matches!(span, path::Span::Line { .. }).then(|| [from, span.to()]);
            }
            from = span.to();
        }
        None
    }

    /// How many spans it has ([`spans::count`]).
    pub fn count(&self) -> usize {
        spans::count(&self.path)
    }

    /// Where the span called `name` lies in the path's order.
    pub fn index(&self, name: usize) -> Option<usize> {
        self.names.index(name, self.count())
    }

    /// This path on other curves, where `kept` says which old span, by its index, each new one continues. `None` when
    /// `kept` does not say it for every span, or says one twice.
    pub fn rebuilt(&self, path: path::Path, kept: &[Option<usize>]) -> Option<Self> {
        let next =
            Path { path, scale: self.scale, names: self.names.rebuilt(self.count(), kept)?, corner: self.corner };
        (next.count() == kept.len()).then_some(next)
    }
}

/// A wash or hatch inside a closed boundary, whose edges may be arcs (D8). The medium gives the colour
/// ([`crate::hatch`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Hatch {
    pub fill: Fill,
    /// The outer ring, closed implicitly.
    pub boundary: Vec<Point2>,
    /// Rings cut out of it.
    pub holes: Vec<Vec<Point2>>,
    /// The spans that bend the rings' edges, outer ring first: `spans[r][i]` runs from vertex `i` of ring `r` to the
    /// next. Empty when every edge is straight.
    pub spans: Vec<Vec<Span>>,
    /// Sheet units per screen pixel when it was laid; sets a light pattern's pitch and the lines' width.
    pub scale: f64,
}

/// What fills a hatch.
#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    /// One of the pad's light patterns, its density set by the size.
    Pattern(Pattern),
    /// A section's material.
    Section(Section),
    /// Paper of a collage, cut or torn to the boundary.
    Paper(Cutout),
    /// Ink through a screen.
    Screen(Pulled),
}

/// A section's material as it was laid: its catalogue name, its line families in pattern units (none for a solid
/// fill), and `unit`, the sheet units one pattern unit spans, set from the paper then.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub material: String,
    pub families: Vec<Family>,
    pub unit: f64,
}

/// A dimension (G4, M12): what it measures between its points, its line, extension lines and ends, and its number
/// on the reading side. Its drawing is derived ([`crate::dimension`]); its number is kept as text with how it was
/// made, and the writer measures a measured one again whenever its points or its sheet's scale change.
#[derive(Clone, Debug, PartialEq)]
pub struct Dimension {
    pub kind: DimensionKind,
    /// The first point; for a round kind, the centre it turns about (an angle's vertex).
    pub a: Point2,
    pub b: Point2,
    /// The third point, only for an angle (on its second arm) and an arc length (where the arc ends).
    pub c: Option<Point2>,
    /// A point the dimension line passes through, off the points it measures, with extension lines from them to
    /// it (a drawing's layout); `None`: the line runs through the points (the pad's plain dimension).
    pub at: Option<Point2>,
    /// How each of `a`, `b` and `c` was made, when a snap made it on the sheet's curves: the writer locates it again
    /// when those curves change, or lets it go. The point is what a reader reads; this only keeps it on its curve.
    /// Boxed, so that a dimension is no larger than the other bodies.
    pub on: Box<[Option<On<CurveRef>>; 3]>,
    /// The placed view on its sheet that it is read through. Its constructions then name the figure's curves and are
    /// made in the figure's mm, its number reads model mm, and it moves with the view. One view, so a dimension
    /// between two scales cannot be written down.
    pub through: Option<ItemId>,
    /// An edit lost a source construction. The points retain their last known locations.
    pub unresolved: bool,
    pub text: String,
    pub number: Number,
    /// Height of the number, sheet units.
    pub em: f64,
    /// Sheet units per screen pixel when it was drawn.
    pub scale: f64,
}

/// What a dimension measures between its points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DimensionKind {
    /// The distance between `a` and `b`, its line parallel to them.
    Aligned,
    /// The distance between `a` and `b` along a fixed direction (a unit vector), its line along it.
    Linear(Vec2),
    /// The angle at `a` from `b` to `c`, counter-clockwise; its line an arc about `a`.
    Angular,
    /// The distance from the centre `a` to `b` on the curve, its line along the radius through `b`.
    Radius,
    /// Twice the distance from the centre `a` to `b` on the curve, its line across the circle through `b`.
    Diameter,
    /// The length of the arc about the centre `a` from `b` to `c`, counter-clockwise, at the radius of `b`; its line
    /// an arc about `a`.
    ArcLength,
    /// How high `a` lies above `b` along a direction, the figure's upwards (a unit vector). `b` is the zero: the figure's
    /// origin, which the writer keeps there, or a point kept on a curve. The mark stands level with `a`, at the placement.
    Level(Vec2),
    /// Nothing: an arrow from the words at `b` to the point `a` they are about.
    Leader,
}

/// What a round dimension measures, by the name a file and a call give it; an aligned or linear one names none.
pub const MEASURES: [(&str, DimensionKind); 4] = [
    ("angle", DimensionKind::Angular),
    ("radius", DimensionKind::Radius),
    ("diameter", DimensionKind::Diameter),
    ("arc_length", DimensionKind::ArcLength),
];

impl DimensionKind {
    /// Whether it has a third point: an angle and an arc length.
    pub fn three(self) -> bool {
        matches!(self, DimensionKind::Angular | DimensionKind::ArcLength)
    }
}

/// What a dimension measures: a length in sheet units, a height in them that may be below zero, or an angle in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Measure {
    Length(f64),
    Height(f64),
    Angle(f64),
}

/// How a dimension's number is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Number {
    /// Typed by hand, or left empty to be typed: kept as it is.
    Typed,
    /// Measured where the sheet is to scale, read the way the pad reads a length: mm or m, with the unit.
    Readout,
    /// Measured, in whole millimetres with no unit, as a drawing gives it (the drawing states its unit).
    Plain,
}
names!(Number { Typed: "typed", Readout: "readout", Plain: "plain" });

impl Dimension {
    /// A plain dimension through `a` and `b` with a typed number (G4).
    pub fn new(a: Point2, b: Point2, text: String, em: f64, scale: f64) -> Self {
        Dimension {
            kind: DimensionKind::Aligned,
            a,
            b,
            c: None,
            at: None,
            on: Box::new([None, None, None]),
            through: None,
            unresolved: false,
            text,
            number: Number::Typed,
            em,
            scale,
        }
    }

    /// The dimension where `place` puts it, so that it is drawn and read the way it lies.
    pub fn placed(&self, place: &Place) -> Dimension {
        let k = place.scale();
        let turned = |d: Vec2| Vec2::new(place.a * d.x - place.b * d.y, place.b * d.x + place.a * d.y) * (1.0 / k);
        let kind = match self.kind {
            DimensionKind::Aligned => DimensionKind::Aligned,
            DimensionKind::Linear(d) => DimensionKind::Linear(turned(d)),
            DimensionKind::Level(up) => DimensionKind::Level(turned(up)),
            round => round,
        };
        let (a, b) = (place.apply(self.a), place.apply(self.b));
        let (c, at) = (self.c.map(|p| place.apply(p)), self.at.map(|p| place.apply(p)));
        Dimension { kind, a, b, c, at, em: self.em * k, scale: self.scale * k, ..self.clone() }
    }

    /// What it measures, as it lies.
    pub fn measure(&self) -> Measure {
        let r = self.a.distance(self.b);
        match self.kind {
            DimensionKind::Aligned | DimensionKind::Radius | DimensionKind::Leader => Measure::Length(r),
            DimensionKind::Level(up) => Measure::Height((self.a - self.b).dot(up)),
            DimensionKind::Linear(d) => Measure::Length((self.b - self.a).dot(d).abs()),
            DimensionKind::Diameter => Measure::Length(2.0 * r),
            DimensionKind::Angular => Measure::Angle(self.sweep()),
            DimensionKind::ArcLength => Measure::Length(r * self.sweep()),
        }
    }

    /// The counter-clockwise turn about `a` from `b` to `c`, in `[0, 2π)`; 0 without `c`.
    pub fn sweep(&self) -> f64 {
        let Some(c) = self.c else { return 0.0 };
        let (u, v) = (self.b - self.a, c - self.a);
        ludwig_math::num::normalize_angle(ludwig_math::num::atan2(u.cross(v), u.dot(v)))
    }

    /// Its number measured on a sheet anchored by `anchor`, as it lies; `None` when it is typed.
    pub fn measured(&self, anchor: &Anchor) -> Option<String> {
        self.measured_at(anchor.world_per_unit())
    }

    /// Its number where a sheet unit spans `world` real mm; `None` when it is typed. A length is empty where nothing
    /// is to scale; an angle needs no scale.
    pub fn measured_at(&self, world: Option<f64>) -> Option<String> {
        if self.number == Number::Typed || self.unresolved || self.kind == DimensionKind::Leader {
            return None;
        }
        let length = match self.measure() {
            Measure::Angle(t) => return Some(crate::scale::degrees(t)),
            Measure::Height(h) => return Some(world.map(|k| crate::scale::level(h * k)).unwrap_or_default()),
            Measure::Length(l) => l,
        };
        let mm = world.map(|k| length * k);
        let text =
            if self.number == Number::Readout { mm.map(crate::scale::length) } else { mm.map(crate::scale::whole_mm) };
        Some(text.unwrap_or_default())
    }
}

/// A kept picture (N6c): pixels held by the content hash of their bytes, stored beside the book. Its own units are
/// pixels with y up and the top left at the origin, so it covers `[0, w] × [−h, 0]` and its item's place lays it
/// on the sheet with a similarity.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    /// SHA-256 of the image file's bytes, 64 lower-case hex digits.
    pub hash: String,
    pub w: u32,
    pub h: u32,
}

impl Image {
    /// The largest side, in pixels.
    pub const MAX: u32 = 16384;

    /// The picture as four corners, clockwise from the top left.
    pub fn corners(&self) -> [Point2; 4] {
        let (w, h) = (f64::from(self.w), f64::from(self.h));
        [Point2::new(0.0, 0.0), Point2::new(w, 0.0), Point2::new(w, -h), Point2::new(0.0, -h)]
    }

    /// Whether `hash` names bytes: 64 lower-case hex digits.
    pub fn named(hash: &str) -> bool {
        hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    }
}

/// What an item is.
#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    Stroke(Stroke),
    Line(Line),
    Construction(Construction),
    Path(Path),
    Hatch(Hatch),
    Note(Note),
    Dimension(Dimension),
    Image(Image),
    View(View),
}

/// A figure shown elsewhere: the sheet it is drawn on, a plane in model mm, at 1:`scale`. On paper it is a placed view; on
/// another figure it is a copy, so a block is drawn once and placed many times. The item's place turns and moves it, never
/// scales it. What it draws is derived (see [`crate::placed`]).
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub of: SheetId,
    /// N in 1:N.
    pub scale: f64,
    /// The layers it leaves out.
    pub without: Vec<LayerId>,
    /// The part of the figure it shows, in model mm: nothing outside is drawn. `None` shows all of it.
    pub within: Option<Rect>,
    /// It lies on a figure, as wide in its lines as the figure it copies.
    pub copy: bool,
    /// A copy turned over: mirrored across its own upright line through the origin before it is placed.
    pub mirrored: bool,
    /// Which type of its block a copy is, and the values it has of its own.
    pub fit: crate::family::Fit,
    /// On paper: the figure's name and the scale are written under what it shows (see [`crate::view_title`]).
    pub titled: bool,
}

impl Body {
    /// The pen as an item of this body keeps it: only a hatch has an outline, only lines and lettering are lit, and only
    /// those and an area are burnt; typed letters are ink. What is burnt gives no light, and an area is engraved or nothing.
    pub fn keeps(&self, pen: Pen) -> Pen {
        match self {
            Body::Hatch(_) => {
                let bare = matches!(pen.outline, Outline::Alone(_));
                Pen { light: None, burn: pen.burn.filter(|b| *b == Burn::Engrave && !bare), ..pen }
            }
            Body::Path(_) | Body::Line(_) | Body::Note(Note { lettered: true, typed: false, .. }) => {
                Pen { outline: Outline::None, light: pen.light.filter(|_| pen.burn.is_none()), ..pen }
            }
            _ => Pen { outline: Outline::None, light: None, burn: None, ..pen },
        }
    }
}

/// A stroke or note on a sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub meta: Meta,
    pub medium: Medium,
    pub size: Size,
    pub dash: Dash,
    /// Replaces the medium's colour; the medium keeps its opacity.
    pub colour: Option<Colour>,
    /// The medium's opacity is taken at this share (C6).
    pub opacity: Opacity,
    /// A hatch's outline (H10); none on every other item.
    pub outline: Outline,
    /// A line that gives light; none on every other item.
    pub light: Option<Light>,
    /// What a laser does to it; nothing on every other item.
    pub burn: Option<Burn>,
    /// The layer it lies on, whose look it takes ([`Book::pen`]).
    pub on: Option<Layered>,
    /// The group it is in, whatever layer it lies on ([`crate::group`]).
    pub tied: Option<GroupId>,
    pub place: Place,
    pub body: Body,
}

impl Item {
    /// The item's own pen; [`Book::pen`] is how it is drawn, on a layer or off.
    pub fn pen(&self) -> Pen {
        let (medium, size, dash, colour, opacity) = (self.medium, self.size, self.dash, self.colour, self.opacity);
        Pen { medium, size, dash, colour, opacity, outline: self.outline, light: self.light, burn: self.burn }
    }

    pub(crate) fn draw_with(&mut self, pen: Pen) {
        let Pen { medium, size, dash, colour, opacity, outline, light, burn } = pen;
        (self.medium, self.size, self.dash) = (medium, size, dash);
        (self.colour, self.opacity, self.outline) = (colour, opacity, outline);
        (self.light, self.burn) = (light, burn);
    }
}

/// What a sheet lies on, and so what its units are (see [`crate::frame`]).
#[derive(Clone, Debug, PartialEq)]
pub enum Anchor {
    /// A loose page in the book. Units are paper mm; `scale` is N in 1:N, absent when not to scale.
    Page { scale: Option<f64> },
    /// A saved view (plan, section, camera), named by the engine, with the frame it had when the sheet was made.
    View { view: String, frame: Frame },
    /// A drawing sheet; prints with it. Units are paper mm at 1:1 (the scale belongs to the viewport underneath).
    DrawingSheet { sheet: String },
    /// A table, pinned to a cell range. Units are the table's layout units; no scale.
    Table { table: String, cells: String },
}

impl Anchor {
    /// A loose page, not to scale.
    pub const PAGE: Anchor = Anchor::Page { scale: None };

    /// Real mm per sheet unit: model mm for a view plane or a scaled page, paper mm on a drawing sheet. `None`
    /// where nothing is to scale (a perspective view, a page without a scale, a table).
    pub fn world_per_unit(&self) -> Option<f64> {
        match self {
            Anchor::Page { scale } => *scale,
            Anchor::View { frame, .. } => frame.world_per_unit(),
            Anchor::DrawingSheet { .. } => Some(1.0),
            Anchor::Table { .. } => None,
        }
    }

    /// Paper mm per sheet unit, where the sheet is paper (a page, a drawing sheet): what a paper size is laid
    /// out in.
    pub fn paper_per_unit(&self) -> Option<f64> {
        match self {
            Anchor::Page { .. } | Anchor::DrawingSheet { .. } => Some(1.0),
            Anchor::View { .. } | Anchor::Table { .. } => None,
        }
    }

    /// Whether two sheets can lie on each other: both paper, or both on one plane or table, a block's its own. Other sheets have other
    /// units, so their points do not meet.
    pub fn lies_with(&self, other: &Anchor) -> bool {
        match (self, other) {
            (Anchor::View { view, frame: a }, Anchor::View { view: other, frame: b }) => {
                a == b && placed::one_space(view, other)
            }
            (Anchor::Table { table: a, .. }, Anchor::Table { table: b, .. }) => a == b,
            _ => self.paper_per_unit().is_some() && other.paper_per_unit().is_some(),
        }
    }

    /// The real distance between two sheet points, or `None` where nothing is to scale.
    pub fn measure(&self, a: Point2, b: Point2) -> Option<f64> {
        self.world_per_unit().map(|k| a.distance(b) * k)
    }

    pub fn check(&self) -> Result<(), &'static str> {
        match self {
            Anchor::Page { scale: Some(n) } if !(n.is_finite() && *n > 0.0) => Err("a sheet's scale must be positive"),
            Anchor::View { frame, .. } => frame.check(),
            _ => Ok(()),
        }
    }
}

/// Paper is opaque; trace is a translucent sheet laid over what is below.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetKind {
    Paper,
    Trace,
}

names!(SheetKind { Paper: "paper", Trace: "trace" });

/// How a trace sheet's edge is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edge {
    /// A clean cut with a soft shadow.
    #[default]
    Cut,
    /// Torn across both ends of the roll.
    Torn,
    /// Taped down at the corners.
    Taped,
}

names!(Edge { Cut: "cut", Torn: "torn", Taped: "taped" });

/// An axis-aligned rectangle in sheet units, stored as `[x0, y0, x1, y1]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub min: Point2,
    pub max: Point2,
}

impl Rect {
    /// Whether it has a finite width and height, above zero.
    pub fn is_open(&self) -> bool {
        self.min.is_finite() && self.max.is_finite() && self.min.x < self.max.x && self.min.y < self.max.y
    }
}

impl From<[f64; 4]> for Rect {
    fn from([x0, y0, x1, y1]: [f64; 4]) -> Self {
        Self { min: Point2::new(x0, y0), max: Point2::new(x1, y1) }
    }
}

impl From<Rect> for [f64; 4] {
    fn from(r: Rect) -> Self {
        [r.min.x, r.min.y, r.max.x, r.max.y]
    }
}

/// The opacity a new trace sheet starts with.
pub const DEFAULT_VEIL: f64 = 0.45;
/// The most opaque a trace sheet can be: what is below always shows.
pub const MAX_VEIL: f64 = 0.9;
/// The faintest a shown sheet can be: fainter, it is as good as hidden.
pub const MIN_OPACITY: f64 = 0.0;

/// A sheet without its items: the part a rename, restyle or delete changes.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetHead {
    pub meta: Meta,
    pub name: String,
    pub kind: SheetKind,
    pub anchor: Anchor,
    /// The stock the sheet is cut from; `None` is its kind's default.
    pub paper: Option<Stock>,
    /// A trace sheet's opacity, 0 (clear) to [`MAX_VEIL`]. Ignored for paper.
    pub veil: f64,
    pub edge: Edge,
    /// Where the sheet lies; `None` covers the whole view.
    pub rect: Option<Rect>,
    /// How the sheet was framed on screen when last set: restores the composition on any screen.
    pub home: Option<Home>,
    /// Not drawn, and not drawn on.
    pub hidden: bool,
    /// Drawn, but its items do not change.
    pub locked: bool,
    /// Opacity of the physical sheet over what lies below, [`MIN_OPACITY`] to 1.
    pub opacity: f64,
    /// What its title block says; `None` for a sheet without one.
    pub title: Option<Title>,
    /// The look it prints in, and is shown in; `None` is as drawn.
    pub print: Option<PrintId>,
    /// Whether it has a legend of what prints otherwise.
    pub legend: bool,
    /// The parts it lists, each kind of part once.
    pub lists: Vec<List>,
    /// A block's named values and types ([`crate::family`]).
    pub family: Option<crate::family::Family>,
    /// What an engine draws on it from the solids; `None` for a sheet that is drawn by hand.
    pub shows: Option<crate::section::Shows>,
    /// The side it is seen from, if it is one of the views that every project has.
    pub stands: Option<crate::section::Side>,
}

impl SheetHead {
    /// The stock the sheet is cut from.
    pub fn stock(&self) -> Stock {
        self.paper.unwrap_or_else(|| Stock::default_for(self.kind == SheetKind::Trace))
    }

    /// Whether the sheet hides what lies below where it lies: shown, paper, and at full opacity.
    pub fn covers(&self) -> bool {
        !self.meta.deleted && !self.hidden && self.kind == SheetKind::Paper && self.opacity >= 1.0
    }

    /// Whether it is a page of a set, as Ludwig makes them: paper of a size that starts at 0, 0. All of them start there, so
    /// they are no stack: each is a place of its own.
    pub fn in_set(&self) -> bool {
        let starts = self.rect.is_some_and(|r| r.min == Point2::ORIGIN);
        starts && self.kind == SheetKind::Paper && self.anchor.paper_per_unit().is_some()
    }
}

/// A sheet and its items, kept sorted by (order key, id).
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub head: SheetHead,
    pub items: Vec<Item>,
}

impl Sheet {
    pub fn id(&self) -> SheetId {
        SheetId(self.head.meta.id.clone())
    }
    pub fn item(&self, id: &ItemId) -> Option<&Item> {
        self.items.iter().find(|i| i.meta.id == id.0)
    }
    /// Items not deleted, in paint order.
    pub fn live(&self) -> impl DoubleEndedIterator<Item = &Item> {
        self.items.iter().filter(|i| !i.meta.deleted)
    }
    pub(crate) fn sort(&mut self) {
        ludwig_math::sorted::sort_by(&mut self.items, |a, b| {
            (&a.meta.order, &a.meta.id).cmp(&(&b.meta.order, &b.meta.id))
        });
    }
}

/// A project's sketchbook.
#[derive(Clone, Debug, PartialEq)]
pub struct Book {
    pub format: String,
    pub project: String,
    pub sheets: Vec<Sheet>,
    /// Solids made from its figures.
    pub parts: Vec<Part>,
    pub part_types: Vec<PartType>,
    /// What its parts can be made of beside the catalogue's kinds.
    pub materials: Vec<Matter>,
    /// The layers its items lie on, one table for all of its sheets.
    pub layers: Vec<Layer>,
    /// The looks its pages print in.
    pub prints: Vec<Print>,
    /// The views of its solids that are kept.
    pub eyes: Vec<Eye>,
    pub levels: Vec<Level>,
    /// The grid of its building; one is live.
    pub grids: Vec<Grid>,
}

impl Book {
    pub fn new(project: impl Into<String>) -> Self {
        let (sheets, parts, layers, prints) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        Self {
            format: FORMAT.to_owned(),
            project: project.into(),
            sheets,
            parts,
            part_types: Vec::new(),
            materials: Vec::new(),
            layers,
            prints,
            eyes: Vec::new(),
            levels: Vec::new(),
            grids: Vec::new(),
        }
    }
    pub fn sheet(&self, id: &SheetId) -> Option<&Sheet> {
        self.sheets.iter().find(|s| s.head.meta.id == id.0)
    }
    pub fn part(&self, id: &PartId) -> Option<&Part> {
        self.parts.iter().find(|p| p.meta.id == id.0)
    }
    /// The page of a set that a sheet is or lies on ([`SheetHead::in_set`]), if it is or lies on one.
    pub fn page_of(&self, sheet: &SheetId) -> Option<&Sheet> {
        let at = self.sheets.iter().position(|s| s.head.meta.id == sheet.0)?;
        let on = &self.sheets[at].head.anchor;
        let paper =
            |s: &&Sheet| s.head.kind == SheetKind::Paper && !s.head.meta.deleted && on.lies_with(&s.head.anchor);
        self.sheets[..=at].iter().rev().find(paper).filter(|s| s.head.in_set())
    }
    /// The sheets that show while `active` is worked on, bottom first: the live ones not hidden that lie with it. The stack
    /// of a view of the model ends below the next one that would hide it, so whichever is worked on shows, with its traces.
    /// A page of a set shows alone with its traces, and with no other sheet.
    pub fn shown(&self, active: &SheetId) -> impl Iterator<Item = &Sheet> {
        let at = self.sheets.iter().position(|s| s.head.meta.id == active.0);
        let on = at.map(|i| &self.sheets[i].head.anchor);
        let hides = |s: &Sheet| s.head.covers() && on.is_some_and(|a| a.lies_with(&s.head.anchor));
        let view = at.filter(|_| matches!(on, Some(Anchor::View { .. })));
        let above = view.and_then(|i| self.sheets[i + 1..].iter().position(hides).map(|n| i + 1 + n));
        let page = self.page_of(active).map(|s| &s.head.meta.id);
        let mut under = None; // the page of a set the sheets come to lie on, from the bottom up
        self.sheets[..above.unwrap_or(self.sheets.len())]
            .iter()
            .filter(|s| !s.head.meta.deleted)
            .filter(move |s| on.is_none_or(|a| a.lies_with(&s.head.anchor)))
            .filter(move |s| {
                if s.head.kind == SheetKind::Paper {
                    under = s.head.in_set().then_some(&s.head.meta.id);
                }
                under == page
            })
            .filter(|s| !s.head.hidden)
    }
    /// The kept pictures its live sheets name, by hash, each once and in order: the bytes a saved file carries.
    pub fn pictures(&self) -> Vec<&str> {
        let mut out: Vec<&str> = (self.sheets.iter().filter(|s| !s.head.meta.deleted).flat_map(Sheet::live))
            .filter_map(|i| match &i.body {
                Body::Image(p) => Some(p.hash.as_str()),
                _ => None,
            })
            .collect();
        ludwig_math::sorted::sort_by(&mut out, |a, b| a.cmp(b));
        out.dedup();
        out
    }
    pub(crate) fn sheet_mut(&mut self, id: &SheetId) -> Option<&mut Sheet> {
        self.sheets.iter_mut().find(|s| s.head.meta.id == id.0)
    }
    pub(crate) fn sort(&mut self) {
        ludwig_math::sorted::sort_by(&mut self.sheets, |a, b| {
            (&a.head.meta.order, &a.head.meta.id).cmp(&(&b.head.meta.order, &b.head.meta.id))
        });
        for s in &mut self.sheets {
            s.sort();
        }
        ludwig_math::sorted::sort_by(&mut self.part_types, |a, b| {
            (&a.meta.order, &a.meta.id).cmp(&(&b.meta.order, &b.meta.id))
        });
        ludwig_math::sorted::sort_by(&mut self.materials, |a, b| {
            (&a.meta.order, &a.meta.id).cmp(&(&b.meta.order, &b.meta.id))
        });
        ludwig_math::sorted::sort_by(&mut self.parts, |a, b| {
            (&a.meta.order, &a.meta.id).cmp(&(&b.meta.order, &b.meta.id))
        });
        ludwig_math::sorted::sort_by(&mut self.layers, |a, b| {
            (&a.meta.order, &a.meta.id).cmp(&(&b.meta.order, &b.meta.id))
        });
        ludwig_math::sorted::sort_by(&mut self.eyes, |a, b| {
            (&a.meta.order, &a.meta.id).cmp(&(&b.meta.order, &b.meta.id))
        });
        ludwig_math::sorted::sort_by(&mut self.levels, |a, b| {
            (&a.meta.order, &a.meta.id).cmp(&(&b.meta.order, &b.meta.id))
        });
        ludwig_math::sorted::sort_by(&mut self.grids, |a, b| {
            (&a.meta.order, &a.meta.id).cmp(&(&b.meta.order, &b.meta.id))
        });
        ludwig_math::sorted::sort_by(&mut self.prints, |a, b| {
            (&a.meta.order, &a.meta.id).cmp(&(&b.meta.order, &b.meta.id))
        });
    }
}
