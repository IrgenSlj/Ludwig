//! What goes along when something is deleted (OC11d). A solid is its outline with a depth: without the outline it has no
//! body, so it goes in the same step, and no list or count names what nobody can see. What was made with a solid that goes
//! is made without it.
//!
//! A drawing is the model looked at, so taking it away takes no solid along (V271): what solids are made from stays, on a sheet
//! that is no drawing any more ([`placed::is_outlines`]). It goes with the last of its solids.

use crate::edit::Edit;
use crate::model::{Book, ItemId, Part, SheetId};
use crate::placed;

/// The solids whose outlines lie on `sheet`.
pub fn made_on<'a>(book: &'a Book, sheet: &'a SheetId) -> impl Iterator<Item = &'a Part> {
    book.parts.iter().filter(move |p| !p.meta.deleted && p.def.of == *sheet)
}

/// `sheet` goes, and all solids stay as they are.
pub fn drawing(book: &Book, sheet: &SheetId) -> Result<Vec<Edit>, &'static str> {
    if book.sheet(sheet).is_some_and(|s| s.head.stands.is_some()) {
        return Err("every project has this view: it can only be hidden");
    }
    let whole = || Edit::DeleteSheet { sheet: sheet.clone() };
    let Some(on) = book.sheet(sheet).filter(|_| made_on(book, sheet).next().is_some()) else {
        return Ok(vec![whole()]);
    };
    if placed::is_outlines(on) {
        return Err("it holds the outlines of solids, and goes with the last of them");
    }
    let used: Vec<&ItemId> = made_on(book, sheet).flat_map(|p| p.def.drawn()).collect();
    let rest = on.live().map(|i| ItemId(i.meta.id.clone())).filter(|id| !used.contains(&id));
    let goes = rest.map(|id| Edit::Delete { sheet: sheet.clone(), id });
    Ok(std::iter::once(Edit::KeepOutlines { sheet: sheet.clone() }).chain(goes).collect())
}

/// The sheets of outlines that `edits` leave without a solid, but for the one that is open.
pub fn emptied(book: &Book, edits: &[Edit], open: &SheetId) -> Vec<Edit> {
    let goes = |p: &Part| edits.iter().any(|e| matches!(e, Edit::DeletePart { id } if *id == p.id()));
    let empty = |id: &SheetId| made_on(book, id).any(goes) && made_on(book, id).all(goes);
    let sheets = book.sheets.iter().filter(|s| !s.head.meta.deleted && placed::is_outlines(s)).map(|s| s.id());
    sheets.filter(|id| id != open && empty(id)).map(|sheet| Edit::DeleteSheet { sheet }).collect()
}

/// The solids of `book` that `edits` leave without an outline. A hole that goes only fills up.
pub fn bodiless<'a>(book: &'a Book, edits: &[Edit]) -> Vec<&'a Part> {
    let left = |part: &&Part| {
        let goes =
            |e: &Edit| matches!(e, Edit::Delete { sheet, id } if *sheet == part.def.of && *id == part.def.outline);
        // One that is deleted here, or that gets another outline, needs nothing more.
        let settled = |e: &Edit| match e {
            Edit::DeletePart { id } => *id == part.id(),
            Edit::SetPart { id, def } => *id == part.id() && def.outline != part.def.outline,
            _ => false,
        };
        edits.iter().any(goes) && !edits.iter().any(settled)
    };
    book.parts.iter().filter(|p| !p.meta.deleted).filter(left).collect()
}

/// The parts that stay and were made with one of `gone`, each with those it lets go of.
pub fn made_with<'a>(book: &'a Book, gone: &[&'a Part]) -> Vec<(&'a Part, Vec<&'a Part>)> {
    let goes = |id: &str| gone.iter().find(|p| p.meta.id == id).copied();
    let stays = book.parts.iter().filter(|p| !p.meta.deleted && goes(&p.meta.id).is_none());
    stays
        .map(|of| (of, of.def.with.iter().filter_map(|w| goes(&w.part.0)).collect::<Vec<_>>()))
        .filter(|(_, lets_go)| !lets_go.is_empty())
        .collect()
}

/// All of `gone` go, and each part that stays and was made with one of them lets go of it first.
pub fn delete(book: &Book, gone: &[&Part]) -> Vec<Edit> {
    let mut edits = Vec::new();
    for (of, lets_go) in made_with(book, gone) {
        let mut def = of.def.clone();
        def.with.retain(|w| lets_go.iter().all(|p| p.id() != w.part));
        edits.push(Edit::SetPart { id: of.id(), def });
    }
    edits.extend(gone.iter().map(|p| Edit::DeletePart { id: p.id() }));
    edits
}
