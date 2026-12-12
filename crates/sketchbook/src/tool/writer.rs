//! Text and sticky notes.
//!
//! A tap on paper opens a new note there; a tap on a note opens it. While a note is open the client shows a text
//! field over it ([`Status::editing`]) and sends what is typed as [`Act::Text`]; the tool keeps the text and the
//! measured width and commits when the note closes: a tap elsewhere, the tool put down, Enter with a modifier in
//! the client. An emptied note is deleted. Escape drops the change. The pen gives the text its colour; the style's
//! paper makes a sticky note.

use super::{Act, Cx, Draft, Editing, Event, Outcome, Status, Tool, under};
use crate::Point2;
use crate::edit::Edit;
use crate::model::{Body, ItemId, Note, Place, Sticky};
use crate::paint::{self, Geom, Part, SELECT};
use crate::pen::{Pen, Size};

/// How far past a note a tap still opens it, screen px.
const REACH_PX: f64 = 4.0;

/// Text height on screen at the zoom the note is made, px: 13, 18 and 28 at the three former sizes, never under 6.
pub(crate) fn em_px(size: Size) -> f64 {
    size.through(13.0, 18.0, 28.0).max(6.0)
}

/// The note being typed.
#[derive(Clone, Debug, PartialEq)]
struct Open {
    /// The note's item, or `None` for a new one.
    id: Option<ItemId>,
    /// How the note is placed on the sheet (identity for a new one).
    place: Place,
    note: Note,
    /// The widest line in em, as the client measured it.
    width: Option<f64>,
    pen: Pen,
    /// The text when it was opened, to commit nothing when it is unchanged.
    was: String,
}

#[derive(Clone, Debug)]
pub struct Writer {
    sticky: bool,
    open: Option<Open>,
}

impl Writer {
    /// A text tool, or with `sticky` a sticky-note tool.
    pub fn new(sticky: bool) -> Self {
        Self { sticky, open: None }
    }

    /// Opens the note under `p`, if there is one.
    fn open_at(&mut self, p: Point2, cx: &mut Cx) -> bool {
        let ids = under(cx, p, REACH_PX * cx.units_per_px);
        let Some(sheet) = cx.active() else { return false };
        let found = ids.iter().filter_map(|id| sheet.item(id)).find_map(|item| match &item.body {
            Body::Note(n) => Some((item, n.clone())),
            _ => None,
        });
        let Some((item, note)) = found else { return false };
        let (id, place, pen) = (Some(ItemId(item.meta.id.clone())), item.place, item.pen());
        self.open = Some(Open { id, place, was: note.text.clone(), note, width: None, pen });
        true
    }

    /// Opens a new note whose first line starts at `p`.
    fn open_new(&mut self, p: Point2, cx: &Cx) {
        let sticky = self.sticky.then_some(cx.style.sticky);
        let em = em_px(cx.style.pen.size) * cx.units_per_px;
        let m = Note::margin(sticky) * em;
        let note = Note::sized(String::new(), Point2::new(p.x - m, p.y + m), em, Some(0.0), sticky);
        self.open = Some(Open {
            id: None,
            place: Place::IDENTITY,
            note,
            width: Some(0.0),
            pen: cx.style.pen,
            was: String::new(),
        });
    }

    /// Closes the open note and commits it.
    fn close(&mut self, cx: &mut Cx) -> Outcome {
        let Some(open) = self.open.take() else { return Outcome::clear() };
        let sheet = cx.sheet.clone();
        let text = open.note.text.trim_end().to_string();
        let edits = match open.id {
            Some(id) if text.trim().is_empty() => vec![Edit::Delete { sheet, id }],
            Some(_) if text == open.was => Vec::new(),
            Some(id) => {
                let n = &open.note;
                let extent = Note::sized(text.clone(), n.at, n.em, open.width, n.sticky).extent;
                vec![Edit::Retext { sheet, id, text, extent }]
            }
            None if text.trim().is_empty() => Vec::new(),
            None => {
                let n = &open.note;
                let body = Body::Note(Note::sized(text, n.at, n.em, open.width, n.sticky));
                vec![Edit::Add { id: cx.ids.item(cx.book.sheet(cx.sheet)), sheet, pen: open.pen, body }]
            }
        };
        Outcome::commit(edits)
    }

    /// The open note's paper and a thin frame around it; its text is in the client's field. The note as stored
    /// is hidden meanwhile.
    fn draft(&self) -> Outcome {
        let Some(open) = &self.open else { return Outcome::clear() };
        let mut parts: Vec<Part> = paint::note(&open.note, open.pen, &open.place)
            .into_iter()
            .filter(|p| !matches!(p.geom, Geom::Text { .. }))
            .collect();
        if open.note.sticky.is_none() {
            let ring = open.note.corners().map(|c| open.place.apply(c)).to_vec();
            parts.push(Part { geom: Geom::Frame(ring), colour: SELECT });
        }
        Outcome::draft(Draft { parts, hidden: open.id.iter().cloned().collect() })
    }
}

impl Tool for Writer {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        let Event::End { p, tap: Some(_) } = *ev else { return Outcome::default() };
        if self.open.is_some() {
            return self.close(cx);
        }
        if !self.open_at(p.at, cx) {
            self.open_new(p.at, cx);
        }
        self.draft()
    }

    fn finish(&mut self, cx: &mut Cx) -> Outcome {
        self.close(cx)
    }

    fn abort(&mut self) -> Outcome {
        self.open = None;
        Outcome::clear()
    }

    fn busy(&self) -> bool {
        self.open.is_some()
    }

    fn act(&mut self, act: &Act, _cx: &mut Cx) -> Outcome {
        let (Act::Text { text, width }, Some(open)) = (act, &mut self.open) else { return Outcome::default() };
        let n = &open.note;
        open.note = Note::sized(text.clone(), n.at, n.em, *width, n.sticky);
        open.width = *width;
        self.draft()
    }

    fn status(&self) -> Status {
        let editing = self.open.as_ref().map(|o| Editing {
            at: o.place.apply(o.note.text_at()),
            em: o.note.em * o.place.scale(),
            text: o.note.text.clone(),
            paper: o.note.sticky.map(|s: Sticky| paint::sticky(s).to_string()),
            line: false,
        });
        Status { editing, ..Status::default() }
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
