//! Sections (S1b): figures that show the parts of the book cut by a plane. The sheet's own plane is the cutting plane, its x to
//! the right as the section is looked at and its y up. The book cannot cut a solid: an engine does, exactly, and
//! [`crate::edit::recut`] writes the lines it gives. They are ordinary drafted paths, so a page, a dimension and a file read
//! them as any other, whether an engine is at hand or not. No hand changes where they lie: the drawing of the parts does.
//!
//! An elevation (K4) is a section that also shows what lies behind its plane: the lines that are seen, and those that are
//! hidden, each with the faces it lies between. A floor plan (X12) is the same, cut level and seen from above, without the lines
//! that are hidden.

use crate::frame::Frame;
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::model::{self, Anchor, Body, Book, Item, PartId, Sheet, SheetId};
use crate::placed;
use crate::{Point2, Vec2};
use ludwig_math::tol::Tol;
use ludwig_plane::path::Path;

/// What the view of a section's own sheet is called, before the sheet's id.
const SECTION: &str = "section:";
/// The same for an elevation.
const ELEVATION: &str = "elevation:";
/// The same for a floor plan. The plan that is drawn is called `plan`.
const FLOOR: &str = "floor:";
/// What the ids of the lines an engine made begin with: those of a cut, those seen behind it, and those hidden there.
const CUT: &str = "cut/";
const SEEN: &str = "seen/";
const HIDDEN: &str = "hidden/";
/// The layer hidden lines go on, by its name, when the book has it: one tap shows or hides them all.
pub const HIDDEN_LAYER: &str = "Hidden lines";

/// One closed line of a cut, in the section's own x and y.
#[derive(Clone, Debug, PartialEq)]
pub struct Loop {
    pub part: PartId,
    /// Which of the part's places, from 0.
    pub place: usize,
    pub path: Path,
}

/// One line of an elevation, or an arc, seen or hidden all along.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub part: PartId,
    pub place: usize,
    /// What the faces it lies between are called, one of them where a round face turns away. They are in its id, so a line
    /// keeps what is measured on it while its faces are there.
    pub faces: Vec<String>,
    pub hidden: bool,
    pub path: Path,
}

/// All a section shows: every loop of the parts its plane meets, and in an elevation what lies behind.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    pub sheet: SheetId,
    pub loops: Vec<Loop>,
    pub lines: Vec<Line>,
    /// Why the engine could not cut it. The section is empty then: an old line would look like a true one.
    pub why: Option<String>,
}

/// The anchor of a section that cuts along `frame`'s plane. It names its sheet, so a trace over it is no second section.
pub fn anchor(id: &SheetId, frame: Frame) -> Anchor {
    Anchor::View { view: format!("{SECTION}{}", id.0), frame }
}

/// The anchor of an elevation, seen on `frame`'s plane.
pub fn elevation(id: &SheetId, frame: Frame) -> Anchor {
    Anchor::View { view: format!("{ELEVATION}{}", id.0), frame }
}

/// The anchor of a floor plan, cut along `frame`'s plane.
pub fn plan(id: &SheetId, frame: Frame) -> Anchor {
    Anchor::View { view: format!("{FLOOR}{}", id.0), frame }
}

/// Whether the view is a section's, an elevation's or a floor plan's own.
pub(crate) fn own(view: &str) -> bool {
    [SECTION, ELEVATION, FLOOR].iter().any(|kind| view.starts_with(kind))
}

/// The plane that lies `height` mm over the plane of a figure, seen from the same side. `None` on a figure that is no plane.
pub fn level(on: &Frame, height: f64) -> Option<Frame> {
    let Frame::Plane { origin, u, v } = *on else { return None };
    let frame = Frame::Plane { origin: origin + u.cross(v) * height, u, v };
    frame.check().is_ok().then_some(frame)
}

/// The plane that stands upright on the plane of a figure along the line from `a` to `b`: x runs from `a` towards `b`, y the
/// way the figure is seen from, and it is looked at from the right of the line, so it shows what lies to its left. `None`
/// for a line without a length, or on a figure that is no plane.
pub fn upright(on: &Frame, a: Point2, b: Point2) -> Option<Frame> {
    let Frame::Plane { u, v, .. } = *on else { return None };
    let along = b - a;
    if !(along.length().is_finite() && along.length() > Tol::RESOLUTION.mm()) {
        return None;
    }
    let along = Vec2::new(along.x / along.length(), along.y / along.length());
    let frame = Frame::Plane { origin: on.to_world(a)?, u: u * along.x + v * along.y, v: u.cross(v) };
    frame.check().is_ok().then_some(frame)
}

/// Whether the sheet is a section.
pub fn is_section(sheet: &Sheet) -> bool {
    is_own(sheet, SECTION)
}

/// Whether the sheet is an elevation of the parts, not one that was drawn.
pub fn is_elevation(sheet: &Sheet) -> bool {
    is_own(sheet, ELEVATION)
}

fn is_own(sheet: &Sheet, kind: &str) -> bool {
    let own = |view: &str| view.strip_prefix(kind) == Some(&*sheet.head.meta.id);
    matches!(&sheet.head.anchor, Anchor::View { view, .. } if own(view)) && placed::is_figure(sheet)
}

/// Whether the sheet is a floor plan of the parts, not one that was drawn.
pub fn is_plan(sheet: &Sheet) -> bool {
    is_own(sheet, FLOOR)
}

/// Whether an engine fills the sheet.
pub fn follows(sheet: &Sheet) -> bool {
    is_section(sheet) || is_elevation(sheet) || is_plan(sheet)
}

/// The live sections, elevations and floor plans, each with its plane.
pub fn sections(book: &Book) -> impl Iterator<Item = (&Sheet, &Frame)> {
    let live = book.sheets.iter().filter(|s| !s.head.meta.deleted && follows(s));
    live.filter_map(|s| if let Anchor::View { frame, .. } = &s.head.anchor { Some((s, frame)) } else { None })
}

/// Whether an engine made this line of a section or an elevation.
pub fn is_cut(sheet: &Sheet, item: &Item) -> bool {
    [CUT, SEEN, HIDDEN].iter().any(|kind| item.meta.id.starts_with(kind)) && follows(sheet)
}

/// What the ids of a loop begin with: its part and the part's place. Which loop it is there follows, so while the cut has the
/// same loops they keep their ids.
pub(crate) fn loop_id(l: &Loop) -> String {
    format!("{CUT}{}/{}", l.part.0, l.place)
}

/// What the ids of an elevation's line begin with: whether it is hidden, its part and place, and its faces. A line that goes
/// from seen to hidden is another one, as it is drawn in another way.
pub(crate) fn line_id(l: &Line) -> String {
    format!("{}{}/{}/{}", if l.hidden { HIDDEN } else { SEEN }, l.part.0, l.place, l.faces.join("+"))
}

/// `{"sheet", "loops": [{"part", "place", "line"}], "lines": [{"part", "place", "faces", "hidden", "line"}], "why"}`, each
/// line as a book writes it, so nothing is rounded between the engine's module and the session's.
impl ToJson for Cut {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("sheet", &self.sheet.0)
            .field_if(!self.loops.is_empty(), "loops", &self.loops)
            .field_if(!self.lines.is_empty(), "lines", &self.lines)
            .field_if(self.why.is_some(), "why", &self.why);
    }
}

impl FromJson for Cut {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let (loops, lines) = (f.or("loops", Vec::new())?, f.or("lines", Vec::new())?);
        Ok(Self { sheet: SheetId(f.req("sheet")?), loops, lines, why: f.opt("why")? })
    }
}

impl ToJson for Loop {
    fn write(&self, out: &mut Out) {
        out.obj().field("part", &self.part.0).field("place", &self.place).field("line", &body(&self.path));
    }
}

fn body(path: &Path) -> Body {
    Body::Path(model::Path::new(path.clone(), 1.0))
}

fn path(f: &Fields) -> Result<Path, Error> {
    let Body::Path(line) = f.req("line")? else { return Err(Error::new("a cut is a path").in_field("line")) };
    Ok(line.path)
}

impl ToJson for Line {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("part", &self.part.0)
            .field("place", &self.place)
            .field("faces", &self.faces)
            .field_if(self.hidden, "hidden", &self.hidden)
            .field("line", &body(&self.path));
    }
}

impl FromJson for Line {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let (part, place) = (PartId(f.req("part")?), f.req::<u32>("place")? as usize);
        Ok(Self { part, place, faces: f.req("faces")?, hidden: f.or("hidden", false)?, path: path(&f)? })
    }
}

impl FromJson for Loop {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { part: PartId(f.req("part")?), place: f.req::<u32>("place")? as usize, path: path(&f)? })
    }
}
