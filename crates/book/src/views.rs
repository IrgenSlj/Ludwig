//! The views that nobody has to make, each said once for the session, the engine, the page and a program (V425): what it is
//! called, which way it looks, and what its drawing shows. Nothing else in the code names one (`qualify`, `views.rs`).

use crate::Vec2;
use crate::edit::Edit;
use crate::frame::Frame;
use crate::json::{Out, ToJson};
use crate::model::{Anchor, Book, Place, Rect, Sheet, SheetHead, SheetId, SheetKind};
use crate::placed::Seen;
use crate::refused::EditError;
use crate::section::{self, Shows, Side};
use ludwig_math::tol::Tol;

/// Which way a view looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    /// Square to one side of the model, or straight down on it as a plan is drawn: x to the right, y up.
    Side(Side),
    /// From the front left and above, parallel: lengths along each axis compare.
    Axonometric,
    /// From the same side, as a camera there sees it: how the page opens 3D.
    Perspective,
    /// Level, at a standing person's height, in perspective.
    EyeLevel,
}

impl From {
    /// Where the solids can be looked at from in 3D. A set-up of the window is kept with the number of one in here, so a new one
    /// goes to the end.
    pub const ALL: [Self; 6] = [
        Self::Side(Side::Top),
        Self::Side(Side::Front),
        Self::Side(Side::Right),
        Self::Axonometric,
        Self::Perspective,
        Self::EyeLevel,
    ];

    /// Degrees the eye stands round the upright axis from +x, and above the ground.
    pub const fn way(self) -> (f64, f64) {
        match self {
            Self::Side(Side::Top) => (-90.0, 90.0),
            Self::Side(Side::Front) => (-90.0, 0.0),
            Self::Side(Side::Back) => (90.0, 0.0),
            Self::Side(Side::Left) => (180.0, 0.0),
            Self::Side(Side::Right) => (0.0, 0.0),
            Self::Axonometric | Self::Perspective => (-120.0, 30.0),
            Self::EyeLevel => (-120.0, 0.0),
        }
    }

    /// Whether what is farther looks smaller.
    pub const fn perspective(self) -> bool {
        matches!(self, Self::Perspective | Self::EyeLevel)
    }
}

/// One view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View {
    /// What a program calls it.
    pub id: &'static str,
    pub name: &'static str,
    /// How it looks, where its name leaves that open.
    pub says: &'static str,
    pub from: From,
    /// What its drawing shows; none for one that is looked at in 3D alone.
    pub seen: Option<Seen>,
}

impl View {
    const fn new(id: &'static str, name: &'static str, from: From) -> Self {
        Self { id, name, says: "", from, seen: None }
    }

    const fn drawn(id: &'static str, name: &'static str, side: Side, seen: Seen) -> Self {
        Self { id, name, says: "", from: From::Side(side), seen: Some(seen) }
    }

    /// The side its drawing stands on and what that shows, where it has one.
    pub fn stands(&self) -> Option<(Side, Seen)> {
        match self.from {
            From::Side(side) => self.seen.map(|seen| (side, seen)),
            _ => None,
        }
    }

    /// Its drawing in this project, where that is there.
    pub fn of<'a>(&self, book: &'a Book) -> Option<&'a Sheet> {
        let (side, seen) = self.stands()?;
        let is = |h: &SheetHead| !h.meta.deleted && h.stands == Some(side) && h.shows.is_some_and(|s| s.seen == seen);
        book.sheets.iter().find(|s| is(&s.head))
    }

    /// What makes its drawing, with no solid in the project yet; nothing where it has none.
    pub fn made(&self, id: SheetId, name: String) -> Vec<Edit> {
        let Some((side, seen)) = self.stands() else { return Vec::new() };
        let add = Edit::AddView { id: id.clone(), name, frame: side.first(seen), shows: Shows::new(seen) };
        vec![add, Edit::StandView { sheet: id, side }]
    }

    /// Its number among the places that 3D is looked at from; a section is none of them.
    fn place(&self) -> Option<usize> {
        From::ALL.iter().position(|from| *from == self.from && self.seen != Some(Seen::Section))
    }
}

/// Seen from above: the one a new project opens on.
pub const TOP: &View = &VIEWS[0];

/// All of them, in the order of every list.
pub const VIEWS: &[View] = &[
    View::drawn("top", "Top", Side::Top, Seen::Plan),
    View::drawn("front", "Front", Side::Front, Seen::Elevation),
    View::drawn("back", "Back", Side::Back, Seen::Elevation),
    View::drawn("left", "Left", Side::Left, Seen::Elevation),
    View::drawn("right", "Right", Side::Right, Seen::Elevation),
    View::drawn("section_front", "Section, front", Side::Front, Seen::Section),
    View::drawn("section_right", "Section, right", Side::Right, Seen::Section),
    View {
        says: "From the front left and above, with parallel lines",
        ..View::new("axonometric", "Axonometric", From::Axonometric)
    },
    View {
        says: "From the front left and above, as a camera sees it",
        ..View::new("perspective", "Perspective", From::Perspective)
    },
    View::new("eye_level", "Eye level", From::EyeLevel),
];

/// Makes a drawing like any other of each view that a file has of them and that is none any more, as the sections from the back and the left
/// are, which show the other side of two that stay (2.52). It is there as it was, and the person's own.
pub(crate) fn let_go(book: &mut Book) {
    let one = |head: &SheetHead| {
        let is = head.stands.zip(head.shows.map(|shows| shows.seen));
        VIEWS.iter().any(|view| view.stands() == is)
    };
    book.sheets.iter_mut().filter(|s| s.head.stands.is_some() && !one(&s.head)).for_each(section::settle);
}

/// Puts each sketch over a drawing that the engine fills on that drawing's own 0,0. Sheets show together where their planes are equal, and one whose
/// origin lies elsewhere in the plane, as after a move of the model by another program, lay on empty paper (7.8). Each mark stays where it
/// is in the model. One that a solid is made from is left, as the solid counts from its origin.
pub(crate) fn lay_over(book: &mut Book) {
    let over = |head: &SheetHead| {
        let Anchor::View { frame, .. } = &head.anchor else { return None };
        if head.kind != SheetKind::Trace || book.parts.iter().any(|p| p.def.of.0 == head.meta.id) {
            return None;
        }
        let of = book.sheets.iter().find(|s| section::anchor(&s.id(), *frame) == head.anchor)?;
        let Anchor::View { frame: under, .. } = of.head.anchor else { return None };
        let (Frame::Plane { origin, u, v }, Frame::Plane { origin: to, u: a, v: b }) = (*frame, under) else {
            return None;
        };
        let by = origin - to;
        let level = u == a && v == b && by.dot(u.cross(v)).abs() <= Tol::RESOLUTION.mm();
        (level && *frame != under).then(|| (under, Vec2::new(by.dot(u), by.dot(v))))
    };
    let found: Vec<_> = book.sheets.iter().map(|s| over(&s.head)).collect();
    for (sheet, (frame, by)) in book.sheets.iter_mut().zip(found).filter_map(|(s, f)| Some((s, f?))) {
        let Anchor::View { frame: at, .. } = &mut sheet.head.anchor else { continue };
        *at = frame;
        if let Some(rect) = &mut sheet.head.rect {
            *rect = Rect { min: rect.min + by, max: rect.max + by };
        }
        if let Some(home) = &mut sheet.head.home {
            home.centre = home.centre + by;
        }
        for item in &mut sheet.items {
            item.place = Place::translate(by).after(&item.place);
        }
    }
}

/// Refuses what would make another view of the drawing of one of them: its name, its plane, its kind and its end are not for the
/// person to change, or a program (V434). What it looks like is.
pub fn free(head: &SheetHead) -> Result<(), EditError> {
    if head.stands.is_some() { Err(EditError::Fixed(head.name.clone())) } else { Ok(()) }
}

/// As the page reads it: `stands` and `seen` are those of the sheet that is its drawing.
impl ToJson for View {
    fn write(&self, out: &mut Out) {
        let (stands, place) = (self.stands().map(|(side, _)| side), self.place());
        out.obj()
            .field("id", &self.id)
            .field("name", &self.name)
            .field_if(!self.says.is_empty(), "says", &self.says)
            .field_if(self.seen.is_some(), "seen", &self.seen)
            .field_if(stands.is_some(), "stands", &stands)
            .field_if(place.is_some(), "place", &place);
    }
}
