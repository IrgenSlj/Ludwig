//! The tool catalogue: the pad's binding of the command table (`ludwig_ops::table`) to its rail.
//!
//! An entry binds one command row to a group, a state machine and maybe a preset; the row says what the command
//! is (id, name, lifecycle, keys, what it needs), the entry how the pad offers it. The catalogue is data plus one
//! factory ([`Entry::make`]); nothing else switches on tool ids. A preset is an entry with a medium (and maybe a
//! colour) or a pattern, bound to its command under an id of its own: "ochre" is the pencil command with the colour
//! pencil in ochre, "wash" the fill command laying a solid tint. Group buttons show the group's last used entry;
//! positions inside a group never change with use. Each kind names the style controls it reads
//! ([`Kind::controls`]), and the client shows only those. An instrument's entry is an aid, not a tool: picking it
//! lays the instrument on the desk, and the tool in hand stays.

use super::{Compass, Eraser, Filler, Freehand, Hand, Measure, Polyline, Select, Style, Tool, Writer};
use crate::fill::Pattern;
use crate::instrument;
use crate::json::names;
use crate::pen::{Colour, Medium};
use ludwig_ops::CommandSpec;
use ludwig_ops::table::{pad as p, shared as s};

/// The group buttons, in the order they are shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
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

names!(Group { Sketch: "sketch", Draw: "draw", Tools: "tools", Fill: "fill", Notes: "notes" });

impl Group {
    pub const ALL: [Group; 5] = [Group::Sketch, Group::Draw, Group::Tools, Group::Fill, Group::Notes];

    /// The name the client shows.
    pub fn label(self) -> &'static str {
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Size,
    Dash,
    Colour,
    Pattern,
    /// A sticky note's paper.
    Paper,
}

names!(Control { Size: "size", Dash: "dash", Colour: "colour", Pattern: "pattern", Paper: "paper" });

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
    Compass,
    /// Lays an instrument on the desk and keeps the tool in hand.
    Desk(instrument::Kind),
}

impl Kind {
    /// The style controls this kind reads, in the order they are shown.
    pub fn controls(self) -> &'static [Control] {
        match self {
            Kind::Select | Kind::Hand | Kind::Eraser | Kind::Measure | Kind::Desk(_) => &[],
            Kind::Freehand | Kind::Polyline | Kind::Compass => &[Control::Size, Control::Dash, Control::Colour],
            Kind::Fill => &[Control::Pattern, Control::Size, Control::Colour],
            Kind::Text => &[Control::Size, Control::Colour],
            Kind::Sticky => &[Control::Paper, Control::Size, Control::Colour],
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
    /// The command's name, or the preset's.
    pub name: &'static str,
    pub kind: Kind,
    /// The medium picking this entry sets; `None` keeps the current one.
    pub medium: Option<Medium>,
    /// The colour a medium preset sets; `None` is the medium's own.
    pub colour: Option<Colour>,
    /// The pattern picking this entry sets; `None` keeps the current one.
    pub pattern: Option<Pattern>,
}

impl Entry {
    /// The style after picking this entry: a medium preset brings its colour, a pattern preset its pattern.
    pub fn preset(&self, mut style: Style) -> Style {
        if let Some(m) = self.medium {
            style.pen.medium = m;
            style.pen.colour = self.colour;
        }
        if let Some(p) = self.pattern {
            style.pattern = p;
        }
        style
    }

    /// The factory: a fresh tool for this entry, or `None` for an aid on the desk.
    pub fn make(&self) -> Option<Box<dyn Tool>> {
        Some(match self.kind {
            Kind::Select => Box::new(Select::new()),
            Kind::Hand => Box::new(Hand::new()),
            Kind::Freehand => Box::new(Freehand::new()),
            Kind::Polyline => Box::new(Polyline::new()),
            Kind::Eraser => Box::new(Eraser::new()),
            Kind::Fill => Box::new(Filler::new()),
            Kind::Text => Box::new(Writer::new(false)),
            Kind::Sticky => Box::new(Writer::new(true)),
            Kind::Measure => Box::new(Measure::new()),
            Kind::Compass => Box::new(Compass::new()),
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
    Entry { id: cmd.id, cmd, group, name: cmd.name, kind, medium: None, colour: None, pattern: None }
}

const fn medium(cmd: &'static CommandSpec, m: Medium) -> Entry {
    Entry { medium: Some(m), ..tool(cmd, Group::Draw, Kind::Freehand) }
}

/// A medium and colour on the pencil's command, under an id of its own.
const fn tinted(id: &'static str, name: &'static str, m: Medium, c: Option<Colour>) -> Entry {
    Entry { id, name, colour: c, ..medium(&p::PENCIL, m) }
}

const fn lay(cmd: &'static CommandSpec, k: instrument::Kind) -> Entry {
    tool(cmd, Group::Tools, Kind::Desk(k))
}

/// A pattern on the fill command, under an id of its own.
const fn pattern(id: &'static str, name: &'static str, pat: Pattern) -> Entry {
    Entry { id, name, pattern: Some(pat), ..tool(&p::FILL, Group::Fill, Kind::Fill) }
}

/// Every entry, grouped, in display order.
pub static ENTRIES: [Entry; 25] = [
    tool(&p::FREE, Group::Sketch, Kind::Freehand),
    tool(&s::LINE, Group::Sketch, Kind::Polyline),
    tool(&s::PAN, Group::Sketch, Kind::Hand),
    tool(&s::SELECT, Group::Sketch, Kind::Select),
    medium(&p::PENCIL, Medium::Pencil),
    medium(&p::PEN, Medium::Pen),
    medium(&p::INK, Medium::TechnicalPen),
    medium(&p::BRUSH, Medium::Brush),
    tool(&p::ERASER, Group::Draw, Kind::Eraser),
    tinted("red", "Red pencil", Medium::ColourPencil, None),
    tinted("ochre", "Ochre pencil", Medium::ColourPencil, Some(Colour(0x8f_661a))),
    medium(&p::MARKER, Medium::Marker),
    lay(&p::RULE, instrument::Kind::Rule),
    lay(&p::SQUARE45, instrument::Kind::Square45),
    lay(&p::SQUARE60, instrument::Kind::Square60),
    lay(&p::HEAD, instrument::Kind::Head),
    lay(&p::PROTRACTOR, instrument::Kind::Protractor),
    lay(&p::TEMPLATE, instrument::Kind::Template),
    tool(&p::COMPASS, Group::Tools, Kind::Compass),
    tool(&s::MEASURE, Group::Tools, Kind::Measure),
    pattern("liner", "Section liner", Pattern::Lines45),
    pattern("wash", "Wash", Pattern::Solid),
    pattern("tone", "Screen tone", Pattern::Dots),
    tool(&s::TEXT, Group::Notes, Kind::Text),
    tool(&p::STICKY, Group::Notes, Kind::Sticky),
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
        assert!(ENTRIES.iter().all(|e| e.make().is_some() != e.aid().is_some()), "an entry is a tool or an aid");
    }

    /// An entry has its command's id unless it is a preset, and its kind runs the command's lifecycle.
    #[test]
    fn entries_bind_their_commands() {
        use ludwig_ops::Life;
        for e in &ENTRIES {
            let preset = e.medium.is_some() || e.pattern.is_some();
            assert!(e.id == e.cmd.id || preset, "{} is bound to {} but is no preset", e.id, e.cmd.id);
            assert!(e.name == e.cmd.name || e.id != e.cmd.id, "{} renames its command", e.id);
            let life = if e.aid().is_some() { Life::Aid } else { Life::Tool };
            assert_eq!(e.cmd.life, life, "{}", e.id);
        }
    }
}
