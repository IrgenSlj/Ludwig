//! One edit as the change it makes: the checks it must pass and the whole sheet head or item it writes.

use super::index::Index;
use super::{Change, Edit, EditError, MAX_NOTE, Stamp, State, bump, fresh};
use crate::Point2;
use crate::eye::{Eye, EyeId};
use crate::family::{Family, Fit};
use crate::frame::Frame;
use crate::hatch;
use crate::layer::{Layer, LayerId, Layered};
use crate::level::{Level, LevelId};
use crate::list::List;
use crate::model::{
    Anchor, Body, Book, DEFAULT_VEIL, Dimension, DimensionKind, Edge, Hatch, Item, ItemId, MAX_VEIL, MIN_OPACITY,
    Measure, Note, Number, Path, Place, Sheet, SheetHead, SheetId, SheetKind, View,
};
use crate::order::OrderKey;
use crate::part::{Part, PartId};
use crate::pen::{Pen, Size};
use crate::placed;
use crate::prints::{Print, PrintId};
use crate::section;
use crate::spans;

/// How far from 1 the scale of a view's place may lie: turns are composed in floating point.
const RIGID: f64 = 1e-9;

const NO_PART: &str = "a view shows a part of its figure: a box in model mm, wider and higher than nothing";

pub(super) fn live_sheet<'a>(book: &'a Book, id: &SheetId) -> Result<&'a Sheet, EditError> {
    book.sheet(id).filter(|s| !s.head.meta.deleted).ok_or_else(|| EditError::NoSheet(id.clone()))
}

/// A live sheet whose items may change.
fn open_sheet<'a>(book: &'a Book, id: &SheetId) -> Result<&'a Sheet, EditError> {
    let s = live_sheet(book, id)?;
    if s.head.locked { Err(EditError::Locked(s.head.name.clone())) } else { Ok(s) }
}

fn drafted(item: &Item) -> Result<&Path, EditError> {
    let Body::Path(p) = &item.body else { return Err(EditError::Invalid("only a drafted path is reshaped")) };
    Ok(p)
}

/// A new sheet of paper with nothing on it, its place in the stack still to be given.
fn head(id: SheetId, name: String, anchor: Anchor, stamp: Stamp) -> SheetHead {
    SheetHead {
        meta: fresh(&id.0, OrderKey::first(), stamp),
        name,
        kind: SheetKind::Paper,
        anchor,
        paper: None,
        veil: DEFAULT_VEIL,
        edge: Edge::Cut,
        rect: None,
        home: None,
        hidden: false,
        locked: false,
        opacity: 1.0,
        title: None,
        print: None,
        legend: false,
        lists: Vec::new(),
        family: None,
        shows: None,
    }
}

/// The change that puts a new sheet over all others.
fn added(book: &Book, mut head: SheetHead) -> Result<Change, EditError> {
    if book.sheet(&SheetId(head.meta.id.clone())).is_some() {
        return Err(EditError::Exists(head.meta.id));
    }
    head.anchor.check().map_err(EditError::Invalid)?;
    head.meta.order = OrderKey::between(book.sheets.last().map(|s| &s.head.meta.order), None)?;
    Ok(Change { before: None, after: State::Head(head) })
}

fn live_item(book: &Book, index: &mut Index, sheet: &SheetId, id: &ItemId) -> Result<Item, EditError> {
    let s = open_sheet(book, sheet)?;
    let item = index.find(s, &id.0).map(|at| &s.items[at]);
    let item = item.filter(|i| !i.meta.deleted).ok_or_else(|| EditError::NoItem(id.clone()))?;
    book.layer_of(item).map_or(Ok(()), open_layer)?;
    Ok(item.clone())
}

fn live_layer<'a>(book: &'a Book, id: &LayerId) -> Result<&'a Layer, EditError> {
    book.layer(id).filter(|l| !l.meta.deleted).ok_or_else(|| EditError::NoLayer(id.clone()))
}

/// A layer whose items may change.
fn open_layer(layer: &Layer) -> Result<(), EditError> {
    if layer.def.locked { Err(EditError::Locked(layer.def.name.clone())) } else { Ok(()) }
}

pub(super) fn top(sheet: &Sheet) -> Result<OrderKey, EditError> {
    Ok(OrderKey::between(sheet.items.last().map(|i| &i.meta.order), None)?)
}

/// Under all there is on a sheet.
pub(super) fn bottom(sheet: &Sheet) -> Result<OrderKey, EditError> {
    Ok(OrderKey::between(None, sheet.items.first().map(|i| &i.meta.order))?)
}

fn check_place(p: &Place) -> Result<(), EditError> {
    let ok = p.a.is_finite() && p.b.is_finite() && p.t.is_finite() && p.scale() > 1e-9;
    if ok { Ok(()) } else { Err(EditError::Invalid("placement must be finite with a non-zero scale")) }
}

fn finite(points: &[Point2]) -> bool {
    points.iter().all(|p| p.is_finite())
}

fn check_scale(scale: f64) -> Result<(), EditError> {
    if scale.is_finite() && scale > 0.0 { Ok(()) } else { Err(EditError::Invalid("scale must be positive")) }
}

const NOT_RIGID: EditError = EditError::Invalid("a view turns and moves; its size is its scale, the N of 1:N");

/// Why a view cannot lie on a sheet of that anchor.
const NOT_ITS_PAPER: EditError =
    EditError::Invalid("a view lies on paper with no scale of its own, as the scale is the view's");

/// A view lies on paper and a copy on a figure. Both show a plane, and no figure shows itself, through others either.
fn check_view(book: &Book, page: &Sheet, view: &View) -> Result<(), EditError> {
    let figure = live_sheet(book, &view.of)?;
    if !placed::is_figure(figure) {
        return Err(EditError::Invalid("a view shows a sheet on a plane, drawn in model mm"));
    }
    check_fit(figure, figure.head.family.as_ref(), &view.fit)?;
    match view.copy {
        false if placed::holds_views(&page.head.anchor) => Ok(()),
        false => Err(NOT_ITS_PAPER),
        true if !placed::is_figure(page) => Err(EditError::Invalid("a copy lies on a figure; on paper place a view")),
        true if placed::shows_sheet(book, &view.of, &page.id()) => {
            Err(EditError::Invalid("that block holds this figure, which would be in itself"))
        }
        true => Ok(()),
    }
}

const NO_TYPE: &str = "only a copy has a type or values of its own; a view on paper shows the block as drawn";

/// Whether a block can be drawn at what a copy asks of it.
fn check_fit(block: &Sheet, family: Option<&Family>, fit: &Fit) -> Result<(), EditError> {
    match family {
        _ if fit.is_drawn() => Ok(()),
        Some(family) => family.fits(block, fit, fit.kind.as_deref().unwrap_or("")).map_err(EditError::Breaks),
        None => Err(EditError::Breaks(format!("{} has no named values", block.head.name))),
    }
}

pub(super) fn check_body(body: &Body, size: Size) -> Result<(), EditError> {
    match body {
        Body::Stroke(s) => {
            if s.stabilization.is_some_and(|percent| percent > 100) {
                return Err(EditError::Invalid("stabilization is 0 to 100 percent"));
            }
            if s.samples.is_empty() {
                return Err(EditError::Invalid("a stroke needs a sample"));
            }
            // Each place no earlier than the one before it.
            let mut at = 0.0;
            if !s.kept.iter().flatten().all(|&to| to.is_finite() && std::mem::replace(&mut at, to) <= to) {
                return Err(EditError::Invalid("the stretches of a stroke follow each other along it"));
            }
            check_scale(s.scale)?;
            let ok = s.samples.iter().all(|x| {
                x.at.is_finite() && (0.0..=1.0).contains(&x.pressure) && x.tilt_deg.is_finite() && x.t_ms.is_finite()
            });
            if ok { Ok(()) } else { Err(EditError::Invalid("samples must be finite, pressure within 0..=1")) }
        }
        Body::Line(l) => {
            check_scale(l.scale)?;
            let least = if l.closed { 3 } else { 2 };
            if l.vertices.len() < least || !finite(&l.vertices) {
                return Err(EditError::Invalid("a line needs two finite vertices, a closed one three"));
            }
            Ok(())
        }
        Body::Construction(c) => {
            let unit = c.along.is_finite() && (c.along.length() - 1.0).abs() <= 1e-9;
            let ok = c.at.is_finite() && unit && c.path().is_some();
            if ok {
                Ok(())
            } else {
                Err(EditError::Invalid("a construction line has a point in model space and a direction"))
            }
        }
        // Its curves were checked when it was made.
        Body::Path(p) => check_scale(p.scale),
        Body::Hatch(f) => {
            check_scale(f.scale)?;
            hatch::fault(f, size).map_or(Ok(()), |why| Err(EditError::Invalid(why)))
        }
        Body::Note(n) => {
            let ok = n.at.is_finite() && n.extent.is_finite() && n.extent.x >= 0.0 && n.extent.y >= 0.0;
            if !(ok && n.em.is_finite() && n.em > 0.0) {
                return Err(EditError::Invalid("a note's position and size must be finite, its size not negative"));
            }
            if n.text.trim().is_empty() || n.text.len() > MAX_NOTE {
                return Err(EditError::Invalid("a note holds some text, at most 4000 bytes"));
            }
            Ok(())
        }
        Body::Dimension(d) => {
            check_scale(d.scale)?;
            let level = matches!(d.kind, DimensionKind::Level(_));
            let apart = d.a != d.b || level;
            let ok = d.a.is_finite() && d.b.is_finite() && apart && d.em.is_finite() && d.em > 0.0;
            let third = d.c.is_some() == d.kind.three() && d.c.is_none_or(|c| c.is_finite() && c != d.a);
            let along = match d.kind {
                DimensionKind::Linear(v) | DimensionKind::Level(v) => v.is_finite() && (v.length() - 1.0).abs() <= 1e-9,
                _ => true,
            };
            let measures = match d.measure() {
                Measure::Length(x) | Measure::Angle(x) => x > 0.0,
                Measure::Height(x) => x.is_finite() && d.at.is_some(),
            };
            let kept = d.on.iter().flatten().all(|on| !on.curves().is_empty()) && (d.c.is_some() || d.on[2].is_none());
            if ok
                && third
                && along
                && measures
                && kept
                && d.at.is_none_or(|p| p.is_finite())
                && d.text.len() <= MAX_NOTE
            {
                Ok(())
            } else {
                Err(EditError::Invalid(
                    "a dimension's points must be finite and apart along it, a third only for an angle or an arc \
                     length, each kept on a curve if kept at all, its direction a unit vector, its size positive, its \
                     number at most 4000 bytes; a level mark has a place to stand",
                ))
            }
        }
        Body::View(v) => match v.within {
            Some(r) if !r.is_open() || v.copy => Err(EditError::Invalid(NO_PART)),
            _ if !v.copy && !v.fit.is_drawn() => Err(EditError::Invalid(NO_TYPE)),
            _ if v.mirrored && !v.copy => Err(EditError::Invalid("a view on paper is not mirrored")),
            _ => check_scale(v.scale),
        },
        Body::Image(i) => {
            let side = 1..=crate::model::Image::MAX;
            if crate::model::Image::named(&i.hash) && side.contains(&i.w) && side.contains(&i.h) {
                Ok(())
            } else {
                Err(EditError::Invalid("an image is named by 64 lower-case hex digits, each side 1 to 16384 pixels"))
            }
        }
    }
}

pub(super) fn change_for(book: &Book, index: &mut Index, edit: Edit, stamp: Stamp) -> Result<Change, EditError> {
    let item_change = |sheet: SheetId, mut item: Item, f: &dyn Fn(&mut Item)| {
        let before = Some(State::Item(sheet.clone(), item.clone()));
        f(&mut item);
        bump(&mut item.meta, stamp);
        Change { before, after: State::Item(sheet, item) }
    };
    let live_part =
        |id: &PartId| book.part(id).filter(|p| !p.meta.deleted).cloned().ok_or_else(|| EditError::NoPart(id.clone()));
    let part_change = |mut part: Part, f: &dyn Fn(&mut Part)| {
        let before = Some(State::Part(part.clone()));
        f(&mut part);
        bump(&mut part.meta, stamp);
        Change { before, after: State::Part(part) }
    };
    let layer_change = |mut layer: Layer, f: &dyn Fn(&mut Layer)| {
        let before = Some(State::Layer(layer.clone()));
        f(&mut layer);
        bump(&mut layer.meta, stamp);
        Change { before, after: State::Layer(layer) }
    };
    let live_print =
        |id: &PrintId| book.live_prints().find(|p| p.meta.id == id.0).ok_or_else(|| EditError::NoPrint(id.clone()));
    let print_change = |print: &Print, f: &dyn Fn(&mut Print)| {
        let mut after = print.clone();
        f(&mut after);
        bump(&mut after.meta, stamp);
        Change { before: Some(State::Print(print.clone())), after: State::Print(after) }
    };
    let live_eye =
        |id: &EyeId| book.live_eyes().find(|e| e.meta.id == id.0).ok_or_else(|| EditError::NoEye(id.clone()));
    let eye_change = |eye: &Eye, f: &dyn Fn(&mut Eye)| {
        let mut after = eye.clone();
        f(&mut after);
        bump(&mut after.meta, stamp);
        Change { before: Some(State::Eye(eye.clone())), after: State::Eye(after) }
    };
    let live_level =
        |id: &LevelId| book.live_levels().find(|l| l.meta.id == id.0).ok_or_else(|| EditError::NoLevel(id.clone()));
    let level_change = |level: &Level, f: &dyn Fn(&mut Level)| {
        let mut after = level.clone();
        f(&mut after);
        bump(&mut after.meta, stamp);
        Change { before: Some(State::Level(level.clone())), after: State::Level(after) }
    };
    Ok(match edit {
        Edit::AddPart { id, def } => {
            if book.part(&id).is_some() {
                return Err(EditError::Exists(id.0));
            }
            def.check(&id, book)?;
            let order = OrderKey::between(book.parts.last().map(|p| &p.meta.order), None)?;
            Change { before: None, after: State::Part(Part { meta: fresh(&id.0, order, stamp), def }) }
        }
        Edit::SetPart { id, def } => {
            let part = live_part(&id)?;
            def.check(&id, book)?;
            part_change(part, &|p| p.def = def.clone())
        }
        Edit::AddLayer { id, def } => {
            if book.layer(&id).is_some() {
                return Err(EditError::Exists(id.0));
            }
            def.check()?;
            let order = OrderKey::between(book.layers.last().map(|l| &l.meta.order), None)?;
            Change { before: None, after: State::Layer(Layer { meta: fresh(&id.0, order, stamp), def }) }
        }
        Edit::SetLayer { id, def } => {
            def.check()?;
            layer_change(live_layer(book, &id)?.clone(), &|l| l.def = def.clone())
        }
        Edit::DeleteLayer { id } => layer_change(live_layer(book, &id)?.clone(), &|l| l.meta.deleted = true),
        Edit::AddPrint { id, def } => {
            if book.print(&id).is_some() {
                return Err(EditError::Exists(id.0));
            }
            def.check(book, None)?;
            let order = OrderKey::between(book.prints.last().map(|p| &p.meta.order), None)?;
            Change { before: None, after: State::Print(Print { meta: fresh(&id.0, order, stamp), def }) }
        }
        Edit::SetPrint { id, def } => {
            let print = live_print(&id)?;
            def.check(book, Some(&print.def))?;
            print_change(print, &|p| p.def = def.clone())
        }
        Edit::DeletePrint { id } => {
            let print = live_print(&id)?;
            if book.sheets.iter().any(|s| !s.head.meta.deleted && s.head.print.as_ref() == Some(&id)) {
                return Err(EditError::Invalid("a page prints in this look: give it another one first"));
            }
            print_change(print, &|p| p.meta.deleted = true)
        }
        Edit::AddEye { id, def } => {
            if book.eye(&id).is_some() {
                return Err(EditError::Exists(id.0));
            }
            def.check(book, None)?;
            let order = OrderKey::between(book.eyes.last().map(|e| &e.meta.order), None)?;
            Change { before: None, after: State::Eye(Eye { meta: fresh(&id.0, order, stamp), def }) }
        }
        Edit::SetEye { id, def } => {
            let eye = live_eye(&id)?;
            def.check(book, Some(&id))?;
            eye_change(eye, &|e| e.def = def.clone())
        }
        Edit::DeleteEye { id } => eye_change(live_eye(&id)?, &|e| e.meta.deleted = true),
        Edit::AddLevel { id, def } => {
            if book.level(&id).is_some() {
                return Err(EditError::Exists(id.0));
            }
            def.check(book, None)?;
            let order = OrderKey::between(book.levels.last().map(|l| &l.meta.order), None)?;
            Change { before: None, after: State::Level(Level { meta: fresh(&id.0, order, stamp), def }) }
        }
        Edit::SetLevel { id, def } => {
            let level = live_level(&id)?;
            def.check(book, Some(&id))?;
            level_change(level, &|l| l.def = def.clone())
        }
        Edit::DeleteLevel { id } => level_change(live_level(&id)?, &|l| l.meta.deleted = true),
        Edit::PrintIn { sheet, print } => {
            let mut head = live_sheet(book, &sheet)?.head.clone();
            if let Some(id) = &print {
                live_print(id)?;
                if head.anchor.paper_per_unit() != Some(1.0) {
                    return Err(EditError::Invalid("a print look is for a sheet of paper"));
                }
            }
            let before = Some(State::Head(head.clone()));
            head.print = print;
            bump(&mut head.meta, stamp);
            Change { before, after: State::Head(head) }
        }
        Edit::Lay { sheet, id, layer, own } => {
            let item = live_item(book, index, &sheet, &id)?;
            if let Some(layer) = &layer {
                open_layer(live_layer(book, layer)?)?;
                if matches!(&item.body, Body::View(v) if !v.copy) {
                    return Err(EditError::Invalid("a view shows layers and lies on none"));
                }
            }
            let pen = book.pen(&item);
            let on = layer.map(|layer| Layered { layer, own });
            item_change(sheet, item, &|i| {
                i.draw_with(pen);
                i.on = on.clone();
            })
        }
        Edit::Tie { sheet, id, group } => {
            let item = live_item(book, index, &sheet, &id)?;
            item_change(sheet, item, &|i| i.tied = group.clone())
        }
        Edit::LeaveOut { sheet, id, without } => {
            let item = live_item(book, index, &sheet, &id)?;
            let Body::View(view) = &item.body else { return Err(EditError::Invalid("only a view leaves layers out")) };
            // One it left out before may be gone since.
            for layer in without.iter().filter(|l| !view.without.contains(l)) {
                live_layer(book, layer)?;
            }
            let body = Body::View(View { without, ..view.clone() });
            item_change(sheet, item, &|i| i.body = body.clone())
        }
        Edit::ShowWithin { sheet, id, within } => {
            let item = live_item(book, index, &sheet, &id)?;
            let Body::View(view) = &item.body else { return Err(EditError::Invalid(NO_PART)) };
            let body = Body::View(View { within, ..view.clone() });
            check_body(&body, item.size)?;
            item_change(sheet, item, &|i| i.body = body.clone())
        }
        Edit::TitleView { sheet, id, titled } => {
            let item = live_item(book, index, &sheet, &id)?;
            let Body::View(view) = &item.body else { return Err(EditError::Invalid("only a view has a title")) };
            let body = Body::View(View { titled, ..view.clone() });
            item_change(sheet, item, &|i| i.body = body.clone())
        }
        Edit::Resize { sheet, id, scale, mirrored, place } => {
            check_place(&place)?;
            let item = live_item(book, index, &sheet, &id)?;
            let Body::View(view) = &item.body else {
                return Err(EditError::Invalid("only a view or a copy has a scale of its own"));
            };
            if (place.scale() - 1.0).abs() > RIGID {
                return Err(NOT_RIGID);
            }
            let body = Body::View(View { scale, mirrored, ..view.clone() });
            check_body(&body, item.size)?;
            item_change(sheet, item, &|i| (i.body, i.place) = (body.clone(), place))
        }
        Edit::DeletePart { id } => part_change(live_part(&id)?, &|p| p.meta.deleted = true),
        Edit::AddSheet { id, name, kind, anchor } => added(book, SheetHead { kind, ..head(id, name, anchor, stamp) })?,
        Edit::AddView { id, name, frame, shows } => {
            if !matches!(frame, Frame::Plane { .. }) {
                return Err(EditError::Invalid("a view of the solids lies on a plane"));
            }
            let anchor = section::anchor(&id, frame);
            added(book, SheetHead { shows: Some(shows), ..head(id, name, anchor, stamp) })?
        }
        Edit::SetShows { sheet, beyond, hidden } => {
            let mut head = live_sheet(book, &sheet)?.head.clone();
            let before = Some(State::Head(head.clone()));
            let Some(shows) = &mut head.shows else {
                return Err(EditError::Invalid("only a view of the solids shows what lies beyond its cut"));
            };
            (shows.beyond, shows.hidden) = (beyond, hidden);
            bump(&mut head.meta, stamp);
            Change { before, after: State::Head(head) }
        }
        Edit::SetHome { sheet, home } => {
            if let Some(h) = &home {
                h.check().map_err(EditError::Invalid)?;
            }
            let mut head = live_sheet(book, &sheet)?.head.clone();
            let before = Some(State::Head(head.clone()));
            head.home = home;
            bump(&mut head.meta, stamp);
            Change { before, after: State::Head(head) }
        }
        Edit::RenameSheet { sheet, name } => {
            let mut head = live_sheet(book, &sheet)?.head.clone();
            let before = Some(State::Head(head.clone()));
            head.name = name;
            bump(&mut head.meta, stamp);
            Change { before, after: State::Head(head) }
        }
        Edit::DeleteSheet { sheet } => {
            let mut head = live_sheet(book, &sheet)?.head.clone();
            let before = Some(State::Head(head.clone()));
            head.meta.deleted = true;
            bump(&mut head.meta, stamp);
            Change { before, after: State::Head(head) }
        }
        Edit::SheetState { sheet, hidden, locked, opacity } => {
            if !(MIN_OPACITY..=1.0).contains(&opacity) {
                return Err(EditError::Invalid("a sheet's opacity must lie within 0..=1"));
            }
            let mut head = live_sheet(book, &sheet)?.head.clone();
            let before = Some(State::Head(head.clone()));
            (head.hidden, head.locked, head.opacity) = (hidden, locked, opacity);
            bump(&mut head.meta, stamp);
            Change { before, after: State::Head(head) }
        }
        Edit::MoveSheet { sheet, above } => {
            let mut head = live_sheet(book, &sheet)?.head.clone();
            let others: Vec<&OrderKey> =
                book.sheets.iter().filter(|s| s.head.meta.id != sheet.0).map(|s| &s.head.meta.order).collect();
            let at = match &above {
                Some(a) if *a == sheet => return Err(EditError::Invalid("a sheet cannot go above itself")),
                Some(a) => {
                    let lo = &live_sheet(book, a)?.head.meta.order;
                    others.iter().position(|o| *o == lo).map_or(others.len(), |i| i + 1)
                }
                None => 0,
            };
            let order = OrderKey::between(at.checked_sub(1).map(|i| others[i]), others.get(at).copied())?;
            let before = Some(State::Head(head.clone()));
            head.meta.order = order;
            bump(&mut head.meta, stamp);
            Change { before, after: State::Head(head) }
        }
        Edit::TurnSheet { sheet, kind } => {
            let mut head = live_sheet(book, &sheet)?.head.clone();
            let before = Some(State::Head(head.clone()));
            (head.kind, head.paper) = (kind, None);
            bump(&mut head.meta, stamp);
            Change { before, after: State::Head(head) }
        }
        Edit::StyleSheet { sheet, paper, veil, edge, rect } => {
            if !(0.0..=MAX_VEIL).contains(&veil) {
                return Err(EditError::Invalid("veil must lie within 0..=0.9"));
            }
            if rect.is_some_and(|r| !(r.min.is_finite() && r.max.is_finite() && r.min.x < r.max.x && r.min.y < r.max.y))
            {
                return Err(EditError::Invalid("a sheet's rectangle must be finite and not empty"));
            }
            let mut head = live_sheet(book, &sheet)?.head.clone();
            if paper.is_some_and(|p| p.look().trace != (head.kind == SheetKind::Trace)) {
                return Err(EditError::Invalid("paper sheets take opaque stock, trace sheets trace stock"));
            }
            let before = Some(State::Head(head.clone()));
            (head.paper, head.veil, head.edge, head.rect) = (paper, veil, edge, rect);
            bump(&mut head.meta, stamp);
            Change { before, after: State::Head(head) }
        }
        Edit::ScaleSheet { sheet, scale } => {
            let page = live_sheet(book, &sheet)?;
            let mut head = page.head.clone();
            let Anchor::Page { .. } = head.anchor else {
                return Err(EditError::Invalid("only a page has a scale of its own"));
            };
            let anchor = Anchor::Page { scale };
            anchor.check().map_err(EditError::Invalid)?;
            if !placed::holds_views(&anchor) && page.live().any(|i| matches!(i.body, Body::View(_))) {
                return Err(NOT_ITS_PAPER);
            }
            let before = Some(State::Head(head.clone()));
            head.anchor = anchor;
            bump(&mut head.meta, stamp);
            Change { before, after: State::Head(head) }
        }
        Edit::TitleSheet { sheet, title } => {
            let mut head = live_sheet(book, &sheet)?.head.clone();
            if title.is_some() && head.anchor.paper_per_unit() != Some(1.0) {
                return Err(EditError::Invalid("a title block stands on paper"));
            }
            let before = Some(State::Head(head.clone()));
            head.title = title;
            bump(&mut head.meta, stamp);
            Change { before, after: State::Head(head) }
        }
        Edit::LegendSheet { sheet, legend } => {
            let mut head = live_sheet(book, &sheet)?.head.clone();
            if legend && head.anchor.paper_per_unit() != Some(1.0) {
                return Err(EditError::Invalid("a legend stands on paper"));
            }
            let before = Some(State::Head(head.clone()));
            head.legend = legend;
            bump(&mut head.meta, stamp);
            Change { before, after: State::Head(head) }
        }
        Edit::ListParts { sheet, of, at } => {
            let mut head = live_sheet(book, &sheet)?.head.clone();
            if at.is_some() && head.anchor.paper_per_unit() != Some(1.0) {
                return Err(EditError::Invalid("a list of parts stands on paper"));
            }
            if at.is_some_and(|at| !at.is_finite()) {
                return Err(EditError::Invalid("a list of parts stands at a finite point"));
            }
            let before = Some(State::Head(head.clone()));
            match (head.lists.iter().position(|l| l.of == of), at) {
                (Some(i), Some(at)) => head.lists[i].at = at,
                (None, Some(at)) => head.lists.push(List { of, at }),
                (Some(i), None) => drop(head.lists.remove(i)),
                (None, None) => return Err(EditError::Invalid("the sheet has no such list of parts")),
            }
            bump(&mut head.meta, stamp);
            Change { before, after: State::Head(head) }
        }
        Edit::SetFamily { sheet, family } => {
            let block = open_sheet(book, &sheet)?;
            if !placed::is_block(block) {
                return Err(EditError::Invalid("named values are a block's"));
            }
            if let Some(family) = &family {
                family.check(block).map_err(EditError::Breaks)?;
            }
            for item in book.sheets.iter().filter(|s| !s.head.meta.deleted).flat_map(Sheet::live) {
                if let Body::View(view) = &item.body
                    && view.of == sheet
                {
                    check_fit(block, family.as_ref(), &view.fit)?;
                }
            }
            let mut head = block.head.clone();
            let before = Some(State::Head(head.clone()));
            head.family = family;
            bump(&mut head.meta, stamp);
            Change { before, after: State::Head(head) }
        }
        Edit::FitView { sheet, id, fit } => {
            let item = live_item(book, index, &sheet, &id)?;
            let Body::View(view) = &item.body else { return Err(EditError::Invalid(NO_TYPE)) };
            let block = live_sheet(book, &view.of)?;
            check_fit(block, block.head.family.as_ref(), &fit)?;
            let body = Body::View(View { fit, ..view.clone() });
            check_body(&body, item.size)?;
            item_change(sheet, item, &|i| i.body = body.clone())
        }
        Edit::Add { sheet, id, pen, layer, body } => {
            let s = open_sheet(book, &sheet)?;
            if index.find(s, &id.0).is_some() {
                return Err(EditError::Exists(id.0));
            }
            check_body(&body, pen.size)?;
            if let Body::View(view) = &body {
                check_view(book, s, view)?;
            }
            if let Body::Dimension(Dimension { through: Some(view), .. }) = &body {
                let through = s.item(view).filter(|i| !i.meta.deleted);
                if !matches!(through.ok_or_else(|| EditError::NoItem(view.clone()))?.body, Body::View(_)) {
                    return Err(EditError::Invalid("a dimension is read through a view, and this is another item"));
                }
            }
            let pen = body.keeps(pen);
            let on = match layer {
                Some(layer) => {
                    let on = live_layer(book, &layer)?;
                    open_layer(on)?;
                    let own = on.def.own(&body, pen);
                    Some(Layered { layer, own })
                }
                None => None,
            };
            let Pen { medium, size, dash, colour, opacity, outline, light, burn } = pen;
            let meta = fresh(&id.0, top(s)?, stamp);
            let item = Item {
                meta,
                medium,
                size,
                dash,
                colour,
                opacity,
                outline,
                light,
                burn,
                on,
                tied: None,
                place: Place::IDENTITY,
                body,
            };
            Change { before: None, after: State::Item(sheet, item) }
        }
        Edit::Delete { sheet, id } => {
            let item = live_item(book, index, &sheet, &id)?;
            item_change(sheet, item, &|i| i.meta.deleted = true)
        }
        Edit::Place { sheet, id, place } => {
            check_place(&place)?;
            let item = live_item(book, index, &sheet, &id)?;
            if matches!(item.body, Body::View(_)) && (place.scale() - 1.0).abs() > RIGID {
                return Err(NOT_RIGID);
            }
            item_change(sheet, item, &|i| i.place = place)
        }
        Edit::Reshape { sheet, id, path } => {
            let count = spans::count(&path);
            let same = drafted(&live_item(book, index, &sheet, &id)?)?.count() == count;
            let kept = (0..count).map(|i| same.then_some(i)).collect();
            return change_for(book, index, Edit::RebuildPath { sheet, id, path, kept, moved: Vec::new() }, stamp);
        }
        Edit::RebuildPath { sheet, id, path, kept, .. } => {
            let item = live_item(book, index, &sheet, &id)?;
            let rebuilt = drafted(&item)?.rebuilt(path, &kept);
            let body = Body::Path(rebuilt.ok_or(EditError::Invalid("a rebuilt path says which span each continues"))?);
            item_change(sheet, item, &|i| {
                i.body = body.clone();
                i.place = Place::IDENTITY;
            })
        }
        Edit::Restyle { sheet, id, pen } => {
            let item = live_item(book, index, &sheet, &id)?;
            check_body(&item.body, pen.size)?;
            let pen = item.body.keeps(pen);
            let own = book.own(&item, pen);
            item_change(sheet, item, &|i| {
                i.draw_with(pen);
                if let Some(on) = &mut i.on {
                    on.own = own;
                }
            })
        }
        Edit::Raise { sheet, id } => {
            let item = live_item(book, index, &sheet, &id)?;
            let order = top(live_sheet(book, &sheet)?)?;
            item_change(sheet, item, &|i| i.meta.order = order.clone())
        }
        Edit::Refill { sheet, id, fill } => {
            let item = live_item(book, index, &sheet, &id)?;
            let Body::Hatch(h) = &item.body else { return Err(EditError::Invalid("only a hatch has a fill")) };
            let hatch = Hatch { fill, ..h.clone() };
            return change_for(book, index, Edit::Recut { sheet, id, hatch }, stamp);
        }
        Edit::Recut { sheet, id, hatch } => {
            let item = live_item(book, index, &sheet, &id)?;
            if !matches!(item.body, Body::Hatch(_)) {
                return Err(EditError::Invalid("only a hatch is cut to another outline"));
            }
            let body = Body::Hatch(hatch);
            check_body(&body, item.size)?;
            item_change(sheet, item, &|i| i.body = body.clone())
        }
        Edit::Above { sheet, id, of } => {
            let item = live_item(book, index, &sheet, &id)?;
            let s = live_sheet(book, &sheet)?;
            let below = index.find(s, &of.0).ok_or_else(|| EditError::NoItem(of.clone()))?;
            let next = s.items[below + 1..].iter().find(|i| i.meta.id != item.meta.id);
            let order = OrderKey::between(Some(&s.items[below].meta.order), next.map(|i| &i.meta.order))?;
            item_change(sheet, item, &|i| i.meta.order = order.clone())
        }
        Edit::Retext { sheet, id, text, extent } => {
            let item = live_item(book, index, &sheet, &id)?;
            let body = match item.body.clone() {
                // A label's box is its lettering's, whoever asks.
                Body::Note(n) if n.lettered => Body::Note(n.saying(text, None)),
                Body::Note(n) => Body::Note(Note { text, extent, ..n }),
                // Typed over, a measured number is kept as typed.
                Body::Dimension(d) => Body::Dimension(Dimension { text, number: Number::Typed, ..d }),
                _ => return Err(EditError::Invalid("only a note or a dimension has text")),
            };
            check_body(&body, item.size)?;
            item_change(sheet, item, &|i| i.body = body.clone())
        }
    })
}
