//! Edits of what lies on a sheet: strokes, lines, paths, hatches, notes, dimensions and placed views.

use super::checks::{NO_PART, NO_TYPE, check_body, check_fit, check_place, check_rigid, check_view};
use super::writer::{Writer, bottom, free, live_layer, live_sheet, made, open_layer, open_sheet, top};
use super::{Change, EditError, State, fresh};
use crate::Vec2;
use crate::family::Fit;
use crate::gone;
use crate::layer::{LayerId, Layered, Own};
use crate::model::{
    Body, Dimension, Fill, GroupId, Hatch, Item, ItemId, Note, Number, Path, Place, Rect, Sheet, SheetId, View,
};
use crate::off::Mark;
use crate::order::OrderKey;
use crate::pen::Pen;
use crate::placed;
use crate::section;
use crate::spans;
use ludwig_math::tol::EXTENT;

type Changed = Result<Change, EditError>;

fn drafted(item: &Item) -> Result<&Path, EditError> {
    let Body::Path(p) = &item.body else { return Err(EditError::Invalid("only a drafted path is reshaped")) };
    Ok(p)
}

/// The placed view that an item is, or why the edit is not for it.
fn view_of<'a>(item: &'a Item, why: &'static str) -> Result<&'a View, EditError> {
    let Body::View(view) = &item.body else { return Err(EditError::Invalid(why)) };
    Ok(view)
}

/// What a new body asks of the sheet it goes on: a view, one it may show; a dimension, the view it is read through.
fn check_on(writer: &Writer, sheet: &Sheet, body: &Body) -> Result<(), EditError> {
    match body {
        Body::View(view) => check_view(writer.book, sheet, view),
        Body::Dimension(Dimension { through: Some(view), .. }) => {
            let through = sheet.item(view).filter(|i| !i.meta.deleted);
            match through.ok_or_else(|| EditError::NoItem(view.clone()))?.body {
                Body::View(_) => Ok(()),
                _ => Err(EditError::Invalid("a dimension is read through a view, and this is another item")),
            }
        }
        _ => Ok(()),
    }
}

impl Writer<'_> {
    /// The item with another body, checked at the pen it has.
    fn with_body(&self, sheet: &SheetId, item: Item, body: Body) -> Changed {
        check_body(&body, item.size)?;
        Ok(self.item(sheet, item, |i| i.body = body))
    }

    pub fn add(&mut self, sheet: &SheetId, id: &ItemId, pen: Pen, layer: Option<LayerId>, body: Body) -> Changed {
        let s = open_sheet(self.book, sheet)?;
        free(self.index.find(s, &id.0).is_some(), &id.0)?;
        check_body(&body, pen.size)?;
        check_on(self, s, &body)?;
        let pen = body.keeps(pen);
        let on = match layer {
            Some(layer) => {
                let on = live_layer(self.book, &layer)?;
                // A copy on another sheet leaves its sketch's layer behind.
                if on.def.of.as_ref().is_none_or(|of| of == sheet) {
                    open_layer(on)?;
                    let own = on.def.own(&body, pen);
                    Some(Layered { layer, own })
                } else {
                    None
                }
            }
            None => None,
        };
        let Pen { medium, size, dash, colour, opacity, outline, light, burn, rubs } = pen;
        let meta = fresh(&id.0, top(s)?, self.stamp);
        let high = section::unsaid(s);
        let place = Place::IDENTITY;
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
            rubs,
            on,
            tied: None,
            high,
            mark: Mark::default(),
            stood: false,
            veil: None,
            place,
            body,
        };
        Ok(made(State::Item(sheet.clone(), item)))
    }

    pub fn delete(&mut self, sheet: &SheetId, id: &ItemId) -> Changed {
        // A drawing goes whole, with what lies on a locked layer, but for the outlines.
        let goes = live_sheet(self.book, sheet)?;
        let used = || gone::made_on(self.book, sheet).any(|p| p.def.drawn().any(|d| d == id));
        let free = placed::is_outlines(goes) && !used();
        let item = goes.item(id).filter(|i| free && !i.meta.deleted).cloned();
        let item = item.map_or_else(|| self.live_item(sheet, id), Ok)?;
        Ok(self.item(sheet, item, |i| i.meta.deleted = true))
    }

    pub fn place(&mut self, sheet: &SheetId, id: &ItemId, place: Place) -> Changed {
        check_place(&place)?;
        let item = self.live_item(sheet, id)?;
        if matches!(item.body, Body::View(_)) {
            check_rigid(&place)?;
        }
        Ok(self.item(sheet, item, |i| i.place = place))
    }

    pub fn reshape(&mut self, sheet: &SheetId, id: &ItemId, path: ludwig_plane::path::Path) -> Changed {
        let count = spans::count(&path);
        let same = drafted(&self.live_item(sheet, id)?)?.count() == count;
        let kept: Vec<_> = (0..count).map(|i| same.then_some(i)).collect();
        self.rebuild_path(sheet, id, path, &kept)
    }

    pub fn rebuild_path(
        &mut self,
        sheet: &SheetId,
        id: &ItemId,
        path: ludwig_plane::path::Path,
        kept: &[Option<usize>],
    ) -> Changed {
        let item = self.live_item(sheet, id)?;
        let rebuilt = drafted(&item)?.rebuilt(path, kept);
        let rebuilt = rebuilt.ok_or(EditError::Invalid("a rebuilt path says which span each continues"))?;
        Ok(self.item(sheet, item, |i| (i.body, i.place) = (Body::Path(rebuilt), Place::IDENTITY)))
    }

    pub fn restyle(&mut self, sheet: &SheetId, id: &ItemId, pen: Pen) -> Changed {
        let item = self.live_item(sheet, id)?;
        check_body(&item.body, pen.size)?;
        // No pen makes paint of a rubber's stroke, or the other way round.
        let pen = item.body.keeps(Pen { rubs: item.rubs, ..pen });
        let own = self.book.own(&item, pen);
        Ok(self.item(sheet, item, |i| {
            i.draw_with(pen);
            if let Some(on) = &mut i.on {
                on.own = own;
            }
        }))
    }

    pub fn raise(&mut self, sheet: &SheetId, id: &ItemId) -> Changed {
        let item = self.live_item(sheet, id)?;
        let order = top(live_sheet(self.book, sheet)?)?;
        Ok(self.item(sheet, item, |i| i.meta.order = order))
    }

    pub fn lower(&mut self, sheet: &SheetId, id: &ItemId) -> Changed {
        let item = self.live_item(sheet, id)?;
        let order = bottom(live_sheet(self.book, sheet)?)?;
        Ok(self.item(sheet, item, |i| i.meta.order = order))
    }

    pub fn above(&mut self, sheet: &SheetId, id: &ItemId, of: &ItemId) -> Changed {
        let item = self.live_item(sheet, id)?;
        let s = live_sheet(self.book, sheet)?;
        let below = self.index.find(s, &of.0).ok_or_else(|| EditError::NoItem(of.clone()))?;
        // What stands for a line of another drawing may have the same place in the order.
        let below = &s.items[below].meta.order;
        let next = s.items.iter().find(|i| i.meta.order > *below && i.meta.id != item.meta.id);
        let order = OrderKey::between(Some(below), next.map(|i| &i.meta.order))?;
        Ok(self.item(sheet, item, |i| i.meta.order = order))
    }

    pub fn refill(&mut self, sheet: &SheetId, id: &ItemId, fill: Fill) -> Changed {
        let item = self.live_item(sheet, id)?;
        let Body::Hatch(h) = &item.body else { return Err(EditError::Invalid("only a hatch has a fill")) };
        let body = Body::Hatch(Hatch { fill, ..h.clone() });
        self.with_body(sheet, item, body)
    }

    pub fn recut(&mut self, sheet: &SheetId, id: &ItemId, hatch: Hatch) -> Changed {
        let item = self.live_item(sheet, id)?;
        if !matches!(item.body, Body::Hatch(_)) {
            return Err(EditError::Invalid("only a hatch is cut to another outline"));
        }
        self.with_body(sheet, item, Body::Hatch(hatch))
    }

    pub fn retext(&mut self, sheet: &SheetId, id: &ItemId, text: String, extent: Vec2) -> Changed {
        let item = self.live_item(sheet, id)?;
        let body = match item.body.clone() {
            // A label's box is its lettering's, whoever asks.
            Body::Note(n) if n.lettered => Body::Note(n.saying(text, None)),
            Body::Note(n) => Body::Note(Note { text, extent, ..n }),
            // Typed over, a measured number is kept as typed.
            Body::Dimension(d) => Body::Dimension(Dimension { text, number: Number::Typed, ..d }),
            _ => return Err(EditError::Invalid("only a note or a dimension has text")),
        };
        self.with_body(sheet, item, body)
    }

    pub fn lay(&mut self, sheet: &SheetId, id: &ItemId, layer: Option<LayerId>, own: Own) -> Changed {
        let item = self.live_item(sheet, id)?;
        if let Some(layer) = &layer {
            let on = live_layer(self.book, layer)?;
            open_layer(on)?;
            if on.def.of.as_ref().is_some_and(|of| of != sheet) {
                return Err(EditError::Invalid("that layer belongs to another sketch"));
            }
            if matches!(&item.body, Body::View(v) if !v.copy) {
                return Err(EditError::Invalid("a view shows layers and lies on none"));
            }
        }
        let pen = self.book.pen(&item);
        Ok(self.item(sheet, item, |i| {
            i.draw_with(pen);
            i.on = layer.map(|layer| Layered { layer, own });
        }))
    }

    pub fn tie(&mut self, sheet: &SheetId, id: &ItemId, group: Option<GroupId>) -> Changed {
        let item = self.live_item(sheet, id)?;
        Ok(self.item(sheet, item, |i| i.tied = group))
    }

    /// On a drawing whose own plane is its zero, 0 is no height at all.
    pub fn lift(&mut self, sheet: &SheetId, id: &ItemId, high: Option<f64>) -> Changed {
        let on = live_sheet(self.book, sheet)?;
        if section::zero(on).is_none() {
            return Err(EditError::Invalid("what lies on a page has no height"));
        }
        if high.is_some_and(|high| high.is_nan() || high.abs() > EXTENT) {
            return Err(EditError::Invalid("a height is a number of mm in the model"));
        }
        let high = high.filter(|high| *high != 0.0 || on.head.stands.is_some());
        let item = self.live_item(sheet, id)?;
        Ok(self.item(sheet, item, |i| i.high = high))
    }

    pub fn leave_out(&mut self, sheet: &SheetId, id: &ItemId, without: Vec<LayerId>) -> Changed {
        let item = self.live_item(sheet, id)?;
        let view = view_of(&item, "only a view leaves layers out")?;
        // One it left out before may be gone since.
        for layer in without.iter().filter(|l| !view.without.contains(l)) {
            live_layer(self.book, layer)?;
        }
        let body = Body::View(View { without, ..view.clone() });
        Ok(self.item(sheet, item, |i| i.body = body))
    }

    pub fn show_within(&mut self, sheet: &SheetId, id: &ItemId, within: Option<Rect>) -> Changed {
        let item = self.live_item(sheet, id)?;
        let body = Body::View(View { within, ..view_of(&item, NO_PART)?.clone() });
        self.with_body(sheet, item, body)
    }

    pub fn title_view(&mut self, sheet: &SheetId, id: &ItemId, titled: bool) -> Changed {
        let item = self.live_item(sheet, id)?;
        let body = Body::View(View { titled, ..view_of(&item, "only a view has a title")?.clone() });
        Ok(self.item(sheet, item, |i| i.body = body))
    }

    pub fn turn_over(&mut self, sheet: &SheetId, id: &ItemId, place: Place) -> Changed {
        check_place(&place)?;
        let item = self.live_item(sheet, id)?;
        let body = item.body.turned_over().ok_or(EditError::Invalid("only what a hand drew is turned over"))?;
        Ok(self.item(sheet, item, |i| (i.body, i.place) = (body, place)))
    }

    pub fn resize(&mut self, sheet: &SheetId, id: &ItemId, scale: f64, mirrored: bool, place: Place) -> Changed {
        check_place(&place)?;
        let item = self.live_item(sheet, id)?;
        let view = view_of(&item, "only a view or a copy has a scale of its own")?;
        check_rigid(&place)?;
        let body = Body::View(View { scale, mirrored, ..view.clone() });
        check_body(&body, item.size)?;
        Ok(self.item(sheet, item, |i| (i.body, i.place) = (body, place)))
    }

    pub fn fit_view(&mut self, sheet: &SheetId, id: &ItemId, fit: Fit) -> Changed {
        let item = self.live_item(sheet, id)?;
        let view = view_of(&item, NO_TYPE)?;
        let block = live_sheet(self.book, &view.of)?;
        check_fit(block, block.head.family.as_ref(), &fit)?;
        let body = Body::View(View { fit, ..view.clone() });
        self.with_body(sheet, item, body)
    }
}
