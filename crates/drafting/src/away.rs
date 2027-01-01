//! Lines that are picked on other drawings than the one in hand (2.25, V437). What is done to the model in the drawing in hand is done to
//! each of them where it lies: it goes along a plane of its own drawing, and up or down from it. One that is turned or mirrored out of
//! that goes to another drawing ([`out`]).

mod out;

use crate::refs::Fault;
use crate::selection::{self, carry_row};
use crate::sizes::{By, Carry, Sizes};
use crate::solids;
use crate::solids::scale;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::model::{ItemId, Sheet, SheetId};
use ludwig_book::section;
use ludwig_sketchbook::tool::{Away, Cx, Edge};

const NO_PLACE: &str = "what lies on a page has no place in the model: move it there";

/// Lines, by the drawing they lie on.
pub(crate) type Lines = [(SheetId, Vec<ItemId>)];

/// What a pick or a number makes of the things in hand.
#[derive(Clone, Copy)]
pub(crate) enum Go {
    Carried(Carry),
    Scaled(Sizes),
}

impl Go {
    /// The same for the lines of the drawing in hand.
    pub fn lines(&self) -> Option<By> {
        match self {
            Self::Carried(by) => Some((*by).into()),
            Self::Scaled(sizes) => sizes.lines(),
        }
    }

    /// The same for those of another, by the plane that its heights count from and that of the drawing in hand. `None` where it takes them
    /// out of their plane.
    fn on(&self, zero: &Frame, figure: &Frame) -> Option<By> {
        match self {
            Self::Carried(by) => by.on(zero, figure),
            Self::Scaled(sizes) => scale::on(sizes, zero, figure),
        }
    }

    /// Why lines do not go.
    pub fn refused(&self, fault: &Fault) -> &'static str {
        match (self, fault) {
            (_, Fault::Uneven(_)) => "text and symbols keep their shape: scale them all ways",
            (Self::Scaled(_), _) => "a line cannot get that size",
            _ => "a line cannot stand there",
        }
    }
}

fn leave(on: &Sheet, lines: usize) -> String {
    let name = &on.head.name;
    if lines == 1 {
        return format!("the line on {name} would leave its plane: take it out of what is picked");
    }
    format!("the {lines} lines on {name} would leave their plane: take them out of what is picked")
}

/// What carries lines, which of them lie on another drawing then, each with what it is there, and words for that.
#[derive(Default)]
pub(crate) struct Gone {
    pub edits: Vec<Edit>,
    pub now: Vec<(Away, Away)>,
    pub said: Option<String>,
}

/// What carries these as `go` carries what stands on `figure`, or makes so many copies of them in a row.
pub(crate) fn carry(
    cx: &mut Cx,
    lines: &Lines,
    go: &Go,
    figure: &Frame,
    copy: bool,
    count: u32,
) -> Result<Gone, String> {
    let (mut edits, mut out) = (Vec::new(), out::Out::default());
    for (sheet, ids) in lines {
        let on = cx.book.sheet(sheet).ok_or(NO_PLACE)?;
        let zero = section::zero(on).ok_or(NO_PLACE)?;
        if let Some(by) = go.on(&zero, figure) {
            let more = cx.on(sheet, |cx| carry_row(cx, ids, by, copy, count));
            edits = solids::beside(edits, more.map_err(|fault| go.refused(&fault))?);
        } else if let Go::Carried(by) = go {
            let laid = by.lays(&zero, figure).ok_or(NO_PLACE)?.tidied();
            out.take(cx, on, ids, laid, copy).map_err(|why| why.unwrap_or_else(|| leave(on, ids.len())))?;
        } else {
            return Err(leave(on, ids.len()));
        }
    }
    let gone = out.gone();
    Ok(Gone { edits: solids::beside(edits, gone.edits), ..gone })
}

/// The plane in hand, from which lines of other drawings are carried.
pub(crate) fn figure(cx: &Cx) -> Result<Frame, &'static str> {
    crate::extrude::figure(cx).map(|(_, figure)| figure).map_err(|_| NO_PLACE)
}

/// What these are in the model where each of `all` takes them.
pub(crate) fn edges(cx: &Cx, lines: &Lines, all: &[Go]) -> Vec<Edge> {
    let Ok(figure) = figure(cx) else { return Vec::new() };
    let mut edges = Vec::new();
    for (sheet, ids) in lines {
        let Some((on, zero)) = cx.book.sheet(sheet).and_then(|on| Some((on, section::zero(on)?))) else { continue };
        let (mut along, mut left) = (Vec::new(), Vec::new());
        for go in all {
            match (go.on(&zero, &figure), go) {
                (Some(by), _) => along.push(by),
                (None, Go::Carried(by)) => left.extend(by.lays(&zero, &figure)),
                _ => {}
            }
        }
        edges.extend(selection::edges(cx, on, &selection::gone(on, ids, &along)));
        edges.extend(left.iter().flat_map(|laid| out::edges(cx, on, ids, laid)));
    }
    edges
}
