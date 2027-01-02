//! Edits of a sheet's head: what it is called, how it lies and looks, and what stands on it beside its items.

use super::checks::{NOT_ITS_PAPER, check_fit};
use super::writer::{Writer, free, live_layer, live_sheet, made, open_sheet};
use super::{Change, Edit, EditError, Stamp, State, bump, fresh};
use crate::Point2;
use crate::facts::Question;
use crate::family::Family;
use crate::frame::Frame;
use crate::hung::{self, Hung};
use crate::layer::{Layer, LayerId};
use crate::list::List;
use crate::model::{
    Anchor, Body, Book, DEFAULT_VEIL, Edge, Hid, MIN_OPACITY, Rect, SUN_HEIGHTS, Sheet, SheetHead, SheetId, SheetKind,
    USUAL_SUN,
};
use crate::off::{self, Marked};
use crate::order::OrderKey;
use crate::paper::Stock;
use crate::placed;
use crate::prints::PrintId;
use crate::section::{self, Shows, Side};
use crate::title::Title;
use crate::view::Home;
use crate::views;

type Changed = Result<Change, EditError>;

/// Refuses what stands on a sheet of paper only.
fn on_paper(head: &SheetHead, why: &'static str) -> Result<(), EditError> {
    if head.anchor.paper_per_unit() == Some(1.0) { Ok(()) } else { Err(EditError::Invalid(why)) }
}

/// The drawings of one's own that `edit` has keep what they hide, as the model hides something else from now on.
pub(super) fn set_apart_by(book: &Book, edit: &Edit, stamp: Stamp) -> Vec<Change> {
    let apart = |sheet: &Sheet| {
        let mut head = sheet.head.clone();
        set_apart(book, sheet, &mut head);
        bump(&mut head.meta, stamp);
        Change { before: Some(State::Head(sheet.head.clone())), after: State::Head(head) }
    };
    book.apart_by(edit).map(apart).collect()
}

/// Writes out in `head` all that the drawing hides, where it goes by the model until now.
fn set_apart(book: &Book, sheet: &Sheet, head: &mut SheetHead) {
    if !head.apart && off::is_own(sheet) {
        (head.without, head.solids, head.apart) = (book.layers_out(head), book.solids_out(head), true);
    }
}

impl Writer<'_> {
    /// A new sheet of paper with nothing on it, its place in the stack still to be given.
    fn blank(&self, id: &SheetId, name: String, anchor: Anchor) -> SheetHead {
        SheetHead {
            meta: fresh(&id.0, OrderKey::first(), self.stamp),
            name,
            kind: SheetKind::Paper,
            anchor,
            paper: None,
            veil: DEFAULT_VEIL,
            edge: Edge::Cut,
            rect: None,
            home: None,
            hidden: false,
            without: Vec::new(),
            was: Vec::new(),
            solids: Vec::new(),
            apart: false,
            folder: None,
            locked: false,
            opacity: 1.0,
            title: None,
            print: None,
            legend: false,
            lists: Vec::new(),
            hung: Vec::new(),
            below: 1.0,
            sun: USUAL_SUN,
            family: None,
            shows: None,
            stands: None,
        }
    }

    /// Puts a new sheet over all others.
    fn added(&self, mut head: SheetHead) -> Changed {
        free(self.book.sheet(&SheetId(head.meta.id.clone())).is_some(), &head.meta.id)?;
        head.anchor.check().map_err(EditError::Invalid)?;
        head.meta.order = OrderKey::between(self.book.sheets.last().map(|s| &s.head.meta.order), None)?;
        Ok(made(State::Head(head)))
    }

    pub fn add_sheet(&self, id: &SheetId, name: String, kind: SheetKind, anchor: Anchor) -> Changed {
        self.added(SheetHead { kind, ..self.blank(id, name, anchor) })
    }

    pub fn add_view(&self, id: &SheetId, name: String, frame: Frame, shows: Shows) -> Changed {
        if !matches!(frame, Frame::Plane { .. }) {
            return Err(EditError::Invalid("a view of the solids lies on a plane"));
        }
        self.added(SheetHead { shows: Some(shows), ..self.blank(id, name, section::anchor(id, frame)) })
    }

    pub fn set_shows(&self, sheet: &SheetId, beyond: bool, hidden: bool) -> Changed {
        let head = self.live_head(sheet)?;
        let Some(shows) = head.shows else {
            return Err(EditError::Invalid("only a view of the solids shows what lies beyond its cut"));
        };
        Ok(self.head(head, |h| h.shows = Some(Shows { beyond, hidden, ..shows })))
    }

    pub fn set_home(&self, sheet: &SheetId, home: Option<Home>) -> Changed {
        if let Some(h) = &home {
            h.check().map_err(EditError::Invalid)?;
        }
        Ok(self.head(self.live_head(sheet)?, |h| h.home = home))
    }

    /// The head of a sheet that may become another one: not that of a view that every project has.
    fn own_head(&self, sheet: &SheetId) -> Result<&SheetHead, EditError> {
        let head = self.live_head(sheet)?;
        views::free(head).map(|()| head)
    }

    pub fn rename_sheet(&self, sheet: &SheetId, name: String) -> Changed {
        Ok(self.head(self.own_head(sheet)?, |h| h.name = name))
    }

    /// Puts it in a folder of the lists, which is there by its name alone, or in none.
    pub fn file_sheet(&self, sheet: &SheetId, folder: Option<String>) -> Changed {
        let folder = folder.map(|name| name.trim().to_owned());
        if folder.as_ref().is_some_and(String::is_empty) {
            return Err(EditError::Invalid("a folder needs a name"));
        }
        Ok(self.head(self.live_head(sheet)?, |h| h.folder = folder))
    }

    pub fn delete_sheet(&self, sheet: &SheetId) -> Changed {
        Ok(self.head(self.own_head(sheet)?, |h| h.meta.deleted = true))
    }

    pub fn keep_outlines(&self, sheet: &SheetId) -> Changed {
        let was = live_sheet(self.book, sheet)?;
        views::free(&was.head)?;
        let anchor = placed::outlines_anchor(was);
        let anchor = anchor.ok_or(EditError::Invalid("only a sheet on a plane holds the outlines of solids"))?;
        let blank = self.blank(sheet, was.head.name.clone(), anchor);
        Ok(self.head(&was.head, |h| *h = SheetHead { meta: h.meta.clone(), ..blank }))
    }

    pub fn place_sheet(&self, sheet: &SheetId, frame: Frame) -> Changed {
        let was = live_sheet(self.book, sheet)?;
        views::free(&was.head)?;
        let (Anchor::View { view, .. }, Frame::Plane { .. }, true) = (&was.head.anchor, frame, placed::stands(was))
        else {
            return Err(EditError::Invalid("only a drawing in model mm stands on a plane"));
        };
        let anchor = Anchor::View { view: view.clone(), frame };
        anchor.check().map_err(EditError::Invalid)?;
        Ok(self.head(&was.head, |h| h.anchor = anchor))
    }

    pub fn stand_view(&self, sheet: &SheetId, side: Side) -> Changed {
        Ok(self.head(self.own_head(sheet)?, |h| h.stands = Some(side)))
    }

    pub fn hide_layers(&self, sheet: &SheetId, without: Vec<LayerId>) -> Changed {
        let sheet = live_sheet(self.book, sheet)?;
        // One that was hidden before may be gone since.
        for layer in without.iter().filter(|l| !sheet.head.without.contains(l)) {
            live_layer(self.book, layer)?;
        }
        Ok(self.head(&sheet.head, |h| {
            set_apart(self.book, sheet, h);
            if h.without != without {
                h.was.clear();
            }
            h.without = without;
        }))
    }

    pub fn set_aside(&self, sheet: &SheetId, without: Vec<LayerId>, was: Vec<Hid>) -> Changed {
        let sheet = live_sheet(self.book, sheet)?;
        Ok(self.head(&sheet.head, |h| {
            set_apart(self.book, sheet, h);
            (h.without, h.was) = (without, was);
        }))
    }

    pub fn mark_solids(&self, sheet: &SheetId, mut marks: Vec<Marked>) -> Changed {
        let sheet = live_sheet(self.book, sheet)?;
        if !off::is_own(sheet) || sheet.head.shows.is_none() {
            return Err(EditError::Invalid("only a drawing of one's own that shows solids hides them for itself"));
        }
        // Of one that is gone since nothing is kept.
        let there = |m: &Marked| self.book.part(&m.part).is_some_and(|p| p.def.places.find(m.place).is_some());
        marks.retain(|m| !m.mark.is_none() && there(m));
        Ok(self.head(&sheet.head, |h| {
            set_apart(self.book, sheet, h);
            h.solids = marks;
        }))
    }

    pub fn sheet_state(&self, sheet: &SheetId, hidden: bool, locked: bool, opacity: f64) -> Changed {
        if !(MIN_OPACITY..=1.0).contains(&opacity) {
            return Err(EditError::Invalid("a sheet's opacity must lie within 0..=1"));
        }
        Ok(self.head(self.live_head(sheet)?, |h| (h.hidden, h.locked, h.opacity) = (hidden, locked, opacity)))
    }

    pub fn move_sheet(&self, sheet: &SheetId, above: Option<&SheetId>) -> Changed {
        let head = self.live_head(sheet)?;
        let others: Vec<&OrderKey> =
            self.book.sheets.iter().filter(|s| s.head.meta.id != sheet.0).map(|s| &s.head.meta.order).collect();
        let at = match above {
            Some(a) if a == sheet => return Err(EditError::Invalid("a sheet cannot go above itself")),
            Some(a) => {
                let lo = &self.live_head(a)?.meta.order;
                others.iter().position(|o| *o == lo).map_or(others.len(), |i| i + 1)
            }
            None => 0,
        };
        let order = OrderKey::between(at.checked_sub(1).map(|i| others[i]), others.get(at).copied())?;
        Ok(self.head(head, |h| h.meta.order = order))
    }

    /// What lies behind a sketch stays behind it as a drawing too; other layers of its own would be out of every list.
    pub fn turn_sheet(&self, sheet: &SheetId, kind: SheetKind) -> Changed {
        let head = self.own_head(sheet)?;
        let own = |l: &Layer| l.def.system.as_deref() != Some(placed::BEHIND);
        if kind != SheetKind::Trace && self.book.layers_of(sheet).any(own) {
            return Err(EditError::Invalid("a sketch with layers of its own stays a sketch: remove them first"));
        }
        Ok(self.head(head, |h| (h.kind, h.paper) = (kind, None)))
    }

    pub fn style_sheet(
        &self,
        sheet: &SheetId,
        paper: Option<Stock>,
        veil: f64,
        edge: Edge,
        rect: Option<Rect>,
    ) -> Changed {
        if rect.is_some_and(|r| !(r.min.is_finite() && r.max.is_finite() && r.min.x < r.max.x && r.min.y < r.max.y)) {
            return Err(EditError::Invalid("a sheet's rectangle must be finite and not empty"));
        }
        let head = self.live_head(sheet)?;
        if head.kind != SheetKind::Trace && paper.is_some_and(|p| p.look().trace) {
            return Err(EditError::Invalid("only a sketch lies on tracing paper"));
        }
        let most = paper.unwrap_or_else(|| head.stock()).most_veil();
        if !(0.0..=most).contains(&veil) {
            return Err(EditError::Invalid("veil must lie within 0 and 0.9, or 1 on an opaque paper"));
        }
        Ok(self.head(head, |h| (h.paper, h.veil, h.edge, h.rect) = (paper, veil, edge, rect)))
    }

    pub fn scale_sheet(&self, sheet: &SheetId, scale: Option<f64>) -> Changed {
        let page = live_sheet(self.book, sheet)?;
        let Anchor::Page { .. } = page.head.anchor else {
            return Err(EditError::Invalid("only a sheet has a scale of its own"));
        };
        let anchor = Anchor::Page { scale };
        anchor.check().map_err(EditError::Invalid)?;
        if !placed::holds_views(&anchor) && page.live().any(|i| matches!(i.body, Body::View(_))) {
            return Err(NOT_ITS_PAPER);
        }
        Ok(self.head(&page.head, |h| h.anchor = anchor))
    }

    pub fn title_sheet(&self, sheet: &SheetId, title: Option<Title>) -> Changed {
        let head = self.live_head(sheet)?;
        if title.is_some() {
            on_paper(head, "a title block stands on paper")?;
        }
        Ok(self.head(head, |h| h.title = title))
    }

    pub fn legend_sheet(&self, sheet: &SheetId, legend: bool) -> Changed {
        let head = self.live_head(sheet)?;
        if legend {
            on_paper(head, "a legend stands on paper")?;
        }
        Ok(self.head(head, |h| h.legend = legend))
    }

    pub fn print_in(&self, sheet: &SheetId, print: Option<PrintId>) -> Changed {
        let head = self.live_head(sheet)?;
        if let Some(id) = &print {
            self.live_print(id)?;
            on_paper(head, "a print look is for a sheet of paper")?;
        }
        Ok(self.head(head, |h| h.print = print))
    }

    pub fn list_parts(&self, sheet: &SheetId, of: Question, at: Option<Point2>) -> Changed {
        let head = self.live_head(sheet)?;
        if let Some(at) = at {
            on_paper(head, "a list of parts stands on paper")?;
            if !at.is_finite() {
                return Err(EditError::Invalid("a list of parts stands at a finite point"));
            }
        }
        let mut lists = head.lists.clone();
        match (lists.iter().position(|l| l.of == of), at) {
            (Some(i), Some(at)) => lists[i].at = at,
            (None, Some(at)) => lists.push(List { of, at }),
            (Some(i), None) => drop(lists.remove(i)),
            (None, None) => return Err(EditError::Invalid("the sheet has no such list of parts")),
        }
        Ok(self.head(head, |h| h.lists = lists))
    }

    /// How strong what lies below a sketch shows, from 0 to 1.
    pub fn below(&self, sheet: &SheetId, below: f64) -> Changed {
        let head = self.live_head(sheet)?;
        if head.kind != SheetKind::Trace || !(0.0..=1.0).contains(&below) {
            return Err(EditError::Invalid("what lies below a sketch shows from 0 to 1 strong"));
        }
        Ok(self.head(head, |h| h.below = below))
    }

    /// Where the light on a sheet comes from; a turn is kept from 0 to 360.
    pub fn sun(&self, sheet: &SheetId, [turn, height]: [f64; 2]) -> Changed {
        let head = self.live_head(sheet)?;
        if !turn.is_finite() || !(SUN_HEIGHTS[0]..=SUN_HEIGHTS[1]).contains(&height) {
            return Err(EditError::Invalid("the light is [turn, height] in degrees, its height from 15 to 75"));
        }
        Ok(self.head(head, |h| h.sun = [turn.rem_euclid(360.0), height]))
    }

    /// The files and links that hang on a sketch. One that was made a drawing keeps its own, and they can be taken off.
    pub fn hang(&self, sheet: &SheetId, hung: Vec<Hung>) -> Changed {
        let head = self.live_head(sheet)?;
        if head.kind != SheetKind::Trace && hung.len() >= head.hung.len() {
            return Err(EditError::Invalid("files and links hang on a sketch"));
        }
        if hung.len() > hung::MOST {
            return Err(EditError::Invalid("a sketch holds no more than 100 files and links"));
        }
        hung.iter().try_for_each(Hung::check).map_err(EditError::Invalid)?;
        Ok(self.head(head, |h| h.hung = hung))
    }

    pub fn set_family(&self, sheet: &SheetId, family: Option<Family>) -> Changed {
        let block = open_sheet(self.book, sheet)?;
        if !placed::is_block(block) {
            return Err(EditError::Invalid("named values are a block's"));
        }
        if let Some(family) = &family {
            family.check(block).map_err(EditError::Breaks)?;
        }
        for item in self.book.sheets.iter().filter(|s| !s.head.meta.deleted).flat_map(Sheet::live) {
            if let Body::View(view) = &item.body
                && view.of == *sheet
            {
                check_fit(block, family.as_ref(), &view.fit)?;
            }
        }
        Ok(self.head(&block.head, |h| h.family = family))
    }
}
