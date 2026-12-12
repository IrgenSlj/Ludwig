//! The tool catalogue: the pad's binding of the command table (`ludwig_ops::table`) to its rail.
//!
//! An entry binds one command row to a group, a state machine and maybe a medium; the row says what the command
//! is (id, name, lifecycle, keys, what it needs), the entry how the pad offers it. The catalogue is data plus one
//! factory ([`Entry::make`]); nothing else switches on tool ids. A variant is an entry bound to its command under an
//! id of its own: "circle_eraser" is the erase command cutting what a circle covers. Colours and hatch patterns are
//! values on the rail, not entries: one pencil draws in every colour (E4), one hatch key lays every pattern (H5).
//! Group buttons show the group's last used entry; positions inside a group never change with use. Each kind names
//! the style controls it reads ([`Kind::controls`]), and the client shows only those. An instrument's entry is an
//! aid, not a tool: picking it lays the instrument on the desk, and the tool in hand stays.

use super::{
    CIRCLE_PX, Compass, Dimensioner, Erase, Eraser, Framer, Freehand, Hand, Hatcher, Matcher, Polyline, Select, Style,
    Sweep, Sweeper, Tool, Writer, em_px,
};
use crate::instrument;
use crate::json::names;
use crate::media;
use crate::paint::HATCH_PX;
use crate::pen::Medium;
use ludwig_ops::CommandSpec;
use ludwig_ops::table::{pad as p, shared as s};

/// The group buttons, in the order they are shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    /// Select and arrange, the hand, the free line.
    Sketch,
    /// Drawing media.
    Draw,
    /// The ways of erasing.
    Erase,
    /// Instruments and measures.
    Tools,
    /// Section liners, washes, screen tones.
    Hatch,
    /// Text and sticky notes.
    Notes,
    /// The sheet's own: its paper by hand. Not on the rail; its keys sit in the sheet's settings.
    Sheet,
}

names!(Group {
    Sketch: "sketch",
    Draw: "draw",
    Erase: "erase",
    Tools: "tools",
    Hatch: "hatch",
    Notes: "notes",
    Sheet: "sheet",
});

impl Group {
    /// The groups the rail shows, in its order.
    pub const RAIL: [Group; 6] = [Group::Sketch, Group::Draw, Group::Erase, Group::Tools, Group::Hatch, Group::Notes];

    /// The name the client shows.
    pub fn label(self) -> &'static str {
        match self {
            Group::Sketch => "Sketch",
            Group::Draw => "Draw",
            Group::Erase => "Erase",
            Group::Tools => "Tools",
            Group::Hatch => "Hatch",
            Group::Notes => "Notes",
            Group::Sheet => "Sheet",
        }
    }

    /// The entries of the group, in their fixed order.
    pub fn entries(self) -> impl Iterator<Item = &'static Entry> {
        ENTRIES.iter().filter(move |e| e.group == self)
    }
}

/// A style control the client shows beside the tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Size,
    Dash,
    Colour,
    Pattern,
    /// A sticky note's paper.
    Paper,
    /// The circle eraser's size.
    Radius,
    /// How see-through the marks are (C6).
    Opacity,
    /// A hatch's outline: none or a colour; its key carries the swap with the fill (H10).
    Outline,
}

names!(Control {
    Size: "size",
    Dash: "dash",
    Colour: "colour",
    Pattern: "pattern",
    Paper: "paper",
    Radius: "radius",
    Opacity: "opacity",
    Outline: "outline",
});

/// Which state machine an entry runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Select,
    /// Match properties: takes one item's style and gives it to others (H6).
    Match,
    Hand,
    Freehand,
    Polyline,
    Erase(Erase),
    Hatch,
    /// The hatch command's sweeping ways: the regions a circle or a window takes (H8).
    Sweep(Sweep),
    Text,
    Sticky,
    /// A plain dimension: its number the length where the sheet is to scale, else typed (G4).
    Dimension,
    Compass,
    /// The sheet's paper by hand.
    Paper,
    /// Lays an instrument on the desk and keeps the tool in hand.
    Desk(instrument::Kind),
}

impl Kind {
    /// The style controls this kind reads, in the order they are shown.
    pub fn controls(self) -> &'static [Control] {
        match self {
            Kind::Select | Kind::Match | Kind::Hand | Kind::Paper | Kind::Desk(_) => &[],
            Kind::Erase(Erase::Circle) => &[Control::Radius],
            Kind::Erase(_) => &[],
            Kind::Freehand | Kind::Polyline | Kind::Compass => {
                &[Control::Size, Control::Opacity, Control::Dash, Control::Colour]
            }
            Kind::Hatch | Kind::Sweep(Sweep::Window) => {
                &[Control::Pattern, Control::Size, Control::Opacity, Control::Colour, Control::Outline]
            }
            Kind::Sweep(Sweep::Circle) => {
                &[Control::Pattern, Control::Radius, Control::Size, Control::Opacity, Control::Colour, Control::Outline]
            }
            Kind::Text | Kind::Dimension => &[Control::Size, Control::Colour],
            Kind::Sticky => &[Control::Paper, Control::Size, Control::Colour],
        }
    }

    /// The size control the kind reads, if any, and what its size draws, screen px at the zoom it is drawn at: a
    /// line's width at half pressure, a hatch line's, a note's letters, the eraser's circle across.
    pub fn sized(self, style: &Style) -> Option<(Control, f64)> {
        let size = style.pen.size;
        let px = match self {
            Kind::Freehand | Kind::Polyline | Kind::Compass => media::of(style.pen.medium).nib_px() * size.factor(),
            Kind::Hatch | Kind::Sweep(Sweep::Window) => HATCH_PX * size.factor(),
            Kind::Text | Kind::Sticky | Kind::Dimension => em_px(size),
            Kind::Erase(Erase::Circle) | Kind::Sweep(Sweep::Circle) => {
                return Some((Control::Radius, CIRCLE_PX * style.radius.factor()));
            }
            _ => return None,
        };
        Some((Control::Size, px))
    }

    /// What a sample of the kind's size shows: a line (`Some`, and whether it takes the pen's dash), or a spot.
    pub fn sample_line(self) -> Option<bool> {
        match self {
            Kind::Freehand | Kind::Polyline | Kind::Compass => Some(true),
            Kind::Hatch | Kind::Sweep(Sweep::Window) => Some(false),
            _ => None,
        }
    }
}

/// One tool on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    /// Stable id, used by commands and settings: the command's own, or the preset's.
    pub id: &'static str,
    /// The command this entry offers.
    pub cmd: &'static CommandSpec,
    pub group: Group,
    /// The command's name, or the variant's.
    pub name: &'static str,
    pub kind: Kind,
    /// The medium picking this entry sets; `None` keeps the current one. The colour stays: it is a value.
    pub medium: Option<Medium>,
}

impl Entry {
    /// The style after picking this entry.
    pub fn preset(&self, mut style: Style) -> Style {
        if let Some(m) = self.medium {
            style.pen.medium = m;
        }
        style
    }

    /// The factory: a fresh tool for this entry, or `None` for an aid on the desk.
    pub fn make(&self) -> Option<Box<dyn Tool>> {
        Some(match self.kind {
            Kind::Select => Box::new(Select::new()),
            Kind::Match => Box::new(Matcher::new()),
            Kind::Hand => Box::new(Hand::new()),
            Kind::Freehand => Box::new(Freehand::new()),
            Kind::Polyline => Box::new(Polyline::new()),
            Kind::Erase(way) => Box::new(Eraser::new(way)),
            Kind::Hatch => Box::new(Hatcher::new()),
            Kind::Sweep(way) => Box::new(Sweeper::new(way)),
            Kind::Text => Box::new(Writer::new(false)),
            Kind::Sticky => Box::new(Writer::new(true)),
            Kind::Dimension => Box::new(Dimensioner::new()),
            Kind::Compass => Box::new(Compass::new()),
            Kind::Paper => Box::new(Framer::new()),
            Kind::Desk(_) => return None,
        })
    }

    /// The instrument this entry lays on the desk.
    pub fn aid(&self) -> Option<instrument::Kind> {
        match self.kind {
            Kind::Desk(a) => Some(a),
            _ => None,
        }
    }
}

const fn tool(cmd: &'static CommandSpec, group: Group, kind: Kind) -> Entry {
    Entry { id: cmd.id, cmd, group, name: cmd.name, kind, medium: None }
}

const fn medium(cmd: &'static CommandSpec, m: Medium) -> Entry {
    Entry { medium: Some(m), ..tool(cmd, Group::Draw, Kind::Freehand) }
}

/// A way of erasing on the erase command, under an id of its own.
const fn erase(id: &'static str, name: &'static str, way: Erase) -> Entry {
    Entry { id, name, ..tool(&p::ERASER, Group::Erase, Kind::Erase(way)) }
}

/// A way of hatching on the hatch command, under an id of its own.
const fn sweep(id: &'static str, name: &'static str, way: Sweep) -> Entry {
    Entry { id, name, ..tool(&s::HATCH, Group::Hatch, Kind::Sweep(way)) }
}

const fn lay(cmd: &'static CommandSpec, k: instrument::Kind) -> Entry {
    tool(cmd, Group::Tools, Kind::Desk(k))
}

/// Every entry, grouped, in display order.
pub static ENTRIES: [Entry; 29] = [
    tool(&p::FREE, Group::Sketch, Kind::Freehand),
    tool(&s::LINE, Group::Sketch, Kind::Polyline),
    tool(&s::PAN, Group::Sketch, Kind::Hand),
    tool(&s::SELECT, Group::Sketch, Kind::Select),
    tool(&s::MATCH, Group::Sketch, Kind::Match),
    medium(&p::PENCIL, Medium::Pencil),
    medium(&p::PEN, Medium::Pen),
    medium(&p::INK, Medium::TechnicalPen),
    medium(&p::BRUSH, Medium::Brush),
    medium(&p::MARKER, Medium::Marker),
    tool(&p::ERASER, Group::Erase, Kind::Erase(Erase::Item)),
    erase("circle_eraser", "Circle eraser", Erase::Circle),
    erase("window_eraser", "Window eraser", Erase::Window),
    lay(&p::RULE, instrument::Kind::Rule),
    lay(&p::SQUARE45, instrument::Kind::Square45),
    lay(&p::SQUARE60, instrument::Kind::Square60),
    lay(&p::HEAD, instrument::Kind::Head),
    lay(&p::PROTRACTOR, instrument::Kind::Protractor),
    lay(&p::TEMPLATE, instrument::Kind::Template),
    lay(&p::GLASSES, instrument::Kind::Glasses),
    lay(&p::COCKTAIL, instrument::Kind::Cocktail),
    tool(&p::COMPASS, Group::Tools, Kind::Compass),
    tool(&s::DIMENSION, Group::Tools, Kind::Dimension),
    tool(&s::HATCH, Group::Hatch, Kind::Hatch),
    sweep("circle_hatch", "Circle hatch", Sweep::Circle),
    sweep("window_hatch", "Window hatch", Sweep::Window),
    tool(&s::TEXT, Group::Notes, Kind::Text),
    tool(&p::STICKY, Group::Notes, Kind::Sticky),
    tool(&s::EDIT_PAPER, Group::Sheet, Kind::Paper),
];

/// The entry with this id.
pub fn find(id: &str) -> Option<&'static Entry> {
    ENTRIES.iter().find(|e| e.id == id)
}

/// The entry that lays this instrument command.
pub fn of_aid(cmd: &CommandSpec) -> Option<&'static Entry> {
    ENTRIES.iter().find(|e| e.cmd == cmd && e.aid().is_some())
}

/// The entry a pad starts with.
pub fn first() -> &'static Entry {
    find(p::PENCIL.id).unwrap_or(&ENTRIES[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_groups_contiguous() {
        for (i, a) in ENTRIES.iter().enumerate() {
            assert!(ENTRIES[i + 1..].iter().all(|b| b.id != a.id), "{}", a.id);
        }
        let order: Vec<Group> = ENTRIES.iter().map(|e| e.group).collect();
        assert!(order.windows(2).all(|w| w[0] <= w[1]), "entries are listed group by group");
        assert_eq!(find("pencil"), Some(first()));
        assert!(ENTRIES.iter().all(|e| e.make().is_some() != e.aid().is_some()), "an entry is a tool or an aid");
    }

    /// An entry has its command's id unless it is a variant of its command's own entry, and its kind runs the
    /// command's lifecycle.
    #[test]
    fn entries_bind_their_commands() {
        use ludwig_ops::Life;
        for e in &ENTRIES {
            let own = ENTRIES.iter().find(|o| o.id == e.cmd.id);
            let variant = own.is_some_and(|o| o.kind != e.kind && o.group == e.group);
            assert!(e.id == e.cmd.id || variant, "{} is bound to {} but is no variant", e.id, e.cmd.id);
            assert!(e.name == e.cmd.name || e.id != e.cmd.id, "{} renames its command", e.id);
            let life = if e.aid().is_some() { Life::Aid } else { Life::Tool };
            assert_eq!(e.cmd.life, life, "{}", e.id);
        }
    }
}
