//! Commands: everything a client asks of the pad that is not pointer input.
//!
//! A command is data (`{"do": "pick", "tool": "eraser"}`), so the UI, keyboard shortcuts, tests and an agent all
//! drive the pad the same way. Its wire form is read by [`super::envelope`].

use serde::{Deserialize, Deserializer};

use super::envelope::Envelope;
use super::{Effects, Pad, Prefs, Restyle};
use crate::V2;
use crate::edit::{self, Edit};
use crate::fill::Pattern;
use crate::model::{Anchor, Book, SheetId, SheetKind, Sticky};
use crate::pen::{Colour, Dash, Medium, Size};
use crate::taps::LiftOn;
use crate::tool::Act;
use crate::tool::catalogue::{self, Group};

/// One request to the pad.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(try_from = "Envelope")]
pub enum Command {
    /// Pick a tool by entry id, or a group by name (its last used entry).
    Pick {
        tool: String,
    },
    Undo,
    Redo,
    /// Change what new marks are made with; absent fields stay as they are.
    Style {
        medium: Option<Medium>,
        size: Option<Size>,
        dash: Option<Dash>,
        colour: Option<Tint>,
        pattern: Option<Pattern>,
        sticky: Option<Sticky>,
    },
    /// Tab: the next of the candidates under the pointer.
    Cycle,
    /// Delete what the tool has selected.
    Delete,
    /// The text of the open note as typed; `width` is its widest line in em, measured by the client.
    Text {
        text: String,
        width: Option<f64>,
    },
    /// End what the tool has in progress and keep it (Enter).
    Finish,
    /// Drop what the tool has in progress (Escape).
    Cancel,
    /// The canvas has this size in screen px; the sheet point at its centre stays there.
    Resize {
        width: f64,
        height: f64,
    },
    /// Zoom about the canvas centre.
    Zoom {
        k: f64,
    },
    /// Back to the sheet's home framing (or the origin at paper scale).
    Home,
    /// What lifts a latched pen.
    Lift {
        on: LiftOn,
    },
    /// Replace the book with a `ludwig.sketch/1` document.
    Load {
        book: String,
    },
    /// Add a sheet on top and make it active.
    NewSheet {
        kind: SheetKind,
        name: String,
    },
    /// Make a sheet active.
    Select {
        sheet: String,
    },
    RenameSheet {
        sheet: String,
        name: String,
    },
    /// Show or hide a sheet, lock or unlock it; absent fields stay as they are.
    SheetState {
        sheet: String,
        hidden: Option<bool>,
        locked: Option<bool>,
    },
    /// A sheet's paper: stock, size, edge, veil.
    Look {
        sheet: String,
        restyle: Restyle,
    },
    /// A page's scale, N in 1:N; `None` for not to scale.
    Scale {
        sheet: String,
        n: Option<f64>,
    },
    /// One standard scale (or zoom step) finer when `by` is positive, coarser when negative.
    Step {
        by: i32,
    },
    /// The screen's px per mm, measured against something of known size.
    Calibrate {
        px_per_mm: f64,
    },
    /// Settings kept from an earlier session.
    Prefs {
        prefs: Box<Prefs>,
    },
    /// Move a sheet `by` places up the stack, or down when negative.
    MoveSheet {
        sheet: String,
        by: i32,
    },
    DeleteSheet {
        sheet: String,
    },
}

/// A pen colour as a command gives it: `"medium"` for the medium's own, or `"#rrggbb"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    Medium,
    Colour(Colour),
}

impl Tint {
    fn colour(self) -> Option<Colour> {
        match self {
            Tint::Medium => None,
            Tint::Colour(c) => Some(c),
        }
    }
}

impl<'de> Deserialize<'de> for Tint {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        if s == "medium" {
            return Ok(Tint::Medium);
        }
        Colour::parse(&s).map(Tint::Colour).ok_or_else(|| serde::de::Error::custom("a colour is \"#rrggbb\""))
    }
}

/// Why a command was refused. A refused command changes nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum PadError {
    UnknownTool(String),
    NoSheet(String),
    Format(String),
    Edit(String),
    Invalid(&'static str),
}

impl std::fmt::Display for PadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PadError::UnknownTool(t) => write!(f, "no tool {t:?}"),
            PadError::NoSheet(s) => write!(f, "no sheet {s:?}"),
            PadError::Format(e) => write!(f, "not a sketchbook: {e}"),
            PadError::Edit(e) => write!(f, "refused: {e}"),
            PadError::Invalid(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for PadError {}

impl Pad {
    /// Carries out one command.
    pub fn command(&mut self, cmd: Command) -> Result<Effects, PadError> {
        match cmd {
            Command::Pick { tool } => self.pick(&tool)?,
            Command::Undo | Command::Redo => {
                self.put_down();
                let stamp = self.stamp();
                let done = if cmd == Command::Undo {
                    edit::undo(&mut self.book, &mut self.history, stamp)
                } else {
                    edit::redo(&mut self.book, &mut self.history, stamp)
                };
                if done {
                    self.scene.sync(&self.book, &mut self.cache);
                    self.keep_active();
                }
                self.changed.chrome = true;
            }
            Command::Style { medium, size, dash, colour, pattern, sticky } => {
                let pen = &mut self.style.pen;
                pen.medium = medium.unwrap_or(pen.medium);
                pen.size = size.unwrap_or(pen.size);
                pen.dash = dash.unwrap_or(pen.dash);
                pen.colour = colour.map_or(pen.colour, Tint::colour);
                self.style.pattern = pattern.unwrap_or(self.style.pattern);
                self.style.sticky = sticky.unwrap_or(self.style.sticky);
                self.changed.chrome = true;
            }
            Command::Cycle => self.act(&Act::Cycle),
            Command::Delete => self.act(&Act::Delete),
            Command::Text { text, width } => self.act(&Act::Text { text, width }),
            Command::Finish => self.put_down(),
            Command::Cancel => {
                let mut gestures = std::mem::take(&mut self.gestures);
                self.recognizer.release(&mut gestures);
                self.gestures = gestures;
                self.origin = None;
                let out = self.tool.abort();
                self.apply(out);
                self.changed.chrome = true;
            }
            Command::Resize { width, height } => {
                if !(width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0) {
                    return Err(PadError::Invalid("a canvas needs a positive size"));
                }
                self.view.at = V2::new(width / 2.0, height / 2.0);
                self.changed.view = true;
            }
            Command::Zoom { k } => {
                if !(k.is_finite() && k > 0.0) {
                    return Err(PadError::Invalid("a zoom needs a positive factor"));
                }
                self.move_view(crate::gesture::ViewMove::Zoom { about: self.view.at, k });
            }
            Command::Home => self.go_home(),
            Command::Lift { on } => {
                self.lift = on;
                self.recognizer.set_lift(on);
                self.changed.chrome = true;
            }
            Command::Load { book } => self.load(&book)?,
            Command::NewSheet { kind, name } => self.new_sheet(kind, name)?,
            Command::Select { sheet } => {
                let id = SheetId(sheet);
                if self.book.sheet(&id).is_none_or(|s| s.head.meta.deleted) {
                    return Err(PadError::NoSheet(id.0));
                }
                self.put_down();
                self.sheet = id;
                self.changed.chrome = true;
            }
            Command::RenameSheet { sheet, name } => self.rename_sheet(&sheet, name)?,
            Command::SheetState { sheet, hidden, locked } => self.sheet_state(&sheet, hidden, locked)?,
            Command::Look { sheet, restyle } => self.restyle(&sheet, restyle)?,
            Command::Scale { sheet, n } => self.rescale(&sheet, n)?,
            Command::Step { by } => self.step(by > 0),
            Command::Calibrate { px_per_mm } => self.calibrate(px_per_mm)?,
            Command::Prefs { prefs } => self.take_prefs(*prefs),
            Command::MoveSheet { sheet, by } => self.move_sheet(&sheet, by)?,
            Command::DeleteSheet { sheet } => self.delete_sheet(&sheet)?,
        }
        Ok(self.finish_call())
    }

    /// If an undo or redo took the active sheet away, the topmost live sheet becomes active.
    fn keep_active(&mut self) {
        if self.book.sheet(&self.sheet).is_some_and(|s| !s.head.meta.deleted) {
            return;
        }
        if let Some(s) = self.book.sheets.iter().rev().find(|s| !s.head.meta.deleted) {
            self.sheet = s.id();
        }
    }

    pub(super) fn pick(&mut self, name: &str) -> Result<(), PadError> {
        let entry = match Group::ALL.iter().find(|g| g.name().eq_ignore_ascii_case(name)) {
            Some(&g) => self.last_in(g),
            None => catalogue::find(name),
        }
        .ok_or_else(|| PadError::UnknownTool(name.to_owned()))?;
        self.last.insert(entry.group, entry.id);
        self.changed.chrome = true;
        if let Some(aid) = entry.aid() {
            self.toggle(aid);
            return Ok(());
        }
        self.style = entry.preset(self.style);
        if std::ptr::eq(entry, self.entry) {
            return Ok(());
        }
        let Some(tool) = entry.make() else { return Ok(()) };
        self.put_down();
        self.entry = entry;
        self.tool = tool;
        Ok(())
    }

    /// A group's last used entry, or its first.
    pub(super) fn last_in(&self, g: Group) -> Option<&'static catalogue::Entry> {
        self.last.get(&g).and_then(|id| catalogue::find(id)).or_else(|| g.entries().next())
    }

    fn load(&mut self, text: &str) -> Result<(), PadError> {
        let book = Book::from_json(text).map_err(|e| PadError::Format(e.to_string()))?;
        self.put_down();
        self.book = book;
        self.history = Default::default();
        self.cache = Default::default();
        self.scene.reset();
        match self.book.sheets.iter().find(|s| !s.head.meta.deleted) {
            Some(s) => self.sheet = s.id(),
            None => {
                self.sheet = SheetId("sheet-1".into());
                let add = Edit::AddSheet {
                    id: self.sheet.clone(),
                    name: "Sheet 1".into(),
                    kind: SheetKind::Paper,
                    anchor: Anchor::PAGE,
                };
                let stamp = self.stamp();
                edit::commit(&mut self.book, &mut self.history, vec![add], stamp)
                    .map_err(|e| PadError::Edit(e.to_string()))?;
                self.history = Default::default();
            }
        }
        self.scene.sync(&self.book, &mut self.cache);
        self.changed.chrome = true;
        self.changed.view = true;
        Ok(())
    }
}
