//! A sheet's paper as the layers panel sets it: stock, size, edge, veil, and a page's scale. Each change is one undo
//! step, and the look a sheet is given becomes how the next sheet of its kind is cut. A new sheet lies in the frame
//! of the one under it, so a trace laid over a 1:50 plan measures at 1:50.

use super::Pad;
use super::command::PadError;
use super::prefs::Blank;
use crate::V2;
use crate::edit::Edit;
use crate::model::{Anchor, Edge, Rect, SheetHead, SheetId, SheetKind};
use crate::paper::{Format, Stock};

/// A change to a sheet's paper; absent fields stay as they are.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Restyle {
    pub paper: Option<Stock>,
    pub veil: Option<f64>,
    pub edge: Option<Edge>,
    /// A paper size by name, or [`ENDLESS`].
    pub format: Option<String>,
    pub landscape: Option<bool>,
}

/// The size that is no size: the sheet covers the view.
pub const ENDLESS: &str = "endless";
/// A sheet whose extent is no standard size.
pub const CUSTOM: &str = "custom";

/// The paper size a sheet is cut to, and whether it lies landscape.
pub(super) fn cut_of(head: &SheetHead) -> (Option<Format>, bool) {
    let (Some(r), Some(k)) = (head.rect, head.anchor.paper_per_unit()) else { return (None, false) };
    Format::of(r.max.minus(r.min).scale(k)).map_or((None, false), |(f, l)| (Some(f), l))
}

/// The name of a sheet's size: a format, [`ENDLESS`] or [`CUSTOM`].
pub(super) fn size_name(head: &SheetHead) -> &'static str {
    match (head.rect, cut_of(head).0) {
        (None, _) => ENDLESS,
        (Some(_), Some(f)) => f.name,
        (Some(_), None) => CUSTOM,
    }
}

/// A paper size laid out about `centre`, where the sheet's units are paper mm.
fn sized(anchor: &Anchor, centre: V2, f: Format, landscape: bool) -> Option<Rect> {
    let half = f.size(landscape).scale(0.5 / anchor.paper_per_unit()?);
    Some(Rect { min: centre.minus(half), max: centre.plus(half) })
}

impl Pad {
    /// Restyles a sheet's paper, and remembers it as how the next sheet of its kind is cut.
    pub(super) fn restyle(&mut self, sheet: &str, r: Restyle) -> Result<(), PadError> {
        let head = self.live_sheet(sheet)?.head.clone();
        let (now, lies) = cut_of(&head);
        let centre = head.rect.map_or(self.view.centre, |r| r.min.lerp(r.max, 0.5));
        let landscape = r.landscape.unwrap_or(lies);
        let size = |f: Format| {
            sized(&head.anchor, centre, f, landscape).ok_or(PadError::Invalid("only paper has a paper size"))
        };
        let rect = match r.format.as_deref() {
            Some(ENDLESS) => None,
            Some(name) => Some(size(Format::find(name).ok_or(PadError::Invalid("no such paper size"))?)?),
            None => match now {
                Some(f) if landscape != lies => Some(size(f)?),
                _ => head.rect,
            },
        };
        let paper = r.paper.or(head.paper);
        let (veil, edge) = (r.veil.unwrap_or(head.veil), r.edge.unwrap_or(head.edge));
        self.commit_or_refuse(vec![Edit::StyleSheet {
            sheet: SheetId(head.meta.id.clone()),
            paper,
            veil,
            edge,
            rect,
        }])?;
        let after = &self.live_sheet(sheet)?.head;
        let (format, landscape) = cut_of(after);
        let blank = Blank { stock: after.stock(), format: format.map(|f| f.name.to_owned()), landscape, edge, veil };
        self.keep_blank(head.kind, blank);
        Ok(())
    }

    /// A page's scale, N in 1:N, or not to scale.
    pub(super) fn rescale(&mut self, sheet: &str, scale: Option<f64>) -> Result<(), PadError> {
        let sheet = self.live_sheet(sheet)?.id();
        self.commit_or_refuse(vec![Edit::ScaleSheet { sheet, scale }])
    }

    /// Adds a sheet on top, cut as the last sheet of its kind was and in the frame of the active sheet, and makes
    /// it active.
    pub(super) fn new_sheet(&mut self, kind: SheetKind, name: String) -> Result<(), PadError> {
        self.put_down();
        let id = SheetId(format!("sheet-{}", self.ids.item(None).0));
        let anchor = self.book.sheet(&self.sheet).map_or(Anchor::PAGE, |s| s.head.anchor.clone());
        let cut = self.cut(id.clone(), &anchor, self.blank(kind));
        self.commit_or_refuse(vec![Edit::AddSheet { id: id.clone(), name, kind, anchor }, cut])?;
        self.sheet = id;
        Ok(())
    }

    /// The edit that cuts a sheet from a blank, a paper size centred on the view.
    pub(super) fn cut(&self, sheet: SheetId, anchor: &Anchor, b: &Blank) -> Edit {
        let format = b.format.as_deref().and_then(Format::find);
        let rect = format.and_then(|f| sized(anchor, self.view.centre, f, b.landscape));
        Edit::StyleSheet { sheet, paper: Some(b.stock), veil: b.veil, edge: b.edge, rect }
    }
}
