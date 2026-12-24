//! Text, sticky notes and a drawing's labels.
//!
//! A tap on paper opens a new note there; a tap on a note opens it. While a note is open the client shows a text
//! field over it ([`Status::editing`]) and sends what is typed as [`Act::Text`]; the tool keeps the text and the
//! measured width and commits when the note closes: a tap elsewhere, the tool put down, Enter with a modifier in
//! the client. An emptied note is deleted. Escape drops the change. The pen gives the text its colour; the style's
//! paper makes a sticky note. A label is typed the same way and drawn in the lettering once it closes; one with a
//! character the lettering lacks is kept in the hand's font, and the person is told.

use super::talk::{Talk, Where};
use super::{Act, Cx, Draft, Editing, Event, GUIDE, Outcome, Status, Tool, under};
use crate::{Point2, Vec2};
use ludwig_book::edit::Edit;
use ludwig_book::model::{BASELINE, Body, CAPITAL, ItemId, NOTE_LINE, Note, Place, Sticky};
use ludwig_book::paint::{self, Geom, Part, SELECT};
use ludwig_book::pen::Pen;
use ludwig_book::typed;
use ludwig_plane::letter;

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

/// What a tap on bare paper opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Writes {
    Note,
    Sticky,
    Label,
    /// A label on a typewriter's type.
    Typed,
}

pub(crate) const NOT_LETTERED: &str =
    "the lettering lacks a character here: the label stays in the hand's font, and a page leaves it out";

/// The machine under the line being typed: its scale, a mark to a cell and a long one to every tenth, and the guide's two
/// ears beside the cell that is struck next.
fn carriage(n: &Note, place: &Place) -> Vec<Part> {
    let (rows, last) = n.text.split('\n').enumerate().last().unwrap_or((0, ""));
    let next = last.chars().count();
    let cell = typed::PITCH * CAPITAL;
    let put = |x: f64, y: f64| {
        place.apply(n.text_at() + Vec2::new(x * cell, -(rows as f64 * NOTE_LINE + BASELINE + y)) * n.em)
    };
    let mut marks = vec![[put(0.0, SCALE), put((next + AHEAD) as f64, SCALE)]];
    marks.extend((0..=next + AHEAD).map(|i| {
        let long = if i % 10 == 0 {
            0.22
        } else if i % 5 == 0 {
            0.15
        } else {
            0.08
        };
        [put(i as f64, SCALE), put(i as f64, SCALE + long)]
    }));
    let at = next as f64;
    let ears = [(at, -0.35), (at + 1.0, 0.35)].into_iter();
    let ears = ears.flat_map(|(x, out)| [[put(x, SCALE), put(x, 0.0)], [put(x, 0.0), put(x + out, -0.25)]]).collect();
    let width = 0.035 * n.em * place.scale();
    vec![
        Part { geom: Geom::Lines { segs: marks, width: width * 0.7 }, colour: GUIDE },
        Part { geom: Geom::Lines { segs: ears, width: 2.2 * width }, colour: SELECT },
    ]
}

/// How far under the base line the scale lies, in em, and how many cells it runs on past the last letter.
const SCALE: f64 = 0.3;
const AHEAD: usize = 12;

/// How wide a line of a sticky note and of plain words may be typed, in em: the one makes a square of some nine lines, the
/// other holds about as many letters as an eye follows.
const SQUARE: f64 = 12.0;
const LINE: f64 = 30.0;

#[derive(Clone, Debug)]
pub struct Writer {
    writes: Writes,
    open: Option<Open>,
}

impl Writer {
    pub fn new(writes: Writes) -> Self {
        Self { writes, open: None }
    }

    /// Opens the note under `p`, if there is one.
    fn open_at(&mut self, p: Point2, cx: &mut Cx) -> bool {
        let ids = under(cx, p);
        let Some(sheet) = cx.active() else { return false };
        let found = ids.iter().filter_map(|id| sheet.item(id)).find_map(|item| match &item.body {
            Body::Note(n) => Some((item, n.clone())),
            _ => None,
        });
        let Some((item, note)) = found else { return false };
        let (id, place, pen) = (Some(ItemId(item.meta.id.clone())), item.place, cx.book.pen(item));
        self.open = Some(Open { id, place, was: note.text.clone(), note, width: None, pen });
        true
    }

    /// Opens a new note whose first line starts at `p`.
    fn open_new(&mut self, p: Point2, cx: &Cx) {
        let sticky = (self.writes == Writes::Sticky).then_some(cx.style.sticky);
        let paper = cx.active().and_then(|s| s.head.anchor.paper_per_unit());
        let em = match (self.writes, paper) {
            (Writes::Typed, Some(k)) => typed::em(cx.style.pen.size) / k,
            _ => cx.em(),
        };
        let m = Note::margin(sticky) * em;
        let at = Point2::new(p.x - m, p.y + m);
        let note = match self.writes {
            Writes::Typed => Note::typed(String::new(), at, em),
            Writes::Label => Note { lettered: true, ..Note::sized(String::new(), at, em, Some(0.0), None) },
            Writes::Note | Writes::Sticky => Note::sized(String::new(), at, em, Some(0.0), sticky),
        };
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
        let note = open.note.saying(text.clone(), open.width);
        let lacking = note.lettered && note.text.split('\n').any(|l| letter::width(l, CAPITAL).is_err());
        let edits = match open.id {
            Some(id) if text.trim().is_empty() => vec![Edit::Delete { sheet, id }],
            Some(_) if text == open.was => Vec::new(),
            Some(id) => vec![Edit::Retext { sheet, id, text, extent: note.extent }],
            None if text.trim().is_empty() => Vec::new(),
            None => {
                let body = Body::Note(note);
                vec![Edit::Add {
                    id: cx.ids.item(cx.book.sheet(cx.sheet)),
                    sheet,
                    pen: open.pen,
                    layer: cx.layer.clone(),
                    body,
                }]
            }
        };
        let refusal = (lacking && !edits.is_empty()).then_some(NOT_LETTERED);
        Outcome { refusal, ..Outcome::commit(edits) }
    }

    /// The open note's paper and a thin frame around it; its text is in the client's field. The note as stored
    /// is hidden meanwhile.
    fn draft(&self) -> Outcome {
        let Some(open) = &self.open else { return Outcome::clear() };
        // A typewriter strikes each letter as its key goes down; a label is lettered once it closes.
        let paper = Note { lettered: open.note.typed, ..open.note.clone() };
        let mut parts: Vec<Part> = paint::note(&paper, open.pen, &open.place)
            .into_iter()
            .filter(|p| !matches!(p.geom, Geom::Text { .. }))
            .collect();
        if open.note.typed {
            parts.extend(carriage(&open.note, &open.place));
        } else if open.note.sticky.is_none() {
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
        open.note = open.note.saying(text.clone(), *width);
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
            cell: (o.note.typed && typed::has(&o.note.text)).then_some(typed::PITCH * CAPITAL),
            wrap: (!o.note.lettered && !o.note.typed).then_some(if o.note.sticky.is_some() { SQUARE } else { LINE }),
        });
        Status { editing, ..Status::default() }
    }

    fn talk(&self, _at: &Where) -> Talk {
        // Once it is being typed, what to do is known and the hint would lie on the words.
        Talk::new(match self.writes {
            _ if self.open.is_some() => "",
            Writes::Typed => "Click where the line starts, then type · click beside it to finish",
            _ => "Click where the words start, then type",
        })
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
