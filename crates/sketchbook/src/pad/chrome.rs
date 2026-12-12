//! The chrome: what the client's buttons and bars show, as one serialisable view of the pad.

use serde::Serialize;

use super::Pad;
use crate::model::SheetKind;
use crate::model::Sticky;
use crate::paint::{self, PALETTE};
use crate::pen::Colour;
use crate::taps::LiftOn;
use crate::tool::catalogue::{Control, Group};
use crate::tool::{Status, Style};
use crate::view::CSS_PX_PER_MM;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EntryView {
    pub id: &'static str,
    pub name: &'static str,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GroupView {
    pub id: Group,
    pub name: &'static str,
    /// The entry the group button shows and picks.
    pub last: &'static str,
    pub entries: Vec<EntryView>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SheetView {
    pub id: String,
    pub name: String,
    pub kind: SheetKind,
    pub veil: f64,
    pub hidden: bool,
    pub locked: bool,
}

/// Everything the client's chrome shows.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Chrome {
    pub tool: &'static str,
    pub group: Group,
    pub groups: Vec<GroupView>,
    pub style: Style,
    /// The style controls the active tool reads.
    pub controls: &'static [Control],
    /// The colour new marks take, as `"#rrggbb"`: the pen's own colour or its medium's.
    pub ink: String,
    /// The medium's own colour, as `"#rrggbb"`, whatever colour the pen has been given.
    pub own: String,
    /// Named colours for the pen, as `"#rrggbb"`.
    pub palette: Vec<Swatch>,
    /// Sticky-note papers, by name.
    pub papers: Vec<Paper>,
    /// What the active tool shows of its state: the selection, the candidate Tab is on, the note being typed.
    pub status: Status,
    pub latched: bool,
    pub lift: LiftOn,
    pub can_undo: bool,
    pub can_redo: bool,
    pub sheet: String,
    pub sheets: Vec<SheetView>,
    /// Screen zoom: px per sheet unit.
    pub px_per_unit: f64,
    /// N in 1:N, where the sheet has a scale (at the nominal screen density until calibrated).
    pub scale: Option<f64>,
    /// Why the last change was refused. Its number grows with each refusal, so a client shows each one once.
    pub notice: Option<Notice>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Paper {
    pub id: Sticky,
    pub colour: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Swatch {
    pub name: &'static str,
    pub colour: String,
}

/// A refused change, numbered so that re-reading the chrome does not repeat it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Notice {
    pub seq: u32,
    pub text: String,
}

impl Pad {
    pub fn chrome(&self) -> Chrome {
        let groups = Group::ALL
            .iter()
            .filter_map(|&g| {
                let last = self.last_in(g)?;
                let entries = g.entries().map(|e| EntryView { id: e.id, name: e.name }).collect();
                Some(GroupView { id: g, name: g.name(), last: last.id, entries })
            })
            .collect();
        let sheets = self
            .book
            .sheets
            .iter()
            .filter(|s| !s.head.meta.deleted)
            .map(|s| SheetView {
                id: s.head.meta.id.clone(),
                name: s.head.name.clone(),
                kind: s.head.kind,
                veil: s.head.veil,
                hidden: s.head.hidden,
                locked: s.head.locked,
            })
            .collect();
        let anchor = self.book.sheet(&self.sheet).map(|s| &s.head.anchor);
        Chrome {
            tool: self.entry.id,
            group: self.entry.group,
            groups,
            style: self.style,
            controls: self.entry.kind.controls(),
            ink: Colour(paint::colour(self.style.pen).0 >> 8).to_string(),
            own: Colour(paint::ink(self.style.pen.medium).0 >> 8).to_string(),
            palette: PALETTE.iter().map(|&(name, c)| Swatch { name, colour: c.to_string() }).collect(),
            papers: Sticky::ALL.iter().map(|&id| Paper { id, colour: paint::sticky(id).to_string() }).collect(),
            status: self.status.clone(),
            latched: self.recognizer.latched(),
            lift: self.lift,
            can_undo: self.history.can_undo(),
            can_redo: self.history.can_redo(),
            sheet: self.sheet.0.clone(),
            sheets,
            px_per_unit: self.view.px_per_unit,
            scale: anchor.and_then(|a| self.view.shown_scale(a, CSS_PX_PER_MM)),
            notice: self.notice.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Config, Pad};
    use crate::edit::Edit;
    use crate::model::{Anchor, SheetId, SheetKind};

    fn refuse(pad: &mut Pad) {
        let again = Edit::AddSheet {
            id: SheetId("sheet-1".into()),
            name: "Again".into(),
            kind: SheetKind::Paper,
            anchor: Anchor::PAGE,
        };
        assert!(!pad.commit(vec![again]));
    }

    #[test]
    fn each_refusal_is_numbered_once_and_rereading_does_not_repeat_it() {
        let mut pad = Pad::new(Config { project: "p".into(), seed: 3, epoch_ms: 0.0 });
        assert_eq!(pad.chrome().notice, None);
        refuse(&mut pad);
        let first = pad.chrome().notice.expect("refused");
        assert_eq!(pad.chrome().notice.as_ref(), Some(&first), "reading twice gives the same notice");
        refuse(&mut pad);
        assert_eq!(pad.chrome().notice.map(|n| n.seq), Some(first.seq + 1));
    }
}
