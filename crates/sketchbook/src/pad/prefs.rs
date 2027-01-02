//! What the pad hands you next time: the tool last picked in each group, the style, how a latched pen lifts and how
//! slow a double tap may be, the screen's calibration, the paper last given to each kind of sheet, the scale last
//! drawn at, the desk as it was left, the sheet last worked on, and the display settings. The chrome carries the
//! record; a client keeps it between visits and passes it back at start. The pad never reads storage itself, and a
//! stored record from another version is taken for what in it is still valid.

use super::agent::AiKept;
use super::display::Stored;
use super::line::LineKept;
use super::mode::OwnMode;
use super::own_keys::OwnKeys;
use super::paper::{Cut, cut};
use super::{Kept, Pad};
use crate::instrument::{Desk, DeskRecord};
use crate::taps::{LiftOn, TAP_GAP_MS, TAP_GAP_RANGE};
use crate::tool::catalogue::{Catalogue, Entry, Kind};
use crate::tool::{Assist, Style};
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, FromJson, Out, ToJson, Value};
use ludwig_book::layer::LayerId;
use ludwig_book::model::{Anchor, Body, DEFAULT_VEIL, Edge, EdgeAlignment, MAX_VEIL, Sheet, SheetId, SheetKind};
use ludwig_book::paper::{Format, Stock};
use ludwig_book::placed::is_figure;
use ludwig_book::view::CSS_PX_PER_MM;
use ludwig_ops::Display;
use ludwig_ops::modes::Mode;

/// The settings a session leaves behind. Read back, an absent field takes its default.
#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    /// The active tool's entry id.
    pub tool: String,
    /// The entry last picked in each group, as `group/entry` (an earlier pad kept the entry alone).
    pub last: Vec<String>,
    /// The mode last in (`ludwig_ops::modes`); the page loads what it needs before it passes the record back.
    pub mode: Option<String>,
    /// The modes the person made.
    pub own_modes: Vec<OwnMode>,
    /// What the window at the pointer has, by mode, where the person changed it.
    pub own_keys: Vec<OwnKeys>,
    pub style: Style,
    pub lift: LiftOn,
    /// The longest gap from a release to the next press of a double tap, ms.
    pub tap_gap_ms: f64,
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
    pub instrument_edge: EdgeAlignment,
    pub stabilization: Option<u32>,
    /// Whether the keys and clicks that painters know are on ([`super::painter`]).
    pub painter: bool,
    /// The sheet last worked on, taken back if the book still has it live.
    pub sheet: Option<String>,
    /// The layer picked then, the same way.
    pub layer: Option<String>,
    /// How the chrome is drawn, shared with Ludwig (`ludwig_ops::display`).
    pub display: Display,
    /// The command line: whether it is open, and in which modes.
    pub line: LineKept,
    /// The AI window.
    pub ai: AiKept,
    /// What helps the hand to be exact.
    pub assist: Assist,
    /// What each tool was last set to.
    pub settings: Vec<Kept>,
}

/// How far the paper of a new sketch hides what is under it.
pub(super) const SKETCH_VEIL: f64 = 0.5;

/// How a new sheet of one kind is cut: its stock, its size (`None`: endless) and edge, and its veil.
#[derive(Clone, Debug, PartialEq)]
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
        let trace = kind == SheetKind::Trace;
        // A new sketch lets half of what is under it through (V274). The files keep the veil they always had where none is written.
        let veil = if trace { SKETCH_VEIL } else { DEFAULT_VEIL };
        Self { stock: Stock::default_for(trace), veil, ..Self::default() }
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
        let first = Catalogue::pad().first();
        Self {
            tool: first.id.to_owned(),
            last: Vec::new(),
            mode: None,
            own_modes: Vec::new(),
            own_keys: Vec::new(),
            style: first.preset(Style::default()),
            lift: LiftOn::default(),
            tap_gap_ms: TAP_GAP_MS,
            px_per_mm: CSS_PX_PER_MM,
            paper: Blank::for_kind(SheetKind::Paper),
            trace: Blank::for_kind(SheetKind::Trace),
            scale: None,
            desk: Vec::new(),
            instrument_edge: EdgeAlignment::default(),
            stabilization: None,
            painter: true,
            sheet: None,
            layer: None,
            display: Display::default(),
            line: LineKept::default(),
            ai: AiKept::default(),
            assist: Assist::default(),
            settings: Vec::new(),
        }
    }
}

/// An entry id as an earlier pad kept it, by its name now. A field an earlier pad kept and this one does not is
/// ignored when read.
fn renamed(id: &str) -> &str {
    match id {
        "hand" => "pan",
        "measure" => "dimension",
        "polyline" => "line",
        "red" | "ochre" => "pencil",
        "liner" | "wash" | "tone" | "fill" => "hatch",
        id => id,
    }
}

/// The calibrations a screen can have, px per mm.
pub(super) const PX_PER_MM: std::ops::RangeInclusive<f64> = 1.0..=40.0;

impl Pad {
    /// The settings as they stand.
    pub(super) fn prefs(&self) -> Prefs {
        Prefs {
            tool: self.entry.id.to_owned(),
            last: self.last.iter().map(|(g, id)| format!("{g}/{id}")).collect(),
            mode: Some(self.mode_id()),
            own_modes: self.own_modes.clone(),
            own_keys: self.own_keys.clone(),
            style: self.style,
            lift: self.lift,
            tap_gap_ms: self.recognizer.gap_ms,
            px_per_mm: self.px_per_mm,
            paper: self.blanks[0].clone(),
            trace: self.blanks[1].clone(),
            scale: self.anchor().world_per_unit(),
            desk: self.instruments.desk.records(),
            instrument_edge: self.instruments.alignment,
            stabilization: self.stabilization,
            painter: self.painter.on,
            sheet: Some(self.sheet.0.clone()),
            layer: self.layer.as_ref().map(|l| l.0.clone()),
            display: self.display,
            line: self.line.kept.clone(),
            ai: self.ai.clone(),
            assist: self.assist.now,
            settings: self.settings.clone(),
        }
    }

    /// Takes a stored record: what is valid in it applies, the rest stays. A fresh book's first sheet is cut as
    /// paper was last cut, at the scale last drawn at, and the view goes home at the screen's calibration.
    pub(super) fn take_prefs(&mut self, p: Prefs) {
        self.take_choices(&p);
        self.display.rest = self.display.rest.renewed();
        self.settings = p.settings;
        self.set_own_modes(p.own_modes);
        self.own_keys = p.own_keys;
        if let Some(mode) = &p.mode {
            let _ = self.set_mode(mode);
        }
        for kept in &p.last {
            self.take_last(kept);
        }
        self.left = Default::default();
        // The tool comes back where the mode's rail shows it, as the pad sketched with it before its first Design. An exact
        // tool does not: the first click on a drawing just opened would begin a line, so there Select is in hand.
        let mut back = self.kept(self.mode, &p.tool);
        if back.is_some_and(|e| matches!(e.kind, Kind::Plug(_))) {
            back = self.catalogue.find_in(self.mode, "select");
        }
        if let Some(e) = back.filter(|&e| self.group_of(e).is_some()) {
            self.start(e);
            self.style = e.preset(p.style);
        }
        // The tool it opens with was in hand before what is kept of it was known.
        self.recall();
        self.blanks = [p.paper.valid(SheetKind::Paper), p.trace.valid(SheetKind::Trace)];
        if let Some(id) = p.sheet.map(SheetId) {
            self.work_on(id);
        }
        self.away.clear(); // the book is just loaded: no sheet was looked at yet
        self.layer = p.layer.map(LayerId);
        self.instruments.desk = Desk::from_records(&p.desk);
        // One instrument at a time: of a desk kept with several, the top one stays out.
        let desk = &mut self.instruments.desk;
        let laid: Vec<_> = desk.kinds().collect();
        for kind in laid.iter().rev().skip(1) {
            desk.remove(*kind);
        }
        let out = laid.last().and_then(|k| self.catalogue.entries().iter().find(|e| e.aid() == Some(*k)));
        self.life.restore(out.map(|e| e.cmd));
        if self.pristine() {
            let mut edits = vec![cut(self.sheet.clone(), self.anchor(), &self.blanks[0], Cut::About(self.view.centre))];
            if matches!(self.anchor(), Anchor::Page { .. }) && p.scale.is_some_and(|n| n.is_finite() && n > 0.0) {
                edits.push(Edit::ScaleSheet { sheet: self.sheet.clone(), scale: p.scale });
            }
            let stamp = self.stamp();
            if ludwig_book::edit::commit(&mut self.book, &mut self.history, edits, stamp).is_ok() {
                self.book_changed();
                self.history = Default::default();
                self.scene.sync(&self.book, &self.sheet, &mut self.cache);
            }
        }
        // A sheet of the pad shows at its actual size, a drawing or a page of a set or with a view placed on it with all of it.
        let views = |s: &Sheet| s.live().any(|i| matches!(i.body, Body::View(_)));
        if self.book.sheet(&self.sheet).is_some_and(|s| is_figure(s) || s.head.in_set() || views(s)) {
            self.open_view();
        } else {
            self.go_home();
        }
    }

    /// What the settings' table has (`ludwig_ops::settings`), of a record: what is valid applies, the rest stays.
    pub(super) fn take_choices(&mut self, p: &Prefs) {
        self.lift = p.lift;
        self.recognizer.set_lift(p.lift);
        self.display = p.display.valid();
        self.line.kept = p.line.clone();
        self.ai = p.ai.clone();
        self.assist.now = p.assist;
        if (TAP_GAP_RANGE.0..=TAP_GAP_RANGE.1).contains(&p.tap_gap_ms) {
            self.recognizer.gap_ms = p.tap_gap_ms;
        }
        if PX_PER_MM.contains(&p.px_per_mm) {
            self.px_per_mm = p.px_per_mm;
        }
        self.instruments.alignment = p.instrument_edge;
        self.stabilization = p.stabilization.filter(|&n| n <= 100);
        self.painter.on = p.painter;
    }

    /// A book nothing has been done to: one sheet, empty, as the pad made it.
    pub(super) fn pristine(&self) -> bool {
        let [only] = self.book.sheets.as_slice() else { return false };
        // The view from above takes two edits to make, and a page one.
        let made = 1 + u32::from(only.head.stands.is_some());
        !self.history.can_undo() && only.head.meta.version == made && only.live().next().is_none()
    }

    /// The blank a sheet of `kind` is cut from.
    pub(super) fn blank(&self, kind: SheetKind) -> &Blank {
        &self.blanks[usize::from(kind == SheetKind::Trace)]
    }

    /// Takes back one group's last used entry, `group/entry`, into any mode of the program; an entry alone is put
    /// back into the group of the mode in that lists it.
    /// A kept entry: the one of that id, else the one an older id now names.
    fn kept(&self, mode: Mode, id: &str) -> Option<&'static Entry> {
        self.catalogue.find_in(mode, id).or_else(|| self.catalogue.find_in(mode, renamed(id)))
    }

    fn take_last(&mut self, kept: &str) {
        let (group, id) = match kept.split_once('/') {
            Some((g, id)) => (Some(g), id),
            None => (None, kept),
        };
        for &mode in self.program.modes {
            let Some(e) = self.kept(mode, id) else { continue };
            let Some(g) = mode.profile().group_of(e.cmd) else { continue };
            let ours = group.map_or(mode == self.mode, |name| name == g.id);
            if ours && self.catalogue.of_row(mode, e.cmd).any(|x| std::ptr::eq(x, e)) {
                self.last.insert(g.id, e.id);
            }
        }
    }

    /// Remembers how a sheet of `kind` was last cut.
    pub(super) fn keep_blank(&mut self, kind: SheetKind, blank: Blank) {
        self.blanks[usize::from(kind == SheetKind::Trace)] = blank;
    }
}

impl ToJson for Prefs {
    fn write(&self, out: &mut Out) {
        self.fields(out, false);
    }
}

/// The record with every value, those too that are left out where they are the default.
pub(super) struct Whole<'a>(pub &'a Prefs);

impl ToJson for Whole<'_> {
    fn write(&self, out: &mut Out) {
        self.0.fields(out, true);
    }
}

impl Prefs {
    fn fields(&self, out: &mut Out, all: bool) {
        out.obj()
            .field("tool", &self.tool)
            .field("last", &self.last)
            .field("mode", &self.mode)
            .field_if(all || !self.own_modes.is_empty(), "own_modes", &self.own_modes)
            .field_if(all || !self.own_keys.is_empty(), "own_keys", &self.own_keys)
            .field("style", &self.style)
            .field("lift", &self.lift)
            .field("tap_gap_ms", &self.tap_gap_ms)
            .field("px_per_mm", &self.px_per_mm)
            .field("paper", &self.paper)
            .field("trace", &self.trace)
            .field("scale", &self.scale)
            .field("desk", &self.desk)
            .field("instrument_edge", &self.instrument_edge)
            .field_if(all || self.stabilization.is_some(), "stabilization", &self.stabilization)
            .field_if(all || !self.painter, "painter", &self.painter)
            .field("sheet", &self.sheet)
            .field_if(all || self.layer.is_some(), "layer", &self.layer)
            .field("display", &Stored(self.display))
            .field_if(all || self.line != LineKept::default(), "line", &self.line)
            .field_if(all || self.ai != AiKept::default(), "ai", &self.ai)
            .field_if(all || self.assist != Assist::default(), "assist", &self.assist)
            .field_if(all || !self.settings.is_empty(), "settings", &self.settings);
    }
}

impl FromJson for Prefs {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let d = Prefs::default();
        Ok(Self {
            tool: f.or("tool", d.tool)?,
            last: f.or("last", d.last)?,
            mode: f.opt("mode")?,
            own_modes: f.or("own_modes", d.own_modes)?,
            own_keys: f.or("own_keys", d.own_keys)?,
            style: f.or("style", d.style)?,
            lift: f.or("lift", d.lift)?,
            tap_gap_ms: f.or("tap_gap_ms", d.tap_gap_ms)?,
            px_per_mm: f.or("px_per_mm", d.px_per_mm)?,
            paper: f.or("paper", d.paper)?,
            trace: f.or("trace", d.trace)?,
            scale: f.or("scale", d.scale)?,
            desk: f.or("desk", d.desk)?,
            instrument_edge: f.or("instrument_edge", d.instrument_edge)?,
            stabilization: f.opt("stabilization")?,
            painter: f.or("painter", d.painter)?,
            sheet: f.or("sheet", d.sheet)?,
            layer: f.opt("layer")?,
            display: f.or("display", Stored(d.display))?.0,
            line: f.or("line", d.line)?,
            ai: f.or("ai", d.ai)?,
            assist: f.or("assist", d.assist)?,
            settings: f.or("settings", d.settings)?,
        })
    }
}

impl ToJson for Blank {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("stock", &self.stock)
            .field("format", &self.format)
            .field("landscape", &self.landscape)
            .field("edge", &self.edge)
            .field("veil", &self.veil);
    }
}

impl FromJson for Blank {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let d = Blank::default();
        Ok(Self {
            stock: f.or("stock", d.stock)?,
            format: f.or("format", d.format)?,
            landscape: f.or("landscape", d.landscape)?,
            edge: f.or("edge", d.edge)?,
            veil: f.or("veil", d.veil)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_record_keeps_what_is_valid_and_drops_the_rest() {
        let json = r#"{"tool":"gone","paper":{"stock":"tracing","format":"A9","veil":3},"trace":{"stock":"detail"},"px_per_mm":0}"#;
        let p: Prefs = ludwig_book::json::from_str(json).unwrap();
        let paper = p.paper.clone().valid(SheetKind::Paper);
        assert_eq!((paper.stock, paper.format, paper.veil), (Stock::Matte, None, DEFAULT_VEIL));
        assert_eq!(p.trace.valid(SheetKind::Trace).stock, Stock::Detail);
        assert_eq!(ludwig_book::json::from_str::<Prefs>("{}"), Ok(Prefs::default()), "an empty record is the defaults");
        assert!(ludwig_book::json::from_str::<Prefs>(r#"{"lift":"never"}"#).is_err(), "a field that is there must fit");
    }
}
