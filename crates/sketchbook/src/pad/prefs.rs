//! What the pad hands you next time: the tool last picked in each group, the style, how a latched pen lifts, the
//! screen's calibration, the paper last given to each kind of sheet, the scale last drawn at, and the desk as it
//! was left. The chrome carries the record; a client keeps it between visits and passes it back at start. The pad
//! never reads storage itself, and a stored record from another version is taken for what in it is still valid.

use serde::{Deserialize, Serialize};

use super::Pad;
use crate::edit::Edit;
use crate::instrument::{Desk, DeskRecord};
use crate::model::{Anchor, DEFAULT_VEIL, Edge, MAX_VEIL, SheetKind};
use crate::paper::{Format, Stock};
use crate::taps::LiftOn;
use crate::tool::Style;
use crate::tool::catalogue::{self, Group};
use crate::view::CSS_PX_PER_MM;

/// The settings a session leaves behind.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// The active tool's entry id.
    pub tool: String,
    /// The entry last picked in each group.
    pub last: Vec<String>,
    pub style: Style,
    pub lift: LiftOn,
    /// Screen px per mm, as calibrated.
    pub px_per_mm: f64,
    /// How a new paper sheet is cut.
    pub paper: Blank,
    /// How a new trace sheet is cut.
    pub trace: Blank,
    /// The scale the last page was drawn at, N in 1:N.
    pub scale: Option<f64>,
    /// The instruments, out on the desk or put away where they lay.
    pub desk: Vec<DeskRecord>,
    /// Straight mode is on.
    pub straight: bool,
}

/// How a new sheet of one kind is cut: its stock, its size (`None`: endless) and edge, and its veil.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Blank {
    pub stock: Stock,
    pub format: Option<String>,
    pub landscape: bool,
    pub edge: Edge,
    pub veil: f64,
}

impl Default for Blank {
    fn default() -> Self {
        Self { stock: Stock::Matte, format: None, landscape: false, edge: Edge::Cut, veil: DEFAULT_VEIL }
    }
}

impl Blank {
    pub fn for_kind(kind: SheetKind) -> Self {
        Self { stock: Stock::default_for(kind == SheetKind::Trace), ..Self::default() }
    }

    /// This blank with whatever does not fit a sheet of `kind` set back to the default.
    fn valid(mut self, kind: SheetKind) -> Self {
        let base = Self::for_kind(kind);
        if self.stock.look().trace != (kind == SheetKind::Trace) {
            self.stock = base.stock;
        }
        if self.format.as_deref().is_some_and(|f| Format::find(f).is_none()) {
            self.format = None;
        }
        if !(0.0..=MAX_VEIL).contains(&self.veil) {
            self.veil = base.veil;
        }
        self
    }
}

impl Default for Prefs {
    fn default() -> Self {
        let first = catalogue::first();
        Self {
            tool: first.id.to_owned(),
            last: Vec::new(),
            style: first.preset(Style::default()),
            lift: LiftOn::default(),
            px_per_mm: CSS_PX_PER_MM,
            paper: Blank::for_kind(SheetKind::Paper),
            trace: Blank::for_kind(SheetKind::Trace),
            scale: None,
            desk: Vec::new(),
            straight: false,
        }
    }
}

/// The calibrations a screen can have, px per mm.
pub(super) const PX_PER_MM: std::ops::RangeInclusive<f64> = 1.0..=40.0;

impl Pad {
    /// The settings as they stand.
    pub(super) fn prefs(&self) -> Prefs {
        Prefs {
            tool: self.entry.id.to_owned(),
            last: Group::ALL.iter().filter_map(|g| self.last.get(g)).map(|id| (*id).to_owned()).collect(),
            style: self.style,
            lift: self.lift,
            px_per_mm: self.px_per_mm,
            paper: self.blanks[0].clone(),
            trace: self.blanks[1].clone(),
            scale: self.anchor().world_per_unit(),
            desk: self.instruments.desk.records(),
            straight: self.instruments.straight,
        }
    }

    /// Takes a stored record: what is valid in it applies, the rest stays. A fresh book's first sheet is cut as
    /// paper was last cut, at the scale last drawn at, and the view goes home at the screen's calibration.
    pub(super) fn take_prefs(&mut self, p: Prefs) {
        for e in p.last.iter().filter_map(|id| catalogue::find(id)) {
            self.last.insert(e.group, e.id);
        }
        if let Some(e) = catalogue::find(&p.tool) {
            let _ = self.pick(e.id);
            self.style = e.preset(p.style);
        }
        self.lift = p.lift;
        self.recognizer.set_lift(p.lift);
        if PX_PER_MM.contains(&p.px_per_mm) {
            self.px_per_mm = p.px_per_mm;
        }
        self.blanks = [p.paper.valid(SheetKind::Paper), p.trace.valid(SheetKind::Trace)];
        self.instruments.desk = Desk::from_records(&p.desk);
        self.instruments.straight = p.straight;
        if self.pristine() {
            let mut edits = vec![self.cut(self.sheet.clone(), self.anchor(), &self.blanks[0])];
            if matches!(self.anchor(), Anchor::Page { .. }) && p.scale.is_some_and(|n| n.is_finite() && n > 0.0) {
                edits.push(Edit::ScaleSheet { sheet: self.sheet.clone(), scale: p.scale });
            }
            let stamp = self.stamp();
            if crate::edit::commit(&mut self.book, &mut self.history, edits, stamp).is_ok() {
                self.history = Default::default();
                self.scene.sync(&self.book, &mut self.cache);
            }
        }
        self.go_home();
    }

    /// A book nothing has been done to: one sheet, empty, as the pad made it.
    fn pristine(&self) -> bool {
        let [only] = self.book.sheets.as_slice() else { return false };
        !self.history.can_undo() && only.head.meta.version == 1 && only.live().next().is_none()
    }

    /// The blank a sheet of `kind` is cut from.
    pub(super) fn blank(&self, kind: SheetKind) -> &Blank {
        &self.blanks[usize::from(kind == SheetKind::Trace)]
    }

    /// Remembers how a sheet of `kind` was last cut.
    pub(super) fn keep_blank(&mut self, kind: SheetKind, blank: Blank) {
        self.blanks[usize::from(kind == SheetKind::Trace)] = blank;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_record_keeps_what_is_valid_and_drops_the_rest() {
        let json = r#"{"tool":"gone","paper":{"stock":"tracing","format":"A9","veil":3},"trace":{"stock":"detail"},"px_per_mm":0}"#;
        let p: Prefs = serde_json::from_str(json).unwrap();
        let paper = p.paper.clone().valid(SheetKind::Paper);
        assert_eq!((paper.stock, paper.format, paper.veil), (Stock::Matte, None, DEFAULT_VEIL));
        assert_eq!(p.trace.valid(SheetKind::Trace).stock, Stock::Detail);
        assert!(serde_json::from_str::<Prefs>("{}").is_ok(), "an empty record is the defaults");
    }
}
