//! The sketchbook model: a book holds sheets, a sheet holds items (strokes and notes).
//!
//! Every sheet head and item carries [`Meta`]: an id, a version bumped on each change, a random tie-break redrawn
//! on each change, a deleted flag (a tombstone, never removed) and an order key. Two copies merge item by item
//! with [`Meta::wins_over`], so every peer reaches the same book whatever order changes arrive in.

use serde::{Deserialize, Serialize};

use crate::V2;
use crate::order::OrderKey;

/// The format tag written into every book.
pub const FORMAT: &str = "ludwig.sketch/1";

/// A sheet's id, chosen by the client (unique within the book).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SheetId(pub String);

/// An item's id, chosen by the client (unique within its sheet).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ItemId(pub String);

/// Merge state of a sheet head or an item.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Meta {
    pub id: String,
    /// Bumped by one on every change, undo and redo included.
    pub version: u32,
    /// Redrawn at random on every change; breaks ties between equal versions.
    pub nonce: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
    /// Paint order within the sheet (sheet order within the book).
    pub order: OrderKey,
    /// Client time of the last change, ms since the Unix epoch. Informative; never decides a merge.
    pub at_ms: u64,
}

impl Meta {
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

/// A drawing medium. Its look (colour, grain, blend) belongs to the client; its geometry to [`crate::outline`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Medium {
    /// HB pencil: pressure sets width, tilt widens it. Thinking.
    Graphite,
    /// Constant width. Clean notes, hand dimensions.
    Fineliner,
    /// Pressure and speed set width, sharp taper. Emphasis.
    Brush,
    /// Pencil in ochre: a proposal.
    Ochre,
    /// Thin, slight pressure. Notes to the team.
    BluePen,
    /// Pencil in clay red: corrections.
    RedPencil,
    /// Broad and translucent. Zones.
    Marker,
}

impl Medium {
    pub const ALL: [Medium; 7] = [
        Medium::Graphite,
        Medium::Fineliner,
        Medium::Brush,
        Medium::Ochre,
        Medium::BluePen,
        Medium::RedPencil,
        Medium::Marker,
    ];
}

/// One of three nib sizes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Size {
    Fine,
    #[default]
    Medium,
    Bold,
}

impl Size {
    pub fn factor(self) -> f64 {
        match self {
            Size::Fine => 0.55,
            Size::Medium => 1.0,
            Size::Bold => 1.9,
        }
    }
}

/// Where a stroke's pressure came from. A mouse or trackpad reports a constant, so its pressure is not stored and
/// the outline derives weight from speed instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pressure {
    Device,
    Simulated,
}

/// One input sample, stored as `[x, y, pressure, tilt_deg, t_ms]`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "[f64; 5]", into = "[f64; 5]")]
pub struct Sample {
    /// Position in sheet units.
    pub at: V2,
    /// 0..=1; ignored when the stroke's pressure is simulated.
    pub pressure: f64,
    /// Angle from upright, degrees (0 = upright pen).
    pub tilt_deg: f64,
    /// Time since the stroke started, ms.
    pub t_ms: f64,
}

impl From<[f64; 5]> for Sample {
    fn from([x, y, pressure, tilt_deg, t_ms]: [f64; 5]) -> Self {
        Self { at: V2::new(x, y), pressure, tilt_deg, t_ms }
    }
}

impl From<Sample> for [f64; 5] {
    fn from(s: Sample) -> Self {
        [s.at.x, s.at.y, s.pressure, s.tilt_deg, s.t_ms]
    }
}

/// A hand-drawn stroke: the raw samples as the device gave them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    pub pressure: Pressure,
    /// Sheet units per screen pixel when it was drawn, so a stroke drawn zoomed in stays fine.
    pub scale: f64,
    pub samples: Vec<Sample>,
}

/// A typed note, set in the hand font.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub text: String,
    /// Top-left corner, sheet units.
    pub at: V2,
    /// Font size, sheet units.
    pub em: f64,
    /// Width and height as the client measured them, sheet units.
    pub extent: V2,
}

/// What an item is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Body {
    Stroke(Stroke),
    Note(Note),
}

/// A similarity placing an item on its sheet: `p ↦ (a + ib)·p + t`, with points as complex numbers. Rotation and
/// scale without trigonometry; identity is `[1, 0, 0, 0]`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "[f64; 4]", into = "[f64; 4]")]
pub struct Place {
    pub a: f64,
    pub b: f64,
    pub t: V2,
}

impl Place {
    pub const IDENTITY: Place = Place { a: 1.0, b: 0.0, t: V2::new(0.0, 0.0) };

    pub fn translate(t: V2) -> Self {
        Self { t, ..Self::IDENTITY }
    }
    /// Uniform scale by `k` about `centre`.
    pub fn scale_about(k: f64, centre: V2) -> Self {
        Self { a: k, b: 0.0, t: centre.minus(centre.scale(k)) }
    }
    pub fn apply(&self, p: V2) -> V2 {
        V2::new(self.a * p.x - self.b * p.y + self.t.x, self.b * p.x + self.a * p.y + self.t.y)
    }
    /// The linear scale factor.
    pub fn scale(&self) -> f64 {
        V2::new(self.a, self.b).len()
    }
    /// `self` applied after `inner`.
    pub fn after(&self, inner: &Place) -> Place {
        Place { a: self.a * inner.a - self.b * inner.b, b: self.a * inner.b + self.b * inner.a, t: self.apply(inner.t) }
    }
    pub fn is_identity(&self) -> bool {
        *self == Self::IDENTITY
    }
}

impl Default for Place {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl From<[f64; 4]> for Place {
    fn from([a, b, x, y]: [f64; 4]) -> Self {
        Self { a, b, t: V2::new(x, y) }
    }
}

impl From<Place> for [f64; 4] {
    fn from(p: Place) -> Self {
        [p.a, p.b, p.t.x, p.t.y]
    }
}

/// A stroke or note on a sheet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub meta: Meta,
    pub medium: Medium,
    #[serde(default)]
    pub size: Size,
    #[serde(default, skip_serializing_if = "Place::is_identity")]
    pub place: Place,
    pub body: Body,
}

/// What a sheet lies on. Sheet units are those of the anchor: world units for a view, mm for a drawing sheet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "on", rename_all = "snake_case")]
pub enum Anchor {
    /// A loose page in the book.
    Page,
    /// A saved view (plan, section, camera), named by the engine.
    View { view: String },
    /// A drawing sheet; prints with it.
    DrawingSheet { sheet: String },
    /// A table, pinned to a cell range.
    Table { table: String, cells: String },
}

/// Paper is opaque; trace is the yellow roll laid over what is below.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SheetKind {
    Paper,
    Trace,
}

/// A sheet without its items: the part a rename or delete changes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SheetHead {
    pub meta: Meta,
    pub name: String,
    pub kind: SheetKind,
    pub anchor: Anchor,
}

/// A sheet and its items, kept sorted by (order key, id).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
    pub fn live(&self) -> impl Iterator<Item = &Item> {
        self.items.iter().filter(|i| !i.meta.deleted)
    }
    pub(crate) fn sort(&mut self) {
        self.items.sort_by(|a, b| (&a.meta.order, &a.meta.id).cmp(&(&b.meta.order, &b.meta.id)));
    }
}

/// A project's sketchbook.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Book {
    pub format: String,
    pub project: String,
    pub sheets: Vec<Sheet>,
}

impl Book {
    pub fn new(project: impl Into<String>) -> Self {
        Self { format: FORMAT.to_owned(), project: project.into(), sheets: Vec::new() }
    }
    pub fn sheet(&self, id: &SheetId) -> Option<&Sheet> {
        self.sheets.iter().find(|s| s.head.meta.id == id.0)
    }
    pub(crate) fn sheet_mut(&mut self, id: &SheetId) -> Option<&mut Sheet> {
        self.sheets.iter_mut().find(|s| s.head.meta.id == id.0)
    }
    pub(crate) fn sort(&mut self) {
        self.sheets.sort_by(|a, b| (&a.head.meta.order, &a.head.meta.id).cmp(&(&b.head.meta.order, &b.head.meta.id)));
        for s in &mut self.sheets {
            s.sort();
        }
    }
}
