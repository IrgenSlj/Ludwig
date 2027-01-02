//! A sketch once more (2.7): over the same drawing, with its paper, its layers and all that lies on it. The marks keep their ids, as
//! ids are a sheet's own, so what names another mark (a dimension, a group) names its copy on the copy.

use crate::edit::Edit;
use crate::layer::{LayerDef, LayerId};
use crate::model::{Body, Book, Item, ItemId, SheetId, SheetKind, USUAL_SUN};
use crate::placed::{BEHIND, behind};
use crate::section;

/// The edits that lay the sketch `of` once more right above itself, as `id` and called `name`; `fresh` gives an id to each of its
/// layers. It can be drawn on and is shown, whatever `of` is.
pub fn sketch(
    book: &Book,
    of: &SheetId,
    id: &SheetId,
    name: &str,
    mut fresh: impl FnMut() -> LayerId,
) -> Result<Vec<Edit>, &'static str> {
    let on = book.sheet(of).filter(|s| !s.head.meta.deleted && s.head.kind == SheetKind::Trace);
    let on = on.ok_or("only a sketch is copied with its layers: pick one")?;
    let (head, sheet) = (&on.head, || id.clone());
    let mut edits = vec![
        Edit::AddSheet { id: sheet(), name: name.into(), kind: head.kind, anchor: head.anchor.clone() },
        Edit::StyleSheet { sheet: sheet(), paper: head.paper, veil: head.veil, edge: head.edge, rect: head.rect },
        Edit::SheetState { sheet: sheet(), hidden: false, locked: false, opacity: head.opacity },
        Edit::MoveSheet { sheet: sheet(), above: Some(of.clone()) },
    ];
    edits.extend(head.folder.clone().map(|folder| Edit::FileSheet { sheet: sheet(), folder: Some(folder) }));
    edits.extend((head.below != 1.0).then(|| Edit::Below { sheet: sheet(), below: head.below }));
    edits.extend((head.sun != USUAL_SUN).then(|| Edit::Sun { sheet: sheet(), sun: head.sun }));
    edits.extend((!head.hung.is_empty()).then(|| Edit::Hang { sheet: sheet(), hung: head.hung.clone() }));
    edits.extend(head.home.is_some().then(|| Edit::SetHome { sheet: sheet(), home: head.home }));

    // Its own layers, and the one a background of before 2027 lies on, which does not say whose it is.
    let mut layers: Vec<_> = book.layers_of(of).collect();
    for old in on.live().filter_map(|i| behind(book, i)) {
        if layers.iter().all(|l| l.meta.id != old.meta.id) {
            layers.push(old);
        }
    }
    let twins: Vec<(LayerId, LayerId, LayerDef)> = layers
        .iter()
        .map(|l| {
            let mut def = LayerDef { of: Some(sheet()), ..l.def.clone() };
            if behind_one(&l.def) {
                (def.name, def.system) = (name.into(), Some(BEHIND.into()));
            }
            (l.id(), fresh(), def)
        })
        .collect();
    // Nothing is laid on a locked layer, so they are locked when all is there.
    edits.extend(
        twins
            .iter()
            .map(|(_, to, def)| Edit::AddLayer { id: to.clone(), def: LayerDef { locked: false, ..def.clone() } }),
    );

    // A dimension asks for the view it is read through, so views come first; then each goes where it lay.
    let marks: Vec<&Item> = on.live().collect();
    let (views, rest): (Vec<&Item>, Vec<&Item>) = marks.iter().copied().partition(|i| matches!(i.body, Body::View(_)));
    let called = |i: &Item| ItemId(i.meta.id.clone());
    for item in views.iter().chain(&rest) {
        let ink = book.ink(item);
        let layer = ink
            .layer
            .map(|was| twins.iter().find(|(from, ..)| *from == was).map_or(was.clone(), |(_, to, _)| to.clone()));
        edits.push(Edit::Add { sheet: sheet(), id: called(item), pen: ink.pen, layer, body: item.body.clone() });
        if !item.place.is_identity() {
            edits.push(Edit::Place { sheet: sheet(), id: called(item), place: item.place });
        }
        if item.high != section::unsaid(on) {
            edits.push(Edit::Lift { sheet: sheet(), id: called(item), high: item.high });
        }
        if item.tied.is_some() {
            edits.push(Edit::Tie { sheet: sheet(), id: called(item), group: item.tied.clone() });
        }
    }
    let marked = marks.iter().filter(|i| !i.mark.is_none());
    let marked: Vec<Edit> =
        marked.map(|i| Edit::MarkItem { sheet: sheet(), id: called(i), mark: i.mark.clone() }).collect();
    if !views.is_empty() {
        edits.extend(marks.iter().map(|i| Edit::Raise { sheet: sheet(), id: called(i) }));
    }
    edits.extend(marked);
    edits.extend(twins.into_iter().filter(|(.., def)| def.locked).map(|(_, id, def)| Edit::SetLayer { id, def }));
    Ok(edits)
}

fn behind_one(def: &LayerDef) -> bool {
    def.system.as_deref() == Some(BEHIND) || def.name == BEHIND
}
