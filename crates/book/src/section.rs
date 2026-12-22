//! Sections (S1b): figures that show the parts of the book cut by a plane. The sheet's own plane is the cutting plane, its x to
//! the right as the section is looked at and its y up. The book cannot cut a solid: an engine does, exactly, and
//! [`crate::edit::recut`] writes the lines it gives. They are ordinary drafted paths, so a page, a dimension and a file read
//! them as any other, whether an engine is at hand or not. No hand changes where they lie: the drawing of the parts does.

use crate::frame::Frame;
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::model::{self, Anchor, Body, Book, Item, ItemId, PartId, Sheet, SheetId};
use crate::placed;
use crate::{Point2, Vec2};
use ludwig_math::tol::Tol;
use ludwig_plane::path::Path;

/// What the view of a section's own sheet is called, before the sheet's id.
pub(crate) const SECTION: &str = "section:";
/// What the ids of the lines an engine cut begin with.
const CUT: &str = "cut/";

/// One closed line of a cut, in the section's own x and y.
#[derive(Clone, Debug, PartialEq)]
pub struct Loop {
    pub part: PartId,
    /// Which of the part's places, from 0.
    pub place: usize,
    pub path: Path,
}

/// All a section shows: every loop of the parts its plane meets.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    pub sheet: SheetId,
    pub loops: Vec<Loop>,
    /// Why the engine could not cut it. The section is empty then: an old line would look like a true one.
    pub why: Option<String>,
}

/// The anchor of a section that cuts along `frame`'s plane. It names its sheet, so a trace over it is no second section.
pub fn anchor(id: &SheetId, frame: Frame) -> Anchor {
    Anchor::View { view: format!("{SECTION}{}", id.0), frame }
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
    let own = |view: &str| view.strip_prefix(SECTION) == Some(&*sheet.head.meta.id);
    matches!(&sheet.head.anchor, Anchor::View { view, .. } if own(view)) && placed::is_figure(sheet)
}

/// The live sections, each with the plane it cuts by.
pub fn sections(book: &Book) -> impl Iterator<Item = (&Sheet, &Frame)> {
    let live = book.sheets.iter().filter(|s| !s.head.meta.deleted && is_section(s));
    live.filter_map(|s| if let Anchor::View { frame, .. } = &s.head.anchor { Some((s, frame)) } else { None })
}

/// Whether an engine made this line of a section.
pub fn is_cut(sheet: &Sheet, item: &Item) -> bool {
    item.meta.id.starts_with(CUT) && is_section(sheet)
}

/// The id of a loop: its part, the part's place, and which loop it is there. While the cut has the same loops they keep it.
pub(crate) fn id(l: &Loop, n: usize) -> ItemId {
    ItemId(format!("{CUT}{}/{}/{n}", l.part.0, l.place))
}

/// `{"sheet", "loops": [{"part", "place", "line"}], "why"}`, each line as a book writes it, so nothing is rounded between
/// the engine's module and the session's.
impl ToJson for Cut {
    fn write(&self, out: &mut Out) {
        out.obj().field("sheet", &self.sheet.0).field_if(!self.loops.is_empty(), "loops", &self.loops).field_if(
            self.why.is_some(),
            "why",
            &self.why,
        );
    }
}

impl FromJson for Cut {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { sheet: SheetId(f.req("sheet")?), loops: f.or("loops", Vec::new())?, why: f.opt("why")? })
    }
}

impl ToJson for Loop {
    fn write(&self, out: &mut Out) {
        let line = Body::Path(model::Path::new(self.path.clone(), 1.0));
        out.obj().field("part", &self.part.0).field("place", &self.place).field("line", &line);
    }
}

impl FromJson for Loop {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let Body::Path(line) = f.req("line")? else { return Err(Error::new("a cut is a path").in_field("line")) };
        Ok(Self { part: PartId(f.req("part")?), place: f.req::<u32>("place")? as usize, path: line.path })
    }
}
