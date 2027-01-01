//! Lines that are picked on other drawings than the one in hand (2.25, V437): each goes as far in the model as what is in hand does, so
//! what goes along one drawing leaves the plane of another.

use crate::selection::{self, carry_row};
use crate::sizes::{By, Carry};
use crate::solids;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::model::{ItemId, Sheet, SheetId};
use ludwig_book::{Vec3, section};
use ludwig_plane::place::Motion;
use ludwig_sketchbook::Vec2;
use ludwig_sketchbook::tool::{Cx, Edge};

const NO_PLACE: &str = "what lies on a page has no place in the model: move it there";

/// Lines, by the drawing they lie on.
pub(crate) type Lines = [(SheetId, Vec<ItemId>)];

/// A way in the model as a drawing has it: along its plane, and so far off it. `None` on a page.
fn there(sheet: &Sheet, way: Vec3) -> Option<Carry> {
    let Frame::Plane { u, v, .. } = section::zero(sheet)? else { return None };
    Some(Carry { motion: Motion::moved(Vec2::new(way.dot(u), way.dot(v))), rise: way.dot(u.cross(v)) })
}

/// The edits that carry these as `by` carries what is on the drawing in hand, or that make so many copies of them in a row.
pub(crate) fn carry(cx: &mut Cx, lines: &Lines, by: &Carry, copy: bool, count: u32) -> Result<Vec<Edit>, &'static str> {
    let mut edits = Vec::new();
    for (sheet, ids) in lines {
        let way = solids::gone(cx, by).ok_or(NO_PLACE)?;
        let by = cx.book.sheet(sheet).and_then(|on| there(on, way)).ok_or(NO_PLACE)?;
        let more = cx.on(sheet, |cx| carry_row(cx, ids, by.into(), copy, count));
        edits = solids::beside(edits, more.map_err(|_| "a line cannot stand there")?);
    }
    Ok(edits)
}

/// What these are in the model where each of `all` takes them.
pub(crate) fn edges(cx: &Cx, lines: &Lines, all: &[Carry]) -> Vec<Edge> {
    let mut edges = Vec::new();
    for (sheet, ids) in lines {
        let Some(on) = cx.book.sheet(sheet) else { continue };
        let all: Vec<By> = all.iter().filter_map(|by| Some(there(on, solids::gone(cx, by)?)?.into())).collect();
        edges.extend(selection::edges(cx, on, &selection::gone(on, ids, &all)));
    }
    edges
}
