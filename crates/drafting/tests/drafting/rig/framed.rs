//! The rig's page over two figures: the flat frame of docs/KERNEL.md, and a sill with nothing on it yet.

use super::Rig;
use ludwig_book::edit::{self, Edit, History, Stamp};
use ludwig_book::frame::Frame;
use ludwig_book::model::{Anchor, Body, ItemId, Path, SheetId, SheetKind};
use ludwig_drafting::ENTRIES;
use ludwig_drafting::refs::TOL;
use ludwig_plane::path::{Path as PlanePath, Span};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::tool::catalogue::Catalogue;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

pub fn sid(id: &str) -> SheetId {
    SheetId(id.into())
}

/// Commits edits to the rig's book as one step outside its history.
pub fn commit(r: &mut Rig, edits: Vec<Edit>) {
    let page = r.pad.active_sheet().clone();
    let mut book = r.pad.book().clone();
    edit::commit(&mut book, &mut History::default(), edits, Stamp { nonce: 1, at_ms: 2 }).unwrap();
    r.pad.command(Command::Load { book: book.to_json() }).unwrap();
    r.pad.command(Command::Select { sheet: page.0 }).unwrap();
}

/// A rectangle from its lower left corner to its upper right.
fn rectangle(a: Point2, b: Point2) -> Body {
    let spans = [p(b.x, a.y), b, p(a.x, b.y), a].map(|to| Span::Line { to });
    Body::Path(Path::new(PlanePath::new(a, &spans, TOL).unwrap(), 1.0))
}

pub fn framed() -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    let mut edits = Vec::new();
    for id in ["frame", "sill"] {
        let anchor = Anchor::View { view: "plan".into(), frame: Frame::plan(Default::default()) };
        edits.push(Edit::AddSheet { id: sid(id), name: id.into(), kind: SheetKind::Paper, anchor });
    }
    for id in ["sill", "frame"] {
        edits.push(Edit::MoveSheet { sheet: sid(id), above: None });
    }
    let pen = r.pad.style().pen;
    for (id, body) in [
        ("outline", rectangle(p(0.0, 0.0), p(1200.0, 1450.0))),
        ("opening", rectangle(p(110.0, 200.0), p(1090.0, 1380.0))),
    ] {
        edits.push(Edit::Add { sheet: sid("frame"), id: ItemId(id.into()), pen, layer: None, body });
    }
    commit(&mut r, edits);
    r
}
