//! The scene: what painters need, as a stream of changes.
//!
//! Every live item has a numeric [`Handle`] while it is shown; every sheet has one too. After the book changes, the
//! pad calls [`Scene::sync`], which compares the book with what was last sent and queues only the difference: new
//! or changed items (upserts), removed ones, a sheet's paint order, the sheet stack. The draft is replaced as a
//! whole, and only when it changes: a hover that shows the same thing again sends nothing. A client takes the queued [`Delta`] once a frame. Geometry is in sheet units; the painter applies the view
//! transform, so panning and zooming never touch the scene. Each layer carries its sheet's paper ([`Ground`]) and
//! how opaque the whole sheet shows; on dark paper, items and the draft are sent with their dark inks shown light
//! ([`ground::on_dark`]). While the paper is dragged ([`Framing`]), its layer shows the paper where the drag puts it,
//! and the whole sheet moved by a shift the painter applies, so a drag sends no item again.
//!
//! The drafting instruments are sent the same way, in three parts that change at different rates: an instrument's
//! body in its own mm, only when its [`Reading`] changes; the desk, each instrument's pose, as it moves; and what
//! is pointed out over it, when that changes. Never stored.

use std::borrow::Cow;

use crate::instrument::{self, Coat, Posed, Reading};
use crate::tool::Draft;
use crate::{Point2, Vec2};
use ludwig_book::beside;
use ludwig_book::cache::Cache;
use ludwig_book::ground::{self, Ground};
use ludwig_book::hit::Shape;
use ludwig_book::keyed::Keyed;
use ludwig_book::model::{Body, Book, ItemId, MIN_OPACITY, Rect, Sheet, SheetHead, SheetId, SheetKind};
use ludwig_book::paint::{self, Part, Rgba};
use ludwig_book::placed;
use ludwig_book::tape::Tapes;
use ludwig_book::within::Within;

/// A shown item or sheet.
pub type Handle = u32;

/// An item's paint, new or changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Upsert {
    pub handle: Handle,
    pub sheet: Handle,
    pub parts: Vec<Part>,
    /// The marks of a hatch: in a drawing whose lines show thin they are thin as well.
    pub hatch: bool,
}

/// One sheet in the stack, bottom first.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub sheet: Handle,
    pub trace: bool,
    /// The sheet one draws on.
    pub in_hand: bool,
    /// A drawing of the model whose lines show thin and all alike, whatever they print (V396).
    pub thin: bool,
    /// Whether this paper conceals lower marks inside its outline.
    pub covers: bool,
    /// The sheet's paper and edge.
    pub ground: Ground,
    /// The relief of its paper, by number ([`crate::relief::code`]).
    pub relief: u32,
    /// What a stick finds on it, by number ([`crate::relief::tooth`]).
    pub tooth: u32,
    /// The way to its light, a step long: to the right, up the sheet, out of it.
    pub light: [f32; 3],
    /// Opacity of paper and tape, and of a sketch's marks as one. Beside that each paint part carries its mark's own.
    pub opacity: f64,
    /// How strong what lies below it shows where it lies: 1 but for a sketch.
    pub below: f64,
    /// The whole sheet, its draft too, shown moved by this, in sheet units.
    pub shift: Vec2,
}

/// A sheet's paper shown where a drag puts it, before the drag is kept.
#[derive(Clone, Debug, PartialEq)]
pub struct Framing {
    pub sheet: SheetId,
    /// Where the paper lies.
    pub rect: Rect,
    /// The whole sheet shown moved by this.
    pub shift: Vec2,
}

/// The draft's parts on other sheets, by sheet.
pub type Aside = Vec<(Handle, Vec<Part>)>;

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
    /// They come and go with `draft`.
    pub aside: Aside,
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

/// What a program proposes for a sheet, shown over it until it is answered: its marks, and the sheet's own that would go,
/// which show faded.
#[derive(Clone, Debug, PartialEq)]
pub struct Suggested {
    pub proposal: String,
    pub sheet: SheetId,
    pub parts: Vec<Part>,
    pub faded: Keyed<String, ()>,
}

/// The name its marks go under among a sheet's items; no item has one like it.
const SUGGESTED: &str = "\u{0}suggested";
/// How much of its ink a mark that would go keeps, of 255.
const FADED: u32 = 64;

fn fade(c: Rgba) -> Rgba {
    Rgba(c.0 & !0xff | ((c.0 & 0xff) * FADED / 255))
}

/// What an item was sent as: a change in any of these sends it again.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    version: u32,
    nonce: u32,
    /// Shown on dark paper.
    dark: bool,
    /// A stroke whose stretches all lie on the paper, so its ink stops at the paper's edge.
    cut: bool,
    /// It would go, if the person says yes to what is suggested; or another layer is alone.
    faded: bool,
    /// The state of the figure a view shows.
    seen: u64,
    /// What tapes on the sheet do to it.
    taped: u64,
}

/// An item as sent, and the sync pass that last found it in the book.
#[derive(Clone, Copy, Debug)]
struct Sent {
    handle: Handle,
    look: Look,
    pass: u32,
}

#[derive(Clone, Debug, Default)]
struct SheetSlot {
    handle: Handle,
    items: Keyed<String, Sent>,
    order: Vec<Handle>,
    /// The sheet's paper is dark.
    dark: bool,
    /// The sync pass that last found the sheet in the book.
    pass: u32,
}

impl SheetSlot {
    /// Forgets the items that the last pass did not find, and says what they were.
    fn swept(&mut self) -> Vec<Handle> {
        let (mut gone, pass) = (Vec::new(), self.pass);
        self.items.retain(|_, s| {
            if s.pass != pass {
                gone.push(s.handle);
            }
            s.pass == pass
        });
        gone
    }
}

/// What has been sent to the painter, and what is queued for it.
#[derive(Clone, Debug, Default)]
pub struct Scene {
    next: Handle,
    sheets: Keyed<String, SheetSlot>,
    layers: Vec<Layer>,
    pending: Delta,
    /// Upserts queued, by handle, so a handle changed twice before a take is sent once.
    queued: Keyed<Handle, usize>,
    /// The sync pass under way. What a pass does not find in the book is swept at its end, so finding what is gone
    /// needs no set of what was seen.
    pass: u32,
    /// The reading each instrument's body was last sent for, by instrument code (a handful), the desk and what was
    /// over it.
    readings: Vec<(u32, Reading)>,
    desk: Vec<Posed>,
    over: Vec<instrument::Shown>,
    framing: Option<Framing>,
    thin: bool,
    /// The draft queued last: a hover that shows the same thing again sends nothing.
    drafted: Option<(DraftView, Aside)>,
    /// The last of its parts is a window being drawn over it.
    windowed: bool,
    suggested: Option<Suggested>,
    guides: Keyed<String, Part>,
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

    /// Whether the painted paper of a visible sheet holds the point, including its boundary.
    pub(crate) fn paper_holds(&self, id: &str, at: Point2) -> bool {
        let Some(slot) = self.sheets.get(id) else { return false };
        self.layers.iter().any(|layer| layer.sheet == slot.handle && layer.ground.holds(at - layer.shift))
    }

    /// The handle of a shown item.
    pub fn item(&self, sheet: &SheetId, id: &ItemId) -> Option<Handle> {
        self.sheets.get(&sheet.0)?.items.get(&id.0).map(|s| s.handle)
    }

    /// The face seen under a new figure. Its lines belong to this session alone.
    pub(crate) fn face_guide(&mut self, id: &SheetId, segs: Vec<[Point2; 2]>, width: f64) {
        let outline = Part { geom: paint::Geom::Lines { segs, width }, colour: Rgba(0x243b5360) };
        self.guides.insert(id.0.clone(), outline);
    }

    /// The guide and the proposal have paint order and no record in the book.
    fn screen_ink(&mut self, slot: &mut SheetSlot, key: &str, parts: &[Part]) -> Handle {
        if let Some(sent) = slot.items.get_mut(key) {
            sent.pass = self.pass;
            return sent.handle;
        }
        let handle = self.handle();
        let look = Look { version: 0, nonce: 0, dark: slot.dark, cut: false, faded: false, seen: 0, taped: 0 };
        slot.items.insert(key.to_owned(), Sent { handle, look, pass: self.pass });
        let parts = if slot.dark { ground::on_dark(parts) } else { parts.to_vec() };
        self.queue(Upsert { handle, sheet: slot.handle, parts, hatch: false });
        handle
    }

    /// Queue the difference between the book and what was sent. Prunes the cache of what is gone.
    pub fn sync(&mut self, book: &Book, active: &SheetId, cache: &mut Cache) {
        self.pass = self.pass.wrapping_add(1);
        let pass = self.pass;
        let all_suggested = self.suggested.take();
        let guides = std::mem::take(&mut self.guides);
        let mut layers = Vec::new();
        for sheet in book.shown(active) {
            let sid = sheet.id();
            let mut slot = match self.sheets.remove(&sid.0) {
                Some(slot) => slot,
                None => SheetSlot { handle: self.handle(), ..SheetSlot::default() },
            };
            let ground = ground::of(&sheet.head);
            (slot.dark, slot.pass) = (ground.dark, pass);
            let same_ground = self.layers.iter().any(|l| l.sheet == slot.handle && l.ground == ground);
            let mut order = Vec::new();
            if sid == *active
                && let Some(part) = guides.get(&sid.0)
            {
                order.push(self.screen_ink(&mut slot, "\u{0}face", std::slice::from_ref(part)));
            }
            let (mut fresh, mut at) = (Vec::new(), 0);
            let suggested = all_suggested.as_ref().filter(|s| s.sheet == sid);
            // Geometry for the whole sheet first, so new items are sorted into the cache once; the loop then reads it
            // only for what it sends.
            let strip = beside::on_screen(book, sheet);
            let on = book.drawn_on(&sid);
            // The background of a sketch is there while that sketch is in hand: it would cover what lies under it (V284).
            let live = || sheet.live().filter(|i| sid == *active || placed::behind(book, i).is_none()).chain(&strip);
            cache.fill(book, &sid, live());
            let tapes = Tapes::among(live());
            for (nth, item) in live().enumerate() {
                let (version, nonce) = (item.meta.version, item.meta.nonce);
                // Asked again only when the stroke or its paper changed.
                let sent = slot.items.next_mut(&item.meta.id, &mut at);
                let cut = match sent
                    .as_ref()
                    .map(|s| s.look)
                    .filter(|l| same_ground && (l.version, l.nonce) == (version, nonce))
                {
                    Some(look) => look.cut,
                    None => matches!(&cache.get(book, &sid, item).shape, Shape::Stretches(all) if ground.cuts(all)),
                };
                let faded = suggested.is_some_and(|s| s.faded.contains_key(&item.meta.id));
                let (seen, taped) = (placed::seen(book, on, item), tapes.state(nth, item));
                let look = Look { version, nonce, dark: slot.dark, cut, faded, seen, taped };
                let (handle, send) = match sent {
                    Some(s) => {
                        let send = s.look != look;
                        (s.look, s.pass) = (look, pass);
                        (s.handle, send)
                    }
                    None => {
                        let handle = self.handle();
                        fresh.push((item.meta.id.clone(), Sent { handle, look, pass }));
                        (handle, true)
                    }
                };
                if send {
                    let d = cache.get(book, &sid, item);
                    let parts = if slot.dark { ground::on_dark(&d.parts) } else { d.parts.clone() };
                    let mut parts = if cut { paint::cut(parts) } else { parts };
                    tapes.keep_off(nth, item, &mut parts);
                    if faded {
                        parts.iter_mut().for_each(|p| p.colour = fade(p.colour));
                    }
                    let hatch = matches!(item.body, Body::Hatch(_));
                    self.queue(Upsert { handle, sheet: slot.handle, parts, hatch });
                }
                order.push(handle);
            }
            if let Some(s) = suggested {
                order.push(self.screen_ink(&mut slot, SUGGESTED, &s.parts));
            }
            slot.items.extend(fresh);
            self.remove(slot.swept());
            if order != slot.order {
                slot.order = order.clone();
                self.pending.orders.retain(|(h, _)| *h != slot.handle);
                self.pending.orders.push((slot.handle, order));
            }
            layers.push(self.layer(sheet, active, slot.handle, ground));
            self.sheets.insert(sid.0, slot);
        }
        let mut gone = Vec::new();
        self.sheets.retain(|_, slot| {
            let kept = slot.pass == pass;
            if !kept {
                gone.extend(slot.items.values().map(|s| s.handle));
            }
            kept
        });
        self.remove(gone);
        self.queue_layers(layers);
        self.suggested = all_suggested;
        self.guides = guides;
        let sheets = &self.sheets;
        cache.retain(|s, i| sheets.get(s).is_some_and(|slot| slot.items.contains_key(i)));
    }

    /// The proposal shown.
    pub fn suggested(&self) -> Option<&Suggested> {
        self.suggested.as_ref()
    }

    /// Shows another proposal, or none, from the next [`Scene::sync`] on.
    pub fn suggest(&mut self, suggested: Option<Suggested>) {
        for slot in self.sheets.values_mut() {
            if let Some(old) = slot.items.remove(SUGGESTED) {
                self.pending.removes.push(old.handle);
            }
        }
        self.suggested = suggested;
    }

    /// A shown sheet's layer, its paper as `ground` unless the sheet is being framed.
    fn layer(&self, sheet: &Sheet, active: &SheetId, handle: Handle, ground: Ground) -> Layer {
        let framed = self.framing.as_ref().filter(|f| f.sheet.0 == sheet.head.meta.id);
        let ground = match framed {
            Some(f) => ground::of(&SheetHead { rect: Some(f.rect), ..sheet.head.clone() }),
            None => ground,
        };
        Layer {
            sheet: handle,
            trace: sheet.head.kind == SheetKind::Trace,
            in_hand: sheet.head.meta.id == active.0,
            thin: self.thin && sheet.head.kind == SheetKind::Paper && ludwig_book::placed::is_figure(sheet),
            covers: sheet.head.covers(),
            ground,
            relief: crate::relief::code(sheet.head.stock()),
            tooth: crate::relief::tooth(sheet.head.stock()),
            light: sheet.head.light().to,
            opacity: sheet.head.opacity.within(MIN_OPACITY, 1.0),
            below: if sheet.head.kind == SheetKind::Trace { sheet.head.below.within(0.0, 1.0) } else { 1.0 },
            shift: framed.map_or(Vec2::ZERO, |f| f.shift),
        }
    }

    fn queue_layers(&mut self, layers: Vec<Layer>) {
        if layers != self.layers {
            self.layers = layers.clone();
            self.pending.layers = Some(layers);
        }
    }

    /// Shows a sheet's paper where a drag puts it, or as the book has it (`None`). Only the layers are sent again.
    pub fn frame(&mut self, book: &Book, active: &SheetId, framing: Option<Framing>) {
        if framing == self.framing {
            return;
        }
        self.framing = framing;
        self.layers_anew(book, active);
    }

    /// Whether drawings of the model show their lines thin.
    pub fn thin(&mut self, book: &Book, active: &SheetId, thin: bool) {
        if thin != self.thin {
            self.thin = thin;
            self.layers_anew(book, active);
        }
    }

    fn layers_anew(&mut self, book: &Book, active: &SheetId) {
        let layers = book
            .shown(active)
            .filter_map(|s| Some(self.layer(s, active, self.sheets.get(&s.head.meta.id)?.handle, ground::of(&s.head))))
            .collect();
        self.queue_layers(layers);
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

    /// Takes items off the painter.
    fn remove(&mut self, handles: Vec<Handle>) {
        for h in handles {
            self.unqueue(h);
            self.pending.removes.push(h);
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

    /// Queue a new draft over `sheet`, with its parts on other sheets `aside`, unless it is the draft queued last.
    pub fn draft(&mut self, sheet: &SheetId, draft: &Draft, aside: &[(SheetId, Vec<Part>)]) {
        let hidden: Vec<Handle> = draft.hidden.iter().filter_map(|id| self.item(sheet, id)).collect();
        fn laid<'a>(sheets: &Keyed<String, SheetSlot>, id: &SheetId, parts: &'a [Part]) -> (Handle, Cow<'a, [Part]>) {
            let (handle, dark) = sheets.get(&id.0).map_or((0, false), |s| (s.handle, s.dark));
            (handle, if dark { Cow::Owned(ground::on_dark(parts)) } else { Cow::Borrowed(parts) })
        }
        let (sheet, parts) = laid(&self.sheets, sheet, &draft.parts);
        let aside: Vec<_> = aside.iter().map(|(id, parts)| laid(&self.sheets, id, parts)).collect();
        let same = |(d, a): &(DraftView, Aside)| {
            (d.sheet, &d.hidden, &d.parts[..]) == (sheet, &hidden, &*parts)
                && a.iter().map(|(h, p)| (*h, &p[..])).eq(aside.iter().map(|(h, p)| (*h, &**p)))
        };
        if self.drafted.as_ref().is_some_and(same) {
            return;
        }
        self.windowed = false;
        let view = DraftView { sheet, parts: parts.into_owned(), hidden };
        let aside: Vec<_> = aside.into_iter().map(|(h, p)| (h, p.into_owned())).collect();
        self.drafted = Some((view.clone(), aside.clone()));
        (self.pending.draft, self.pending.aside) = (Some(view), aside);
    }

    /// Shows a window being drawn over the draft, or takes it away.
    pub fn window(&mut self, sheet: &SheetId, part: Option<Part>) {
        let (sheet, dark) = self.sheets.get(&sheet.0).map_or((0, false), |s| (s.handle, s.dark));
        let bare = || (DraftView { sheet, ..DraftView::default() }, Vec::new());
        let (mut view, aside) = self.drafted.take().unwrap_or_else(bare);
        if std::mem::replace(&mut self.windowed, part.is_some()) {
            view.parts.pop();
        }
        view.parts.extend(part.into_iter().flat_map(|p| if dark { ground::on_dark(&[p]) } else { vec![p] }));
        self.drafted = Some((view.clone(), aside.clone()));
        (self.pending.draft, self.pending.aside) = (Some(view), aside);
    }

    /// Queue an instrument's body, made by `body`, unless it was sent for this reading already.
    pub fn instrument(&mut self, code: u32, reading: &Reading, body: impl FnOnce() -> Vec<Coat>) {
        match self.readings.iter_mut().find(|(c, _)| *c == code) {
            Some((_, r)) if r == reading => return,
            Some((_, r)) => *r = reading.clone(),
            None => self.readings.push((code, reading.clone())),
        }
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
