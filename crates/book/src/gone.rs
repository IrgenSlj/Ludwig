//! What goes along when something is deleted (OC11d). A solid is its outline with a depth: without the outline it has no
//! body, so it goes in the same step, and no list or count names what nobody can see. What was made with a solid that goes
//! is made without it. What was used up in one that goes, and the lines that came with it, go along.
//!
//! A drawing is the model looked at, so taking it away takes no solid along (V271): what solids are made from stays, on a sheet
//! that is no drawing any more ([`placed::is_outlines`]). It goes with the last of its solids.

use crate::edit::Edit;
use crate::group;
use crate::model::{Book, ItemId, Part, SheetId};
use crate::placed;
use ludwig_math::sorted::sort_by;

/// The solids whose outlines lie on `sheet`.
pub fn made_on<'a>(book: &'a Book, sheet: &'a SheetId) -> impl Iterator<Item = &'a Part> {
    book.parts.iter().filter(move |p| !p.meta.deleted && p.def.of == *sheet)
}

/// `sheet` goes with the layers of its own, and all solids stay as they are.
pub fn drawing(book: &Book, sheet: &SheetId) -> Result<Vec<Edit>, &'static str> {
    if book.sheet(sheet).is_some_and(|s| s.head.stands.is_some()) {
        return Err("every project has this view: it can only be hidden");
    }
    let layers = book.layers_of(sheet).map(|l| Edit::DeleteLayer { id: l.id() });
    let whole = || std::iter::once(Edit::DeleteSheet { sheet: sheet.clone() }).chain(layers).collect();
    let Some(on) = book.sheet(sheet).filter(|_| made_on(book, sheet).next().is_some()) else {
        return Ok(whole());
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

/// `gone`, then what was used up in them (V424): a part that one of them is made with has no look of its own, so it goes along,
/// where nothing that stays is made with it.
pub fn along<'a>(book: &'a Book, gone: &[&'a Part]) -> Vec<&'a Part> {
    let mut all = gone.to_vec();
    let makers: Vec<&Part> = book.parts.iter().filter(|p| !p.meta.deleted && !p.def.with.is_empty()).collect();
    let mut at = 0;
    while let Some(of) = all.get(at).copied() {
        at += 1;
        for used in &of.def.with {
            let goes = |id: &str| all.iter().any(|p| p.meta.id == id);
            let still = |p: &&Part| p.def.with.iter().any(|w| w.part == used.part) && !goes(&p.meta.id);
            if goes(&used.part.0) || makers.iter().any(still) {
                continue;
            }
            all.extend(book.part(&used.part).filter(|p| !p.meta.deleted));
        }
    }
    all
}

/// The parts that stay and were made with one of `gone`, each with those it lets go of.
pub fn made_with<'a>(book: &'a Book, gone: &[&'a Part]) -> Vec<(&'a Part, Vec<&'a Part>)> {
    let goes = |id: &str| gone.iter().find(|p| p.meta.id == id).copied();
    let makers = book.parts.iter().filter(|p| !p.meta.deleted && !p.def.with.is_empty());
    makers
        .filter(|p| goes(&p.meta.id).is_none())
        .map(|of| (of, of.def.with.iter().filter_map(|w| goes(&w.part.0)).collect::<Vec<_>>()))
        .filter(|(_, lets_go)| !lets_go.is_empty())
        .collect()
}

/// What more it takes, beside `edits`, that all of `gone` go: what was used up in them and the lines that are their own go along
/// (V415), and each part that stays and was made with one of them lets go of it first.
pub fn delete(book: &Book, gone: &[&Part], edits: &[Edit]) -> Vec<Edit> {
    if gone.is_empty() {
        return Vec::new();
    }
    let went = |e: &Edit| if let Edit::DeletePart { id } = e { book.part(id) } else { None };
    let went: Vec<&Part> = edits.iter().filter_map(went).collect();
    let all = along(book, &[gone, &went].concat());
    let mut out = Vec::new();
    for (of, lets_go) in made_with(book, &all) {
        let set = |e: &Edit| match e {
            Edit::SetPart { id, def } if *id == of.id() => Some(def.clone()),
            _ => None,
        };
        let mut def = edits.iter().rev().find_map(set).unwrap_or_else(|| of.def.clone());
        def.with.retain(|w| lets_go.iter().all(|p| p.id() != w.part));
        out.push(Edit::SetPart { id: of.id(), def });
    }
    let new = all.iter().filter(|p| went.iter().all(|w| w.meta.id != p.meta.id));
    out.extend(new.map(|p| Edit::DeletePart { id: p.id() }));
    let lines = own_lines(book, &all, edits);
    out.extend(lines);
    out
}

/// The lines that are the own of `gone`, but for those that a solid that stays is drawn by, and what is locked.
fn own_lines(book: &Book, gone: &[&Part], edits: &[Edit]) -> Vec<Edit> {
    type Line<'a> = (&'a SheetId, &'a ItemId);
    let order = |a: &Line, b: &Line| (&a.0.0, &a.1.0).cmp(&(&b.0.0, &b.1.0));
    let mut own: Vec<Line> = gone.iter().flat_map(|p| p.own.iter().map(|line| (&p.def.of, line))).collect();
    if own.is_empty() {
        return Vec::new();
    }
    sort_by(&mut own, order);
    own.dedup();
    let goes = |p: &Part| gone.iter().any(|g| g.meta.id == p.meta.id);
    let drawn =
        |p: &'_ Part| p.def.drawn().any(|line| own.binary_search_by(|at| order(at, &(&p.def.of, line))).is_ok());
    let stay: Vec<&Part> = book.parts.iter().filter(|p| !p.meta.deleted && drawn(p) && !goes(p)).collect();
    // What stays, and what `edits` take away already.
    let used = |of: &SheetId, line: &ItemId| {
        stay.iter().any(|p| p.def.of == *of && p.def.drawn().any(|l| l == line))
            || edits.iter().any(|e| matches!(e, Edit::Delete { sheet, id } if sheet == of && id == line))
    };
    let mut out = Vec::new();
    for of in own.chunk_by(|a, b| a.0 == b.0) {
        let sheet = of[0].0;
        let Some(on) = book.sheet(sheet).filter(|s| !s.head.meta.deleted && !s.head.locked) else { continue };
        let there = |line: &ItemId| on.item(line).is_some_and(|i| !i.meta.deleted);
        let mut lines: Vec<ItemId> =
            of.iter().map(|(_, line)| *line).filter(|line| there(line) && !used(sheet, line)).cloned().collect();
        group::free(book, on, &mut lines);
        out.extend(lines.into_iter().map(|id| Edit::Delete { sheet: sheet.clone(), id }));
    }
    out
}
