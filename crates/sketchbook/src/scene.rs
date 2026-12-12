//! The scene: what painters need, as a stream of changes.
//!
//! Every live item has a numeric [`Handle`] while it is shown; every sheet has one too. After the book changes, the
//! pad calls [`Scene::sync`], which compares the book with what was last sent and queues only the difference: new
//! or changed items (upserts), removed ones, a sheet's paint order, the sheet stack. The draft is replaced as a
//! whole. A client takes the queued [`Delta`] once a frame. Geometry is in sheet units; the painter applies the view
//! transform, so panning and zooming never touch the scene. Each layer carries its sheet's paper ([`Ground`]); on
//! dark paper, items and the draft are sent with their dark inks shown light ([`ground::on_dark`]).
//!
//! The drafting instruments are sent the same way, in three parts that change at different rates: an instrument's
//! body in its own mm, only when its [`Reading`] changes; the desk, each instrument's pose, as it moves; and what
//! is pointed out over it, when that changes. Never stored.

use std::collections::{BTreeMap, BTreeSet};

use crate::cache::Cache;
use crate::ground::{self, Ground};
use crate::instrument::{self, Coat, Posed, Reading};
use crate::model::{Book, ItemId, SheetId, SheetKind};
use crate::paint::Part;
use crate::tool::Draft;

/// A shown item or sheet.
pub type Handle = u32;

/// An item's paint, new or changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Upsert {
    pub handle: Handle,
    pub sheet: Handle,
    pub parts: Vec<Part>,
}

/// One sheet in the stack, bottom first.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub sheet: Handle,
    pub trace: bool,
    /// The sheet's paper and edge.
    pub ground: Ground,
}

/// The draft over the active sheet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DraftView {
    pub sheet: Handle,
    pub parts: Vec<Part>,
    /// Items not drawn while the draft stands.
    pub hidden: Vec<Handle>,
}

/// The changes since the last take.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Delta {
    /// Forget everything shown before applying the rest (a book was loaded).
    pub reset: bool,
    /// The sheet stack, when it changed.
    pub layers: Option<Vec<Layer>>,
    pub upserts: Vec<Upsert>,
    pub removes: Vec<Handle>,
    /// A sheet's items in paint order, for each sheet whose order changed.
    pub orders: Vec<(Handle, Vec<Handle>)>,
    pub draft: Option<DraftView>,
    /// Instrument bodies to cache, by code, in the instrument's own mm.
    pub instruments: Vec<(u32, Vec<Coat>)>,
    /// The instruments on the desk, bottom first, when any moved.
    pub desk: Option<Vec<Posed>>,
    /// What is pointed out over the desk, when it changed.
    pub over: Option<Vec<instrument::Shown>>,
}

impl Delta {
    pub fn is_empty(&self) -> bool {
        !self.reset
            && self.layers.is_none()
            && self.upserts.is_empty()
            && self.removes.is_empty()
            && self.orders.is_empty()
            && self.draft.is_none()
            && self.instruments.is_empty()
            && self.desk.is_none()
            && self.over.is_none()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Sent {
    handle: Handle,
    version: u32,
    nonce: u32,
    /// Sent as shown on dark paper.
    dark: bool,
}

#[derive(Clone, Debug, Default)]
struct SheetSlot {
    handle: Handle,
    items: BTreeMap<String, Sent>,
    order: Vec<Handle>,
    /// The sheet's paper is dark.
    dark: bool,
}

/// What has been sent to the painter, and what is queued for it.
#[derive(Clone, Debug, Default)]
pub struct Scene {
    next: Handle,
    sheets: BTreeMap<String, SheetSlot>,
    layers: Vec<Layer>,
    pending: Delta,
    /// Upserts queued, by handle, so a handle changed twice before a take is sent once.
    queued: BTreeMap<Handle, usize>,
    /// The reading each instrument's body was last sent for, the desk and what was over it.
    readings: BTreeMap<u32, Reading>,
    desk: Vec<Posed>,
    over: Vec<instrument::Shown>,
}

impl Scene {
    pub fn new() -> Self {
        Self::default()
    }

    fn handle(&mut self) -> Handle {
        self.next += 1;
        self.next
    }

    /// Forget everything sent; the next sync sends the whole book.
    pub fn reset(&mut self) {
        let next = self.next;
        *self = Self { next, ..Self::default() };
        self.pending.reset = true;
    }

    /// The handle of a shown sheet.
    pub fn sheet(&self, id: &SheetId) -> Option<Handle> {
        self.sheets.get(&id.0).map(|s| s.handle)
    }

    /// The handle of a shown item.
    pub fn item(&self, sheet: &SheetId, id: &ItemId) -> Option<Handle> {
        self.sheets.get(&sheet.0)?.items.get(&id.0).map(|s| s.handle)
    }

    /// Queue the difference between the book and what was sent. Prunes the cache of what is gone.
    pub fn sync(&mut self, book: &Book, cache: &mut Cache) {
        let mut layers = Vec::new();
        let mut seen_sheets = BTreeSet::new();
        for sheet in book.sheets.iter().filter(|s| !s.head.meta.deleted && !s.head.hidden) {
            let sid = sheet.id();
            if !self.sheets.contains_key(&sid.0) {
                let handle = self.handle();
                self.sheets.insert(sid.0.clone(), SheetSlot { handle, ..SheetSlot::default() });
            }
            let mut slot = self.sheets.remove(&sid.0).expect("inserted above");
            let ground = ground::of(&sheet.head);
            slot.dark = ground.dark;
            let mut order = Vec::new();
            let mut seen = BTreeSet::new();
            for item in sheet.live() {
                let d = cache.get(&sid, item);
                let shown = Sent { handle: 0, version: d.version, nonce: d.nonce, dark: slot.dark };
                let handle = match slot.items.get(&item.meta.id) {
                    Some(s) if Sent { handle: s.handle, ..shown } == *s => s.handle,
                    known => {
                        let handle = known.map_or_else(|| self.handle(), |s| s.handle);
                        let parts = if slot.dark { ground::on_dark(&d.parts) } else { d.parts.clone() };
                        self.queue(Upsert { handle, sheet: slot.handle, parts });
                        slot.items.insert(item.meta.id.clone(), Sent { handle, ..shown });
                        handle
                    }
                };
                seen.insert(item.meta.id.as_str());
                order.push(handle);
            }
            let gone: Vec<String> = slot.items.keys().filter(|k| !seen.contains(k.as_str())).cloned().collect();
            for k in gone {
                if let Some(s) = slot.items.remove(&k) {
                    self.unqueue(s.handle);
                    self.pending.removes.push(s.handle);
                }
            }
            if order != slot.order {
                slot.order = order.clone();
                self.pending.orders.retain(|(h, _)| *h != slot.handle);
                self.pending.orders.push((slot.handle, order));
            }
            layers.push(Layer { sheet: slot.handle, trace: sheet.head.kind == SheetKind::Trace, ground });
            seen_sheets.insert(sid.0.clone());
            self.sheets.insert(sid.0, slot);
        }
        let gone: Vec<String> = self.sheets.keys().filter(|k| !seen_sheets.contains(*k)).cloned().collect();
        for k in gone {
            if let Some(slot) = self.sheets.remove(&k) {
                for s in slot.items.values() {
                    self.unqueue(s.handle);
                    self.pending.removes.push(s.handle);
                }
            }
        }
        if layers != self.layers {
            self.layers = layers.clone();
            self.pending.layers = Some(layers);
        }
        let sheets = &self.sheets;
        cache.retain(|s, i| sheets.get(s).is_some_and(|slot| slot.items.contains_key(i)));
    }

    fn queue(&mut self, up: Upsert) {
        match self.queued.get(&up.handle) {
            Some(&i) => self.pending.upserts[i] = up,
            None => {
                self.queued.insert(up.handle, self.pending.upserts.len());
                self.pending.upserts.push(up);
            }
        }
    }

    fn unqueue(&mut self, handle: Handle) {
        if let Some(i) = self.queued.remove(&handle) {
            self.pending.upserts.remove(i);
            for v in self.queued.values_mut() {
                if *v > i {
                    *v -= 1;
                }
            }
        }
    }

    /// Queue a new draft over `sheet`.
    pub fn draft(&mut self, sheet: &SheetId, draft: &Draft) {
        let hidden = draft.hidden.iter().filter_map(|id| self.item(sheet, id)).collect();
        let (sheet, dark) = self.sheets.get(&sheet.0).map_or((0, false), |s| (s.handle, s.dark));
        let parts = if dark { ground::on_dark(&draft.parts) } else { draft.parts.clone() };
        self.pending.draft = Some(DraftView { sheet, parts, hidden });
    }

    /// Queue an instrument's body, made by `body`, unless it was sent for this reading already.
    pub fn instrument(&mut self, code: u32, reading: &Reading, body: impl FnOnce() -> Vec<Coat>) {
        if self.readings.get(&code) == Some(reading) {
            return;
        }
        self.readings.insert(code, reading.clone());
        self.pending.instruments.retain(|(c, _)| *c != code);
        self.pending.instruments.push((code, body()));
    }

    /// Queue the desk if any instrument moved, came or went.
    pub fn desk(&mut self, posed: Vec<Posed>) {
        if posed != self.desk {
            self.desk = posed.clone();
            self.pending.desk = Some(posed);
        }
    }

    /// Queue what is pointed out over the desk if it changed.
    pub fn over(&mut self, shown: Vec<instrument::Shown>) {
        if shown != self.over {
            self.over = shown.clone();
            self.pending.over = Some(shown);
        }
    }

    /// The changes queued since the last take.
    pub fn take(&mut self) -> Delta {
        self.queued.clear();
        std::mem::take(&mut self.pending)
    }

    /// Whether anything is queued.
    pub fn dirty(&self) -> bool {
        !self.pending.is_empty()
    }
}
