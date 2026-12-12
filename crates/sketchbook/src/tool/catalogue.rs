//! The tool catalogue: every tool the pad offers, its group, and how to make it.
//!
//! The catalogue is data plus one factory ([`Entry::make`]); nothing else switches on tool ids. A preset is an
//! entry with a medium: picking "pencil" is the freehand tool with graphite. Group buttons show the group's last
//! used entry; positions inside a group never change with use.

use serde::Serialize;

use super::{Eraser, Freehand, Hand, Tool};
use crate::model::Medium;

/// The group buttons, in the order they are shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    /// The hand and the free line.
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

/// Which state machine an entry runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Hand,
    Freehand,
    Eraser,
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
}

impl Entry {
    /// The factory: a fresh tool for this entry.
    pub fn make(&self) -> Box<dyn Tool> {
        match self.kind {
            Kind::Hand => Box::new(Hand::new()),
            Kind::Freehand => Box::new(Freehand::new()),
            Kind::Eraser => Box::new(Eraser::new()),
        }
    }
}

const fn entry(id: &'static str, group: Group, name: &'static str, kind: Kind, medium: Option<Medium>) -> Entry {
    Entry { id, group, name, kind, medium }
}

/// Every entry, grouped, in display order.
pub static ENTRIES: [Entry; 10] = [
    entry("hand", Group::Sketch, "Hand", Kind::Hand, None),
    entry("free", Group::Sketch, "Free line", Kind::Freehand, None),
    entry("pencil", Group::Draw, "Pencil", Kind::Freehand, Some(Medium::Graphite)),
    entry("pen", Group::Draw, "Pen", Kind::Freehand, Some(Medium::BluePen)),
    entry("ink", Group::Draw, "Technical pen", Kind::Freehand, Some(Medium::Fineliner)),
    entry("brush", Group::Draw, "Brush", Kind::Freehand, Some(Medium::Brush)),
    entry("eraser", Group::Draw, "Eraser", Kind::Eraser, None),
    entry("red", Group::Draw, "Red pencil", Kind::Freehand, Some(Medium::RedPencil)),
    entry("ochre", Group::Draw, "Ochre pencil", Kind::Freehand, Some(Medium::Ochre)),
    entry("marker", Group::Draw, "Marker", Kind::Freehand, Some(Medium::Marker)),
];

/// The entry with this id.
pub fn find(id: &str) -> Option<&'static Entry> {
    ENTRIES.iter().find(|e| e.id == id)
}

/// The entry a pad starts with.
pub fn first() -> &'static Entry {
    &ENTRIES[2]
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
