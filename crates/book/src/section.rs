//! Sections (S1b): figures that show the parts of the book cut by a plane. The sheet's own plane is the cutting plane, its x to
//! the right as the section is looked at and its y up. The book cannot cut a solid: an engine does, exactly, and
//! [`crate::edit::recut`] writes the lines it gives. They are ordinary drafted paths, so a page, a dimension and a file read
//! them as any other, whether an engine is at hand or not. No hand changes where they lie: the drawing of the parts does.
//!
//! An elevation (K4) is a section that also shows what lies behind its plane: the lines that are seen, and those that are
//! hidden, each with the faces it lies between. A floor plan (X12) is the same, cut level and seen from above, without the lines
//! that are hidden. All three are one thing, a view (V155): its plane is where it is looked at from and where it cuts, and
//! [`Shows`] says what of the solids is drawn.

use crate::across;
use crate::card::joined;
use crate::frame::Frame;
use crate::json::Short;
use crate::json::{self, Error, Fields, FromJson, Obj, Out, ToJson, Value, names};
use crate::model::{self, Anchor, Body, Book, Item, PartId, PlaceId, Sheet, SheetHead, SheetId};
use crate::placed::{self, Seen};
use crate::refs::Curves;
use crate::veil::Laid;
use crate::{Point2, Point3, Vec2, Vec3};
use ludwig_math::sorted::{sort_by, sort_by_number};
use ludwig_math::tol::Tol;
use ludwig_plane::curve::Curve;
use ludwig_plane::path::Path;
use ludwig_plane::snap::On;

mod sent;

/// What the anchor of a view is called, before its sheet's id.
const VIEW: &str = "view:";
/// What it was called before 2026-12-24, when the name alone said what is drawn.
const OLD: [(&str, Seen); 3] = [("section:", Seen::Section), ("elevation:", Seen::Elevation), ("floor:", Seen::Plan)];
/// What the ids of what follows from an engine begin with: the lines of a cut, those seen behind it, and those hidden there.
const CUT: &str = "cut/";
const SEEN: &str = "seen/";
const HIDDEN: &str = "hidden/";
/// The hatches of what is cut.
const FILL: &str = "fill/";
/// The layer hidden lines go on, by its name, when the book has it: one tap shows or hides them all.
pub const HIDDEN_LAYER: &str = "Hidden lines";

/// What an engine draws on a sheet from the solids, cut along its plane and looked at there, x to the right and y up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shows {
    /// What it is called and listed as. It changes nothing that is drawn.
    pub seen: Seen,
    /// What lies behind the plane too, not only what is cut.
    pub beyond: bool,
    /// The lines hidden there as well.
    pub hidden: bool,
}

impl Shows {
    /// What a view shows until someone switches it: what lies beyond its cut, without the lines hidden there.
    pub const fn new(seen: Seen) -> Self {
        Self { seen, beyond: true, hidden: false }
    }
}

/// How far outside the solids an elevation that every project has stands, mm.
const BEFORE: f64 = 1000.0;

/// The side of the model that a view which every project has is seen from (V395): Top, four elevations, and sections through the
/// middle. Such a view has no place of its own: it stands by the solids that are seen, whatever is drawn on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Front,
    Back,
    Left,
    Right,
    Top,
}

names!(Side { Front: "front", Back: "back", Left: "left", Right: "right", Top: "top" });

impl Side {
    /// The plane its drawing is made on, before there are solids to stand by.
    pub fn first(self, seen: Seen) -> Frame {
        if self == Side::Top { Frame::plan(Point3::ORIGIN) } else { self.plane(seen, [Point3::ORIGIN; 2]) }
    }

    /// The plane that the heights on its drawing count from: through 0,0,0, as it sees that.
    pub fn zero(self) -> Frame {
        self.plane(Seen::Section, [Point3::ORIGIN; 2])
    }

    /// The plane from which it sees the solids, by the box round them. What is drawn has the model's own numbers, so only its depth
    /// follows them.
    pub fn plane(self, seen: Seen, [min, max]: [Point3; 2]) -> Frame {
        let [x, y, up] = [Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 0.0, 1.0)];
        let (u, v) = match self {
            Side::Front => (x, up),
            Side::Back => (-x, up),
            Side::Left => (-y, up),
            Side::Right => (y, up),
            Side::Top => (x, y),
        };
        let eye = u.cross(v);
        let (a, b) = (min.to_vec().dot(eye), max.to_vec().dot(eye));
        let deep = if seen == Seen::Section { (a + b) / 2.0 } else { a.max(b) + BEFORE };
        // No zero below zero.
        let tidy = |v: Vec3| Vec3::new(v.x + 0.0, v.y + 0.0, v.z + 0.0);
        Frame::Plane { origin: Point3::ORIGIN + tidy(eye * deep), u: tidy(u), v }
    }
}

/// What a view cuts, where it does: an elevation only looks on, and so does Top, which stands over all there is.
pub fn cuts(head: &SheetHead) -> Option<Shows> {
    head.shows.filter(|shows| shows.seen != Seen::Elevation && head.stands != Some(Side::Top))
}

/// The side `sheet` stands on while it goes with the solids: what is drawn on it has a height of its own, and no sheet lies over it. Else it
/// stays where it is, as one that was drawn on before there were heights does. Top lies on the ground for good and is looked at from over
/// all there is, so nothing holds it.
pub fn standing(book: &Book, sheet: &Sheet) -> Option<Side> {
    let Anchor::View { view, .. } = &sheet.head.anchor else { return None };
    let over = |s: &Sheet| {
        !s.head.meta.deleted
            && s.head.meta.id != sheet.head.meta.id
            && matches!(&s.head.anchor, Anchor::View { view: other, .. } if other == view)
    };
    let bare = || {
        sheet.live().all(|i| i.high.is_some() || is_cut(sheet, i) || across::is_line(sheet, i))
            && !book.sheets.iter().any(over)
    };
    sheet.head.stands.filter(|side| *side == Side::Top || bare())
}

/// One closed line of a cut, in the section's own x and y.
#[derive(Clone, Debug, PartialEq)]
pub struct Loop {
    pub part: PartId,
    pub place: PlaceId,
    pub path: Path,
}

/// One line of an elevation, or an arc, seen or hidden all along.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub part: PartId,
    pub place: PlaceId,
    /// What the faces it lies between are called, one of them where a round face turns away. They are in its id, so a line
    /// keeps what is measured on it while its faces are there.
    pub faces: Vec<String>,
    pub hidden: bool,
    /// How far before the plane of the view it lies, less than 0 behind it, where all of it lies as far.
    pub depth: Option<f64>,
    pub path: Path,
}

/// All a section shows: every loop of the parts its plane meets, and in an elevation what lies behind.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    pub sheet: SheetId,
    /// Where the view stands now, if its drawing goes with the solids ([`standing`]); none for Top.
    pub frame: Option<Frame>,
    pub loops: Vec<Loop>,
    pub lines: Vec<Line>,
    /// Why the engine could not cut it. The section is empty then: an old line would look like a true one.
    pub why: Option<String>,
}

/// The anchor of a view on `frame`'s plane. It names its sheet, as no other figure on that plane lies with it but a trace
/// over it.
pub fn anchor(id: &SheetId, frame: Frame) -> Anchor {
    Anchor::View { view: format!("{VIEW}{}", id.0), frame }
}

/// Whether an anchor of that name is a view's own.
pub(crate) fn own(view: &str) -> bool {
    view.starts_with(VIEW)
}

/// The anchor of the sheet `id` as an older file has it, under its name of today, and what that sheet shows: the same as a new
/// view of its kind.
pub(crate) fn of_old(anchor: Anchor, id: &str) -> (Anchor, Option<Shows>) {
    let Anchor::View { view, frame } = anchor else { return (anchor, None) };
    match OLD.iter().find_map(|(kind, shows)| Some((view.strip_prefix(kind)?, *shows))) {
        Some((of, seen)) => (self::anchor(&SheetId(of.into()), frame), (of == id).then_some(Shows::new(seen))),
        None => (Anchor::View { view, frame }, None),
    }
}

/// The plane that lies `height` mm over the plane of a figure, seen from the same side. `None` on a figure that is no plane.
pub fn level(on: &Frame, height: f64) -> Option<Frame> {
    let Frame::Plane { origin, u, v } = *on else { return None };
    let frame = Frame::Plane { origin: origin + u.cross(v) * height, u, v };
    frame.check().is_ok().then_some(frame)
}

/// The plane from which the heights of what is drawn on a sheet are measured: its own. A view that every project has goes with the solids, so
/// there it is the plane through 0,0,0 that is seen the same way. `None` on a page.
pub fn zero(sheet: &Sheet) -> Option<Frame> {
    let Anchor::View { frame: frame @ Frame::Plane { .. }, .. } = &sheet.head.anchor else { return None };
    match sheet.head.stands {
        Some(_) => level(frame, -off(sheet, frame)),
        None => Some(*frame),
    }
}

/// How high this plane of a drawing lies over the zero of it, seen the same way.
pub(crate) fn off(sheet: &Sheet, plane: &Frame) -> f64 {
    match *plane {
        Frame::Plane { origin, u, v } if sheet.head.stands.is_some() => origin.to_vec().dot(u.cross(v)),
        _ => 0.0,
    }
}

/// The height of what is drawn on a sheet and says none: on the zero of a view that goes with the solids, or on the plane of any other.
pub fn unsaid(sheet: &Sheet) -> Option<f64> {
    sheet.head.stands.map(|_| 0.0)
}

/// The plane an item of a sheet lies on in the model: so high over the zero of its drawing, or without a height the drawing's own, as
/// what was drawn before there were heights does. `None` on a page.
pub fn plane_of(sheet: &Sheet, item: &Item) -> Option<Frame> {
    match (item.high, &sheet.head.anchor) {
        (Some(high), _) => level(&zero(sheet)?, high),
        (None, Anchor::View { frame: frame @ Frame::Plane { .. }, .. }) => Some(*frame),
        _ => None,
    }
}

/// How high an item lies over the zero of its drawing, whether it says so or not. `None` on a page, and for a line of a solid or of another
/// drawing that goes away from the eye.
pub fn height(sheet: &Sheet, item: &Item) -> Option<f64> {
    if item.high.is_some() || is_behind(sheet, item) || across::is_line(sheet, item) {
        return item.high;
    }
    let Frame::Plane { origin, .. } = plane_of(sheet, item)? else { return None };
    zero(sheet)?.over(origin)
}

/// Whether an item lies so high over the zero of its drawing; where no height is said, as on a drawing that shows all of them, each does.
pub fn lies(sheet: &Sheet, item: &Item, high: Option<f64>) -> bool {
    high.is_none_or(|high| height(sheet, item).is_some_and(|lies| (lies - high).abs() <= Tol::RESOLUTION.mm()))
}

/// The heights over the zero of a drawing at which something lies that shows there, from the lowest up.
pub fn heights(book: &Book, sheet: &Sheet) -> Vec<f64> {
    let mut all: Vec<f64> =
        sheet.live().filter(|i| !book.passes(sheet.head.left_out(), i)).filter_map(|i| height(sheet, i)).collect();
    sort_by_number(&mut all, |high| *high);
    all.dedup_by(|next, last| *next - *last <= Tol::RESOLUTION.mm());
    all
}

/// How high what is seen at a place of a drawing lies over its zero, the nearest to the eye: a line that goes through it, or is bent round
/// it. `None` where nothing is that lies at one height.
pub fn height_at(book: &Book, sheet: &Sheet, at: Point2) -> Option<f64> {
    let tol = Tol::RESOLUTION;
    let there = |item: &Item| {
        let mut curves = Curves::default();
        curves.item(item, &Vec::new(), tol);
        let round = |c: &Curve| On::Centre { curve: () }.locate(|()| Some(c), None, tol);
        curves
            .iter()
            .any(|(_, c)| c.point_on(at, tol).is_some() || round(c).is_some_and(|m| m.distance(at) <= tol.mm()))
    };
    let mut nearest = None;
    for item in sheet.live().filter(|item| !book.passes(sheet.head.left_out(), item)) {
        let Some(high) = height(sheet, item) else { continue };
        if nearest.is_none_or(|n| high > n) && there(item) {
            nearest = Some(high);
        }
    }
    nearest
}

/// How high an item that says a height lies over the drawing's own plane, wherever its zero is.
fn over(sheet: &Sheet, item: &Item) -> Option<f64> {
    let Anchor::View { frame, .. } = &sheet.head.anchor else { return item.high };
    Some(item.high? - off(sheet, frame))
}

/// Makes of a view that every project has a drawing like any other, on the plane where it is: each thing on it lies where it did. For
/// what an engine is sent, and for a view of an older file that is none of them any more ([`crate::views`]).
pub fn settle(sheet: &mut Sheet) {
    let highs: Vec<_> = sheet.items.iter().map(|item| over(sheet, item)).collect();
    sheet.head.stands = None;
    for (item, high) in sheet.items.iter_mut().zip(highs) {
        item.high = high;
    }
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

/// Whether an engine fills the sheet.
pub fn follows(sheet: &Sheet) -> bool {
    sheet.head.shows.is_some() && placed::is_figure(sheet)
}

/// The live views an engine fills, each with its plane and what it shows.
pub fn views(book: &Book) -> impl Iterator<Item = (&Sheet, &Frame, Shows)> {
    let live = book.sheets.iter().filter(|s| !s.head.meta.deleted && follows(s));
    live.filter_map(|s| match &s.head.anchor {
        Anchor::View { frame, .. } => Some((s, frame, s.head.shows?)),
        _ => None,
    })
}

/// Whether this line of a section or an elevation, or this hatch, follows from what an engine cut.
pub fn is_cut(sheet: &Sheet, item: &Item) -> bool {
    is_of_cut(&item.meta.id) && follows(sheet)
}

/// Whether the line of a view that is called so is one.
pub(crate) fn is_of_cut(id: &str) -> bool {
    [CUT, SEEN, HIDDEN, FILL].iter().any(|kind| id.starts_with(kind))
}

/// The line of a view that a word of a book's text names, by itself or within the name of what stands for it elsewhere.
pub(crate) fn names_cut(word: &str) -> Option<&str> {
    let from = |end: usize, kind: &str| word.get(end.checked_sub(kind.len())?..).filter(|id| id.starts_with(kind));
    word.match_indices('/').find_map(|(at, _)| [CUT, SEEN, HIDDEN, FILL].iter().find_map(|kind| from(at + 1, kind)))
}

/// Whether it is a line that is hidden there.
pub fn hidden(sheet: &Sheet, item: &Item) -> bool {
    item.meta.id.starts_with(HIDDEN) && follows(sheet)
}

/// Whether it is a line of what an engine saw behind the plane of a view.
fn is_behind(sheet: &Sheet, item: &Item) -> bool {
    [SEEN, HIDDEN].iter().any(|kind| item.meta.id.starts_with(kind)) && follows(sheet)
}

/// What a line of a section, an elevation or a floor plan is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    Cut,
    Seen,
    Hidden,
}

/// `None` for a hatch, and for what follows from no engine.
pub(crate) fn role(item: &Item) -> Option<Role> {
    let roles = [(CUT, Role::Cut), (SEEN, Role::Seen), (HIDDEN, Role::Hidden)];
    roles.into_iter().find(|(kind, _)| item.meta.id.starts_with(kind)).map(|(_, role)| role)
}

/// The solid that a line or a hatch of a section, an elevation or a floor plan is of, at its place.
pub fn solid_of(sheet: &Sheet, item: &Item) -> Option<(PartId, PlaceId)> {
    solid(item).filter(|_| follows(sheet))
}

/// The same, by the item's id alone.
pub(crate) fn solid(item: &Item) -> Option<(PartId, PlaceId)> {
    let of = [CUT, SEEN, HIDDEN, FILL].iter().find_map(|kind| item.meta.id.strip_prefix(kind));
    let mut names = of?.split('/');
    Some((PartId(names.next()?.into()), PlaceId(names.next()?.parse().ok()?)))
}

/// The solids that a view has lines or hatches of, each once, in order.
pub(crate) fn solids(sheet: &Sheet) -> Vec<&str> {
    fn of(i: &Item) -> Option<&str> {
        [CUT, SEEN, HIDDEN, FILL].iter().find_map(|kind| i.meta.id.strip_prefix(kind))?.split('/').next()
    }
    let mut all: Vec<&str> = sheet.live().filter(|_| follows(sheet)).filter_map(of).collect();
    // The lines of one lie together.
    all.dedup();
    sort_by(&mut all, |a, b| a.cmp(b));
    all.dedup();
    all
}

/// What the ids of a loop begin with: its part and the part's place. Which loop it is there follows, so while the cut has the
/// same loops they keep their ids.
pub(crate) fn loop_id(l: &Loop) -> String {
    format!("{CUT}{}/{}", l.part.0, l.place.0)
}

/// What the ids of the hatches of a part at a place begin with.
pub(crate) fn fill_id(part: &PartId, place: PlaceId) -> String {
    format!("{FILL}{}/{}", part.0, place.0)
}

/// Whether a line or hatch of a section lies on its cut, and not behind it.
pub(crate) fn lies_on_cut(item: &Item) -> bool {
    is_fill(item) || cut_solid(item).is_some()
}

/// What the ids of all loops begin with that were cut from the same solid as this one; `None` for what is no such loop.
pub(crate) fn cut_solid(item: &Item) -> Option<&str> {
    let of = item.meta.id.strip_prefix(CUT)?;
    let (part, rest) = of.split_once('/')?;
    of.get(..part.len() + 1 + rest.find('/').unwrap_or(rest.len()))
}

/// Whether it is such a hatch.
pub(crate) fn is_fill(item: &Item) -> bool {
    item.meta.id.starts_with(FILL)
}

/// What the ids of an elevation's line begin with: whether it is hidden, its part and place, and its faces. A line that goes
/// from seen to hidden is another one, as it is drawn in another way.
pub(crate) fn line_id(l: &Line) -> String {
    format!("{}{}/{}/{}", if l.hidden { HIDDEN } else { SEEN }, l.part.0, l.place.0, joined(&l.faces, "+"))
}

names!(Seen { Plan: "plan", Section: "section", Elevation: "elevation" });

/// `{"seen", "beyond", "hidden"}`.
impl ToJson for Shows {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("seen", &self.seen).field_if(self.beyond, "beyond", &true).field_if(self.hidden, "hidden", &true);
    }
}

impl FromJson for Shows {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { seen: f.req("seen")?, beyond: f.or("beyond", false)?, hidden: f.or("hidden", false)? })
    }
}

/// `{"sheet", "frame", "loops": [{"part", "place", "line"}], "lines": [{"part", "place", "faces", "hidden", "depth", "line"}], "why"}`, each
/// line as a book writes it, so nothing is rounded between the engine's module and the session's.
impl ToJson for Cut {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("sheet", &self.sheet.0)
            .field_if(self.frame.is_some(), "frame", &self.frame)
            .field_if(!self.loops.is_empty(), "loops", &self.loops)
            .field_if(!self.lines.is_empty(), "lines", &self.lines)
            .field_if(self.why.is_some(), "why", &self.why);
    }
}

impl FromJson for Cut {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let (loops, lines) = (f.or("loops", Vec::new())?, f.or("lines", Vec::new())?);
        Ok(Self { sheet: SheetId(f.req("sheet")?), frame: f.opt("frame")?, loops, lines, why: f.opt("why")? })
    }
}

/// What is asked of a book beside its solids, in place of all its views.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asked {
    /// What lies at each of these.
    pub points: Vec<[f64; 3]>,
    /// Which other parts touch any of these solids.
    pub against: Vec<(PartId, PlaceId)>,
    /// What of each of these lines lies behind the solids, in the view it is of. Where there are any, nothing else is answered.
    pub lines: Vec<(SheetId, Laid)>,
    /// These views alone, cut, and where the others stand: no more is answered then either.
    pub views: Option<Vec<SheetId>>,
    /// How much work may go into them in one go ([`ludwig_math::effort::Effort`]); all it takes where none is said. One that is not done then is
    /// not among the [`Built::cuts`], and goes on when it is asked for again.
    pub effort: Option<u32>,
}

impl Asked {
    /// As it goes to another module, after the line that is the book: the points, then the solids and the lines, where there are any, as
    /// `{"parts": ["id", "id"], "places": [0, 2], "on": ["id"], "lines": [{"line", "high"}]}`, or as
    /// `{"views": ["id"], "effort": 9}`.
    pub fn lines(&self) -> String {
        let mut text = json::to_string(&self.points);
        if let Some(views) = &self.views {
            let mut out = Out::default();
            let views: Vec<&str> = views.iter().map(|id| &*id.0).collect();
            out.obj().field("views", &views).field_if(
                self.effort.is_some(),
                "effort",
                &self.effort.unwrap_or_default(),
            );
            text = format!("{text}\n{}", out.into_string());
        } else if !self.against.is_empty() || !self.lines.is_empty() {
            let (parts, places): (Vec<&str>, Vec<PlaceId>) = self.against.iter().map(|(p, n)| (&*p.0, *n)).unzip();
            let mut out = Out::default();
            let (on, lines): (Vec<&str>, Vec<&Laid>) = self.lines.iter().map(|(sheet, laid)| (&*sheet.0, laid)).unzip();
            out.obj().field("parts", &parts).field("places", &places).field("on", &on).field("lines", &lines);
            text = format!("{text}\n{}", out.into_string());
        }
        text
    }

    pub fn of_lines(text: &str) -> Result<Self, Error> {
        let (points, solids) = text.split_once('\n').map_or((text, None), |(points, solids)| (points, Some(solids)));
        let mut asked = Self { points: json::from_str(points)?, ..Self::default() };
        if let Some(solids) = solids {
            let solids = json::parse(solids)?;
            let f = Fields::of(&solids)?;
            asked.views = f.opt::<Vec<String>>("views")?.map(|views| views.into_iter().map(SheetId).collect());
            asked.effort = f.opt("effort")?;
            let parts = f.or::<Vec<String>>("parts", Vec::new())?.into_iter().map(PartId);
            asked.against = parts.zip(f.or::<Vec<PlaceId>>("places", Vec::new())?).collect();
            let on = f.or::<Vec<String>>("on", Vec::new())?.into_iter().map(SheetId);
            asked.lines = on.zip(f.or::<Vec<Laid>>("lines", Vec::new())?).collect();
        }
        Ok(asked)
    }
}

/// What an engine says of a book: its views, cut, and each part it has no solid for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Built {
    pub cuts: Vec<Cut>,
    pub left: Vec<Left>,
    pub solids: Vec<Bulk>,
    /// Contacts missing from this build, including joins inside other parts.
    pub apart: Vec<Apart>,
    /// For each point it was asked for, in that order.
    pub held: Vec<Held>,
    /// What stands against the solids it was asked about, in the book's order, and no more than [`Built::AGAINST`].
    pub against: Vec<PartId>,
    /// Each view that solids can hide lines on, with a number that is another once what it shows of them has changed.
    pub looks: Vec<(SheetId, u32)>,
    /// For each line it was asked about, its stretches that lie behind ([`crate::veil::Veil::away`]).
    pub behind: Vec<Vec<[f64; 2]>>,
    /// Where the views that were not asked for stand, those that go with the solids ([`Cut::frame`]).
    pub stands: Vec<(SheetId, Frame)>,
}

impl Built {
    /// More are not worth a program's reading.
    pub const AGAINST: usize = 8;
}

/// A part and the tool that missed it. Names can change or be shared.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Apart {
    pub part: PartId,
    pub tool: PartId,
}

impl ToJson for Apart {
    fn write(&self, out: &mut Out) {
        out.obj().field("part", &self.part.0).field("tool", &self.tool.0);
    }
}

impl FromJson for Apart {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { part: PartId(f.req("part")?), tool: PartId(f.req("tool")?) })
    }
}

/// What lies at a point of the project.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Held {
    /// The parts whose solid holds it.
    pub within: Vec<PartId>,
    /// Those that have it on a face, or so near one that it has no side.
    pub on: Vec<PartId>,
}

/// The solid of a part as it was built: what tells a wrong one from a right one (LC2).
#[derive(Clone, Debug, PartialEq)]
pub struct Bulk {
    pub part: PartId,
    /// Of one of its places, in cubic millimetres.
    pub volume: f64,
    /// All round one of its places, in square millimetres; None where only the volume is told.
    pub surface: Option<f64>,
    /// Round all its places in the space of the project: its lowest corner, then its highest. None where that is not known exactly.
    pub room: Option<[f64; 6]>,
    /// More than one where it was cut apart.
    pub pieces: u32,
}

/// A part that is in the book and stands nowhere, and why.
#[derive(Clone, Debug, PartialEq)]
pub struct Left {
    pub part: PartId,
    pub why: String,
}

impl From<Vec<Cut>> for Built {
    fn from(cuts: Vec<Cut>) -> Self {
        Self { cuts, ..Self::default() }
    }
}

impl ToJson for Built {
    fn write(&self, out: &mut Out) {
        Told(self, &self.cuts).write(out);
    }
}

/// The same with these for its cuts.
struct Told<'a>(&'a Built, &'a Vec<Cut>);

impl ToJson for Told<'_> {
    fn write(&self, out: &mut Out) {
        let Told(all, cuts) = *self;
        let mut o = out.obj();
        o.field("cuts", cuts).field_if(!all.left.is_empty(), "left", &all.left);
        o.field_if(!all.solids.is_empty(), "solids", &all.solids);
        o.field_if(!all.apart.is_empty(), "apart", &all.apart);
        o.field_if(!all.held.is_empty(), "held", &all.held);
        let against: Vec<&str> = all.against.iter().map(|id| &*id.0).collect();
        o.field_if(!against.is_empty(), "against", &against);
        let (on, looks): (Vec<&str>, Vec<u32>) = all.looks.iter().map(|(sheet, look)| (&*sheet.0, *look)).unzip();
        o.field_if(!on.is_empty(), "on", &on).field_if(!on.is_empty(), "looks", &looks);
        o.field_if(!all.behind.is_empty(), "behind", &all.behind);
        let (stand, frames): (Vec<&str>, Vec<&Frame>) = all.stands.iter().map(|(id, frame)| (&*id.0, frame)).unzip();
        o.field_if(!stand.is_empty(), "stand", &stand).field_if(!stand.is_empty(), "frames", &frames);
    }
}

impl FromJson for Built {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let (left, solids, held) = (f.or("left", Vec::new())?, f.or("solids", Vec::new())?, f.or("held", Vec::new())?);
        let against = f.or::<Vec<String>>("against", Vec::new())?.into_iter().map(PartId).collect();
        let on = f.or::<Vec<String>>("on", Vec::new())?.into_iter().map(SheetId);
        let looks = on.zip(f.or::<Vec<u32>>("looks", Vec::new())?).collect();
        let (cuts, apart, behind) = (f.req("cuts")?, f.or("apart", Vec::new())?, f.or("behind", Vec::new())?);
        let stand = f.or::<Vec<String>>("stand", Vec::new())?.into_iter().map(SheetId);
        let stands = stand.zip(f.or::<Vec<Frame>>("frames", Vec::new())?).collect();
        Ok(Self { cuts, left, solids, held, against, looks, behind, apart, stands })
    }
}

impl ToJson for Held {
    fn write(&self, out: &mut Out) {
        let ids = |all: &[PartId]| -> Vec<String> { all.iter().map(|id| id.0.clone()).collect() };
        out.obj().field("within", &ids(&self.within)).field("on", &ids(&self.on));
    }
}

impl FromJson for Held {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let ids = |key| Ok::<_, Error>(f.req::<Vec<String>>(key)?.into_iter().map(PartId).collect());
        Ok(Self { within: ids("within")?, on: ids("on")? })
    }
}

impl ToJson for Left {
    fn write(&self, out: &mut Out) {
        out.obj().field("part", &self.part.0).field("why", &self.why);
    }
}

impl FromJson for Left {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { part: PartId(f.req("part")?), why: f.req("why")? })
    }
}

impl Bulk {
    /// What was measured, in an object that says whose it is.
    pub fn told(&self, o: &mut Obj) {
        o.field("volume", &Short(self.volume))
            .field_if(self.surface.is_some(), "surface", &self.surface.map(Short))
            .field_if(self.room.is_some(), "box", &self.room.map(|r| r.map(Short)))
            .field_if(self.pieces > 1, "pieces", &self.pieces);
    }
}

impl ToJson for Bulk {
    fn write(&self, out: &mut Out) {
        self.told(out.obj().field("part", &self.part.0));
    }
}

impl FromJson for Bulk {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let (part, volume) = (PartId(f.req("part")?), f.req("volume")?);
        let (surface, room) = (f.opt("surface")?, f.opt("box")?);
        Ok(Self { part, volume, surface, room, pieces: f.or("pieces", 1)? })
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
            .field_if(self.depth.is_some(), "depth", &self.depth)
            .field("line", &body(&self.path));
    }
}

impl FromJson for Line {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let (part, place) = (PartId(f.req("part")?), f.req("place")?);
        let (faces, hidden, depth) = (f.req("faces")?, f.or("hidden", false)?, f.opt("depth")?);
        Ok(Self { part, place, faces, hidden, depth, path: path(&f)? })
    }
}

impl FromJson for Loop {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { part: PartId(f.req("part")?), place: f.req("place")?, path: path(&f)? })
    }
}
