//! The tool catalogue: every tool the pad offers, its group, and how to make it.
//!
//! The catalogue is data plus one factory ([`Entry::make`]); nothing else switches on tool ids. A preset is an
//! entry with a medium or a pattern: picking "pencil" is the freehand tool with graphite, "wash" the fill tool
//! laying a solid tint. Group buttons show the group's last used entry; positions inside a group never change with
//! use. Each kind names the style controls it reads ([`Kind::controls`]), and the client shows only those.

use serde::Serialize;

use super::{Eraser, Filler, Freehand, Hand, Measure, Polyline, Select, Style, Tool, Writer};
use crate::fill::Pattern;
use crate::pen::Medium;

/// The group buttons, in the order they are shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    /// Select and arrange, the hand, the free line.
    Sketch,
    /// Drawing media and the eraser.
    Draw,
    /// Instruments and measures.
    Tools,
    /// Section liners, washes, screen tones.
    Fill,
    /// Text and sticky notes.
    Notes,
}

impl Group {
    pub const ALL: [Group; 5] = [Group::Sketch, Group::Draw, Group::Tools, Group::Fill, Group::Notes];

    pub fn name(self) -> &'static str {
        match self {
            Group::Sketch => "Sketch",
            Group::Draw => "Draw",
            Group::Tools => "Tools",
            Group::Fill => "Fill",
            Group::Notes => "Notes",
        }
    }

    /// The entries of the group, in their fixed order.
    pub fn entries(self) -> impl Iterator<Item = &'static Entry> {
        ENTRIES.iter().filter(move |e| e.group == self)
    }
}

/// A style control the client shows beside the tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Control {
    Size,
    Dash,
    Colour,
    Pattern,
    /// A sticky note's paper.
    Paper,
}

/// Which state machine an entry runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Select,
    Hand,
    Freehand,
    Polyline,
    Eraser,
    Fill,
    Text,
    Sticky,
    Measure,
}

impl Kind {
    /// The style controls this kind reads, in the order they are shown.
    pub fn controls(self) -> &'static [Control] {
        match self {
            Kind::Select | Kind::Hand | Kind::Eraser | Kind::Measure => &[],
            Kind::Freehand | Kind::Polyline => &[Control::Size, Control::Dash, Control::Colour],
            Kind::Fill => &[Control::Pattern, Control::Size, Control::Colour],
            Kind::Text => &[Control::Size, Control::Colour],
            Kind::Sticky => &[Control::Paper, Control::Size, Control::Colour],
        }
    }

    /// Whether the tool changes the active sheet's items, and so waits while the sheet is locked or hidden.
    pub fn writes(self) -> bool {
        !matches!(self, Kind::Hand | Kind::Measure)
    }

    /// Whether the tool reads real lengths, and so is refused where the sheet is not to scale.
    pub fn needs_scale(self) -> bool {
        self == Kind::Measure
    }
}

/// One tool on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    /// Stable id, used by commands and settings.
    pub id: &'static str,
    pub group: Group,
    pub name: &'static str,
    pub kind: Kind,
    /// The medium picking this entry sets; `None` keeps the current one.
    pub medium: Option<Medium>,
    /// The pattern picking this entry sets; `None` keeps the current one.
    pub pattern: Option<Pattern>,
}

impl Entry {
    /// The style after picking this entry: a medium preset brings its own colour, a pattern preset its pattern.
    pub fn preset(&self, mut style: Style) -> Style {
        if let Some(m) = self.medium {
            style.pen.medium = m;
            style.pen.colour = None;
        }
        if let Some(p) = self.pattern {
            style.pattern = p;
        }
        style
    }

    /// The factory: a fresh tool for this entry.
    pub fn make(&self) -> Box<dyn Tool> {
        match self.kind {
            Kind::Select => Box::new(Select::new()),
            Kind::Hand => Box::new(Hand::new()),
            Kind::Freehand => Box::new(Freehand::new()),
            Kind::Polyline => Box::new(Polyline::new()),
            Kind::Eraser => Box::new(Eraser::new()),
            Kind::Fill => Box::new(Filler::new()),
            Kind::Text => Box::new(Writer::new(false)),
            Kind::Sticky => Box::new(Writer::new(true)),
            Kind::Measure => Box::new(Measure::new()),
        }
    }
}

const fn tool(id: &'static str, group: Group, name: &'static str, kind: Kind) -> Entry {
    Entry { id, group, name, kind, medium: None, pattern: None }
}

const fn medium(id: &'static str, name: &'static str, m: Medium) -> Entry {
    Entry { id, group: Group::Draw, name, kind: Kind::Freehand, medium: Some(m), pattern: None }
}

const fn pattern(id: &'static str, name: &'static str, p: Pattern) -> Entry {
    Entry { id, group: Group::Fill, name, kind: Kind::Fill, medium: None, pattern: Some(p) }
}

/// Every entry, grouped, in display order.
pub static ENTRIES: [Entry; 18] = [
    tool("select", Group::Sketch, "Select", Kind::Select),
    tool("hand", Group::Sketch, "Hand", Kind::Hand),
    tool("free", Group::Sketch, "Free line", Kind::Freehand),
    tool("polyline", Group::Sketch, "Polyline", Kind::Polyline),
    medium("pencil", "Pencil", Medium::Graphite),
    medium("pen", "Pen", Medium::BluePen),
    medium("ink", "Technical pen", Medium::Fineliner),
    medium("brush", "Brush", Medium::Brush),
    tool("eraser", Group::Draw, "Eraser", Kind::Eraser),
    medium("red", "Red pencil", Medium::RedPencil),
    medium("ochre", "Ochre pencil", Medium::Ochre),
    medium("marker", "Marker", Medium::Marker),
    tool("measure", Group::Tools, "Measure", Kind::Measure),
    pattern("liner", "Section liner", Pattern::Lines45),
    pattern("wash", "Wash", Pattern::Solid),
    pattern("tone", "Screen tone", Pattern::Dots),
    tool("text", Group::Notes, "Text", Kind::Text),
    tool("sticky", Group::Notes, "Sticky note", Kind::Sticky),
];

/// The entry with this id.
pub fn find(id: &str) -> Option<&'static Entry> {
    ENTRIES.iter().find(|e| e.id == id)
}

/// The entry a pad starts with.
pub fn first() -> &'static Entry {
    &ENTRIES[4]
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
    }
}
