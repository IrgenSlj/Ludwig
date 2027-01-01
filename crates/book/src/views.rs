//! The views that nobody has to make, each said once for the session, the engine, the page and a program (V425): what it is
//! called, which way it looks, and what its drawing shows. Nothing else in the code names one (`qualify`, `views.rs`).

use crate::json::{Out, ToJson};
use crate::model::SheetHead;
use crate::placed::Seen;
use crate::refused::EditError;
use crate::section::Side;

/// Which way a view looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    /// Straight down, as a plan is drawn: x to the right, y up.
    Top,
    /// Level, square to one side of the model.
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
        Self::Top,
        Self::Side(Side::Front),
        Self::Side(Side::Right),
        Self::Axonometric,
        Self::Perspective,
        Self::EyeLevel,
    ];

    /// Degrees the eye stands round the upright axis from +x, and above the ground.
    pub const fn way(self) -> (f64, f64) {
        match self {
            Self::Top => (-90.0, 90.0),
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

    /// Its number among the places that 3D is looked at from; a section is none of them.
    fn place(&self) -> Option<usize> {
        From::ALL.iter().position(|from| *from == self.from && self.seen != Some(Seen::Section))
    }
}

/// All of them, in the order of every list.
pub const VIEWS: &[View] = &[
    View::new("top", "Top", From::Top),
    View::drawn("front", "Front", Side::Front, Seen::Elevation),
    View::drawn("back", "Back", Side::Back, Seen::Elevation),
    View::drawn("left", "Left", Side::Left, Seen::Elevation),
    View::drawn("right", "Right", Side::Right, Seen::Elevation),
    View::drawn("section_front", "Section, front", Side::Front, Seen::Section),
    View::drawn("section_back", "Section, back", Side::Back, Seen::Section),
    View::drawn("section_left", "Section, left", Side::Left, Seen::Section),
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
