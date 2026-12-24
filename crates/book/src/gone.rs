//! What goes along when something is deleted (PLAN OC11d). A solid is its outline with a depth: without the outline it has no
//! body, so it goes in the same step, and no list or count names what nobody can see. What was made with a solid that goes
//! is made without it.

use crate::edit::Edit;
use crate::model::{Book, Part};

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
