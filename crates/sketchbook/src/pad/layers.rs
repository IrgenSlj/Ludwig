//! Layers in the session (V113, R2b): the one picked for what is drawn, the pen as it draws there, and the commands of
//! the list. A mark goes on the layer kept for what its tool makes, where there is one; else on the picked one. In Sketch
//! the layers are those of the sketch in hand (2.7), and a mark keeps its pen on them; the pad alone has none there.

use super::Pad;
use super::command::{PadError, Tint};
use crate::tool::catalogue::{Control, Entry};
use crate::tool::{Act, Style, Things, nib_on};
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, FromJson, Named, Out, ToJson, Value};
use ludwig_book::layer::{Kind, Layer, LayerDef, LayerId, Own, leaving};
use ludwig_book::model::{Body, Book, CAPITAL, Item, ItemId, SheetId, SheetKind, View};
use ludwig_book::paper::lettering;
use ludwig_book::pen::{Dash, Pen};
use ludwig_book::placed::BEHIND;
use ludwig_book::view::CSS_PX_PER_MM;
use ludwig_ops::modes::Mode;
use std::borrow::Cow;

/// A layer as the list shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerView {
    pub id: String,
    pub def: LayerDef,
    /// Whether something selected lies on it.
    pub holds: bool,
    /// Whether the selected view leaves it out.
    pub out: bool,
}

/// The layers as the page lists them, with the kinds and line weights on offer.
#[derive(Clone, Debug, PartialEq)]
pub struct LayersView {
    /// In the order they were made.
    pub list: Vec<LayerView>,
    /// The one picked for what is drawn.
    pub picked: Option<String>,
    /// What the pen in hand has of its own on the layer its marks go on.
    pub own: Own,
    /// The figure that the one selected view shows: the list's eyes are then for that view alone.
    pub view: Option<String>,
    /// The drawing in hand, where no view is selected: they then hide and show in it alone.
    pub here: Option<String>,
    /// Whether one of them is alone, the others hidden until the same key again.
    pub alone: bool,
    /// Whether they are those of the sketch in hand (2.7), and not the project's.
    pub sketch: bool,
    /// The systems there are to put a layer in, as tabs over the list; a sketch has none.
    pub systems: Vec<String>,
    /// That view, and whether it has its title; `None` for a copy, which has none.
    pub titled: Option<(ItemId, bool)>,
}

/// How much lies on a layer, over the whole project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnLayer {
    /// None for what lies on no layer.
    pub id: Option<LayerId>,
    pub items: usize,
    /// How many drawings they are on.
    pub sheets: usize,
    pub solids: usize,
}

impl OnLayer {
    fn of(book: &Book, id: Option<LayerId>) -> Self {
        let on = |item: &&Item| book.layer_of(item).map(Layer::id) == id;
        let each = book.sheets.iter().filter(|s| !s.head.meta.deleted).map(|s| s.own().filter(on).count());
        let (items, sheets) = each.filter(|n| *n > 0).fold((0, 0), |(all, of), n| (all + n, of + 1));
        let parts = book.parts.iter().filter(|p| !p.meta.deleted);
        let solids = parts.flat_map(|p| p.def.places.iter().map(move |at| p.on_layer(book, at).map(Layer::id)));
        let solids = solids.filter(|of| *of == id).count();
        Self { id, items, sheets, solids }
    }
}

impl ToJson for OnLayer {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("id", &self.id.as_ref().map(|id| &id.0))
            .field("items", &self.items)
            .field("sheets", &self.sheets)
            .field("solids", &self.solids);
    }
}

/// What a command changes of a layer; what is absent stays as it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Relayer {
    pub name: Option<String>,
    pub kind: Option<Filed>,
    pub weight: Option<u32>,
    pub dash: Option<Dash>,
    pub colour: Option<Tint>,
    pub hidden: Option<bool>,
    pub faded: Option<bool>,
    pub locked: Option<bool>,
    /// The system it is put in; an empty name takes it out of the one it is in.
    pub system: Option<String>,
}

/// What lies on a layer as a command gives it: a kind, or `"none"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Filed(pub Option<Kind>);

impl Relayer {
    /// The fields of a layer that a command or a call gives.
    pub fn read(f: &Fields) -> Result<Self, Error> {
        let colour = f.opt("colour")?;
        if colour == Some(Tint::None) {
            return Err(Error::new("only a hatch can be without a colour"));
        }
        Ok(Self {
            name: f.opt("name")?,
            kind: f.opt("kind")?,
            weight: f.opt("weight")?,
            dash: f.opt("dash")?,
            colour,
            hidden: f.opt("hidden")?,
            faded: f.opt("faded")?,
            locked: f.opt("locked")?,
            system: f.opt("system")?,
        })
    }

    pub fn onto(self, was: &LayerDef) -> LayerDef {
        LayerDef {
            name: self.name.map_or_else(|| was.name.clone(), |n| n.trim().to_owned()),
            kind: self.kind.map_or(was.kind, |k| k.0),
            weight: self.weight.unwrap_or(was.weight),
            dash: self.dash.unwrap_or(was.dash),
            colour: self.colour.map_or(was.colour, Tint::colour),
            hidden: self.hidden.unwrap_or(was.hidden),
            faded: self.faded.unwrap_or(was.faded),
            locked: self.locked.unwrap_or(was.locked),
            was: was.was.clone(),
            system: match self.system {
                Some(name) => Some(name.trim().to_owned()).filter(|n| !n.is_empty()),
                None => was.system.clone(),
            },
            of: was.of.clone(),
        }
    }
}

/// Whose layers are meant.
#[derive(Clone, Copy)]
pub(super) enum Whose<'a> {
    Project,
    Sketch(&'a SheetId),
    /// The pad alone has none in Sketch.
    Nobody,
}

impl<'a> Whose<'a> {
    /// The sketch whose they are, or none for the project's.
    pub(super) fn of(self) -> Option<&'a SheetId> {
        match self {
            Self::Sketch(id) => Some(id),
            Self::Project | Self::Nobody => None,
        }
    }

    fn has(self, layer: &Layer) -> bool {
        match self {
            Self::Project => layer.def.of.is_none(),
            Self::Sketch(on) => layer.def.of.as_ref() == Some(on),
            Self::Nobody => false,
        }
    }
}

impl Pad {
    /// What a tool of `entry` has in hand: its style, the layer its marks go on, and whether there are layers.
    pub(super) fn on_hand(&self, entry: &Entry) -> (Style, Option<LayerId>, bool) {
        (self.styled(entry), self.under(entry).map(Layer::id), self.mode != Mode::Sketch)
    }

    /// Sheet units to a px of an exact line's width on the active sheet.
    pub(super) fn nib(&self) -> f64 {
        nib_on(&self.book, &self.sheet, self.mode != Mode::Sketch, 1.0 / self.view.px_per_unit)
    }

    /// Whether what the tool in hand draws is as large as the paper says, whatever the zoom.
    pub(super) fn to_scale(&self) -> bool {
        self.mode != Mode::Sketch && self.entry.kind.exact()
    }

    /// How large on paper the tool in hand draws what is this many px, in mm: in Ludwig letters say how high their capitals are
    /// (V103).
    pub(super) fn on_paper(&self, px: f64) -> f64 {
        if self.to_scale() {
            let mm = px / CSS_PX_PER_MM;
            return if self.entry.kind.words() { lettering(mm * CAPITAL) } else { mm };
        }
        let scope = self.scope();
        px * scope.paper_per_unit * scope.units_per_px
    }

    /// Whose layers the list shows: in Sketch those of the sketch in hand, else the project's.
    pub(super) fn whose(&self) -> Whose<'_> {
        if self.mode != Mode::Sketch {
            return Whose::Project;
        }
        if !self.is_ludwig() {
            return Whose::Nobody;
        }
        self.sketch_in_hand().map_or(Whose::Project, Whose::Sketch)
    }

    fn sketch_in_hand(&self) -> Option<&SheetId> {
        let sketch = self.book.sheet(&self.sheet).filter(|s| s.head.kind == SheetKind::Trace);
        sketch.filter(|_| self.mode == Mode::Sketch).map(|_| &self.sheet)
    }

    /// Whether a layer can be meant by what lies on it: on a drawing, and on a sketch, by its own.
    pub(super) fn means_layers(&self) -> bool {
        self.mode != Mode::Sketch || matches!(self.whose(), Whose::Sketch(_))
    }

    /// The live layers that the list shows, in the order they were made.
    pub(super) fn listed_layers(&self) -> impl Iterator<Item = &Layer> {
        let whose = self.whose();
        self.book.layers.iter().filter(move |l| !l.meta.deleted && whose.has(l))
    }

    /// The picked layer, while it is there; in Sketch nothing is drawn on a layer of the project.
    pub(super) fn picked(&self) -> Option<&Layer> {
        let (whose, id) = match self.whose() {
            whose @ Whose::Sketch(_) => (whose, &self.sketch_layer),
            whose => (whose, &self.layer),
        };
        let id = id.as_ref().filter(|_| self.draws_on(whose))?;
        self.book.layer(id).filter(|l| !l.meta.deleted && whose.has(l))
    }

    /// Whether what is drawn now may go on one of these layers.
    fn draws_on(&self, whose: Whose) -> bool {
        match whose {
            Whose::Project => self.mode != Mode::Sketch,
            Whose::Sketch(_) => true,
            Whose::Nobody => false,
        }
    }

    /// From now on this layer is the picked one, of the sketch in hand or of the project.
    pub(super) fn take_up_layer(&mut self, layer: Option<LayerId>) {
        let sketch = matches!(self.whose(), Whose::Sketch(_));
        *(if sketch { &mut self.sketch_layer } else { &mut self.layer }) = layer;
    }

    /// The layer the marks of `entry` go on.
    pub(super) fn under(&self, entry: &Entry) -> Option<&Layer> {
        let picked = self.picked();
        let Some(kind) = entry.kind.makes().filter(|_| self.mode != Mode::Sketch) else { return picked };
        let kept = |l: &&Layer| l.def.kind == Some(kind);
        picked.filter(kept).or_else(|| self.book.live_layers().find(kept)).or(picked)
    }

    /// The look the marks of `entry` start from, by the name it is known by: the tool's own, or that of the layer they go on;
    /// and what the pen in hand has beside it.
    fn worn(&self, entry: &Entry) -> Option<(LayerId, Cow<'_, LayerDef>, Own)> {
        if let Some((def, made)) = self.own_look(entry) {
            let id = LayerId(entry.id.to_owned());
            // What is made says it all, but for the size being dragged.
            let own = if made && self.tune.is_none() { Own::default() } else { self.own_on(&id) };
            return Some((id, Cow::Owned(def), own));
        }
        let layer = self.under(entry)?;
        Some((layer.id(), Cow::Borrowed(&layer.def), self.own_on(&layer.id())))
    }

    fn own_look(&self, entry: &Entry) -> Option<(LayerDef, bool)> {
        let own = self.mode != Mode::Sketch && entry.id == self.entry.id;
        if own { self.tool.look(&self.book).map(|(def, made)| (def, made.is_some())) } else { None }
    }

    /// The look the tool in hand starts from, by its name.
    pub(super) fn look_in_hand(&self) -> Option<(LayerId, u32)> {
        self.worn(self.entry).map(|(id, def, _)| (id, def.weight))
    }

    /// The style as `entry` draws with it: the pen has the look of its layer, but for what was set by hand since.
    fn styled(&self, entry: &Entry) -> Style {
        let mut style = self.style;
        if let Some(Pen { size, dash, colour, .. }) = self.apart.filter(|_| self.own_look(entry).is_some()) {
            style.pen = Pen { size, dash, colour, ..style.pen };
        }
        if let Some((_, def, own)) = self.worn(entry) {
            style.pen = def.onto(style.pen, entry.kind.rules(), own);
        }
        style
    }

    /// What new marks are made with.
    pub fn style(&self) -> Style {
        self.styled(self.entry)
    }

    fn own_on(&self, layer: &LayerId) -> Own {
        if self.own.0.as_ref() == Some(layer) { self.own.1 } else { Own::default() }
    }

    /// Sets the style by hand. On a layer, a value that was set becomes the pen's own, or the layer's again when it is
    /// the same.
    pub(super) fn wear(&mut self, style: Style) {
        let was = self.style();
        if self.tune.is_none() && self.own_look(self.entry).is_some_and(|(_, made)| made) {
            return self.dress(was.pen, style.pen);
        }
        if let Some((id, def, mut own)) = self.worn(self.entry) {
            let ruled = self.entry.kind.rules();
            let look = def.onto(style.pen, ruled, Own::default());
            if style.pen.size != was.pen.size {
                own.weight = ruled && style.pen.size != look.size;
            }
            if style.pen.dash != was.pen.dash {
                own.dash = ruled && style.pen.dash != look.dash;
            }
            if style.pen.colour != was.pen.colour {
                own.colour = style.pen.colour != look.colour;
            }
            self.own = (Some(id), own);
        }
        // Only what was set: the rest shows the layer's look, and the pen's own waits for where there is none.
        let own = self.own_look(self.entry).is_some();
        let before = self.apart.filter(|_| own).unwrap_or(self.style.pen);
        let mut kept = style;
        if style.pen.size == was.pen.size {
            kept.pen.size = before.size;
        }
        if style.pen.dash == was.pen.dash {
            kept.pen.dash = before.dash;
        }
        if style.pen.colour == was.pen.colour {
            kept.pen.colour = before.colour;
        }
        if own {
            self.apart = Some(kept.pen);
            let Pen { size, dash, colour, .. } = self.style.pen;
            kept.pen = Pen { size, dash, colour, ..kept.pen };
        }
        self.style = kept;
        self.changed.chrome = true;
    }

    /// What the tool in hand has made takes the pen. A size that is turned on and on is one step to undo.
    fn dress(&mut self, was: Pen, pen: Pen) {
        let before = self.revision;
        self.act(&Act::Dress(pen));
        if self.revision == before {
            return;
        }
        let turned = was.size != pen.size && Pen { size: pen.size, ..was } == pen;
        if turned && self.turned == Some(before) {
            self.history.join();
        }
        self.turned = turned.then_some(self.revision);
    }

    /// Why nothing is drawn on the layer of the tool in hand, if so.
    pub(super) fn shut(&self) -> Option<String> {
        if !self.entry.kind.controls().contains(&Control::Colour) {
            return None;
        }
        let (id, def, _) = self.worn(self.entry)?;
        def.closed().or_else(|| self.book.layer(&id)?.closed(self.book.drawn_on(&self.sheet).without))
    }

    pub(super) fn live_layer(&self, id: &str) -> Result<&Layer, PadError> {
        let id = LayerId(id.to_owned());
        self.book.layer(&id).filter(|l| !l.meta.deleted).ok_or(PadError::NoLayer(id.0))
    }

    /// A name that no other layer has, of the project or of the same sketch: a drawing's file names its layers, and so does a
    /// call. A sketch's background is called as the sketch and listed as what it is, so it takes no name away.
    fn free_name(&self, name: &str, of: Option<&SheetId>, but: Option<&LayerId>) -> Result<(), PadError> {
        let same = |l: &Layer| {
            let other = l.def.of.as_ref() == of && but.is_none_or(|b| b.0 != l.meta.id);
            let told = l.def.of.is_none() || l.def.system.as_deref() != Some(BEHIND);
            other && told && l.def.name.eq_ignore_ascii_case(name)
        };
        if self.book.layers.iter().any(|l| !l.meta.deleted && same(l)) {
            return Err(PadError::Invalid("another layer has that name"));
        }
        Ok(())
    }

    /// The live layer a call or a hand names: on a sketch one of its own, else the project's.
    pub(super) fn named(&self, name: &str) -> Result<Layer, PadError> {
        let found = self.book.layer_called(self.sketch_in_hand(), name, None);
        found.cloned().ok_or_else(|| PadError::NoLayer(name.to_owned()))
    }

    /// Makes a layer in this system or that of the picked one, or one of the sketch in hand, and picks it.
    pub(super) fn new_layer(&mut self, name: String, system: Option<String>) -> Result<(), PadError> {
        let of = match self.whose() {
            Whose::Sketch(on) => Some(on.clone()),
            _ => None,
        };
        let system = system.or_else(|| self.picked().and_then(|l| l.def.system.clone())).filter(|_| of.is_none());
        let def = LayerDef { system, of, ..LayerDef::new(name.trim().to_owned()) };
        self.free_name(&def.name, def.of.as_ref(), None)?;
        let id = self.ids.layer(&self.book);
        self.commit_or_refuse(vec![Edit::AddLayer { id: id.clone(), def }])?;
        self.take_up_layer(Some(id));
        Ok(())
    }

    /// The same change of all of them, as one step.
    pub(super) fn set_layers(&mut self, layers: &[String], change: &Relayer) -> Result<(), PadError> {
        let mut edits = Vec::new();
        for layer in layers {
            let was = self.live_layer(layer)?;
            let (id, def) = (was.id(), change.clone().onto(&was.def));
            if def != was.def {
                self.free_name(&def.name, def.of.as_ref(), Some(&id))?;
                edits.push(Edit::SetLayer { id, def });
            }
        }
        if edits.is_empty() {
            return Ok(());
        }
        self.put_down();
        self.commit_or_refuse(edits)
    }

    /// The layers go, and all that lies on them (V255): the page has told what that is, and asked.
    pub(super) fn delete_layers(&mut self, layers: &[String]) -> Result<(), PadError> {
        let mut edits = Vec::new();
        for layer in layers {
            let id = self.live_layer(layer)?.id();
            edits.extend(self.book.lying_on(&id).into_iter().map(|(sheet, id)| Edit::Delete { sheet, id }));
            edits.push(Edit::DeleteLayer { id });
        }
        self.put_down();
        self.commit_or_refuse(edits)
    }

    /// How much lies on each layer, for the window that lists them, with what lies on none under no name.
    pub fn held_by_layers(&self) -> Vec<OnLayer> {
        let layers = self.listed_layers().map(|l| Some(l.id()));
        layers.chain([None]).map(|id| OnLayer::of(&self.book, id)).collect()
    }

    /// Shows a layer that is hidden or faded, here too: what is drawn on is seen.
    pub(super) fn uncovers(&self, id: &LayerId) -> Vec<Edit> {
        let passed = self.book.layer(id).map(|l| &l.def).filter(|def| def.passed());
        let shown = |def: &LayerDef| LayerDef { hidden: false, faded: false, ..def.clone() };
        let edit = passed.map(|def| Edit::SetLayer { id: id.clone(), def: shown(def) });
        edit.into_iter().chain(self.hides_here(std::slice::from_ref(id), false)).collect()
    }

    /// Picks the layer for what is drawn next, or none, and lays what is selected on it: all of its look is the
    /// layer's again.
    pub(super) fn pick_layer(&mut self, layer: Option<String>) -> Result<(), PadError> {
        let layer = layer.map(|id| self.live_layer(&id).map(Layer::id)).transpose()?;
        let whose = self.whose();
        let may = |l: &Layer| matches!(whose, Whose::Nobody) || self.draws_on(whose) && whose.has(l);
        if layer.as_ref().and_then(|id| self.book.layer(id)).is_some_and(|l| !may(l)) {
            return Err(PadError::Invalid("a sketch is drawn on layers of its own, and a drawing on the project's"));
        }
        let (on, items, said) = self.free();
        let sheet = self.book.sheet(&on);
        let view = |id: &ItemId| sheet.and_then(|s| s.item(id)).is_some_and(|i| matches!(i.body, Body::View(_)));
        let laid = items.into_iter().filter(|id| !view(id));
        let lay = |id| Edit::Lay { sheet: on.clone(), id, layer: layer.clone(), own: Own::default() };
        let edits: Vec<Edit> = layer.iter().flat_map(|id| self.uncovers(id)).chain(laid.map(lay)).collect();
        if !edits.is_empty() {
            self.commit_or_refuse(edits)?;
            if let Some(said) = said {
                self.report(said);
            }
        }
        self.take_up_layer(layer);
        self.own = Default::default();
        self.changed.chrome = true;
        Ok(())
    }

    /// The items selected on the sheet.
    pub(super) fn laid(&self) -> Vec<ItemId> {
        if self.status.selected > 0 { self.tool.selection() } else { Vec::new() }
    }

    /// The items selected, and the drawing they lie on: this sheet, or another where all of them are on that.
    pub(super) fn laid_on(&self) -> (SheetId, Vec<ItemId>) {
        let picked = if self.status.selected > 0 { self.held_things() } else { Things::default() };
        picked.on_one(&self.sheet)
    }

    /// What the list shows; `None` in the Sketch of the pad alone.
    pub(super) fn layers_view(&self) -> Option<LayersView> {
        let whose = self.whose();
        if matches!(whose, Whose::Nobody) {
            return None;
        }
        let (sheet, laid) = self.laid_on();
        let sheet = self.book.sheet(&sheet);
        let on: Vec<&LayerId> = laid.iter().filter_map(|id| Some(&sheet?.item(id)?.on.as_ref()?.layer)).collect();
        let viewed = self.viewed().map(|(_, v)| v);
        let here = self.book.sheet(&self.sheet).filter(|_| viewed.is_none() && matches!(whose, Whose::Project));
        let without = viewed.map(|v| &v.without).or(here.map(|s| &s.head.without));
        let view = |l: &Layer| {
            let id = l.id();
            let out = without.is_some_and(|w| w.contains(&id));
            LayerView { holds: on.contains(&&id), out, id: id.0, def: l.def.clone() }
        };
        Some(LayersView {
            list: self.listed_layers().map(view).collect(),
            picked: self.picked().map(|l| l.id().0),
            own: self.own_in_hand(),
            alone: self.one_alone(),
            sketch: matches!(whose, Whose::Sketch(_)),
            view: viewed.and_then(|v| self.book.sheet(&v.of)).map(|s| s.head.name.clone()),
            here: here.map(|s| s.head.name.clone()),
            systems: match whose {
                Whose::Project => self.book.systems().into_iter().map(str::to_owned).collect(),
                _ => Vec::new(),
            },
            titled: self.viewed().filter(|(_, v)| !v.copy).map(|(id, v)| (id, v.titled)),
        })
    }

    /// The placed view that is selected, when it alone is.
    fn viewed(&self) -> Option<(ItemId, &View)> {
        let [id] = &self.laid()[..] else { return None };
        match &self.book.sheet(&self.sheet)?.item(id)?.body {
            Body::View(view) => Some((id.clone(), view)),
            _ => None,
        }
    }

    /// Leaves the layers out of the selected view, or shows them there again; without one, in the drawing in hand. There one that
    /// is shown is there to see, so it is hidden and faded nowhere.
    pub(super) fn leave_out(&mut self, layers: &[String], out: bool) -> Result<(), PadError> {
        let layers = layers.iter().map(|l| Ok(self.live_layer(l)?.id())).collect::<Result<Vec<_>, PadError>>()?;
        if let Some((id, view)) = self.viewed() {
            let without = leaving(&view.without, &layers, out);
            if without == view.without {
                return Ok(());
            }
            return self.commit_or_refuse(vec![Edit::LeaveOut { sheet: self.sheet.clone(), id, without }]);
        }
        let seen = |id: &LayerId| {
            let was = &self.book.layer(id)?.def;
            let def = LayerDef { hidden: was.hidden && out, faded: false, ..was.clone() };
            (def != *was).then(|| Edit::SetLayer { id: id.clone(), def })
        };
        let edits: Vec<Edit> = layers.iter().filter_map(seen).chain(self.hides_here(&layers, out)).collect();
        if edits.is_empty() { Ok(()) } else { self.commit_or_refuse(edits) }
    }

    /// The edit that hides these layers in the drawing in hand alone, or shows them there; none where it does.
    pub(super) fn hides_here(&self, layers: &[LayerId], out: bool) -> Option<Edit> {
        let here = self.book.drawn_on(&self.sheet).without;
        let without = leaving(here, layers, out);
        (without != here).then(|| Edit::HideLayers { sheet: self.sheet.clone(), without })
    }

    /// What the pen in hand has of its own on its layer.
    pub(super) fn own_in_hand(&self) -> Own {
        self.worn(self.entry).map(|(_, _, own)| own).unwrap_or_default()
    }
}

impl ToJson for LayersView {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("list", &self.list)
            .field("picked", &self.picked)
            .field("own", &self.own)
            .field("view", &self.view)
            .field_if(self.here.is_some(), "here", &self.here)
            .field_if(self.alone, "alone", &true)
            .field_if(self.sketch, "sketch", &true)
            .field_if(!self.systems.is_empty(), "systems", &self.systems)
            .field_if(self.titled.is_some(), "titled", &self.titled.as_ref().map(|(_, on)| on))
            .field_if(self.titled.is_some(), "placed", &self.titled.as_ref().map(|(id, _)| &id.0))
            .field("kinds", &Kind::ALL)
            .field("weights", &LayerDef::OFFERED.as_slice());
    }
}

impl ToJson for LayerView {
    fn write(&self, out: &mut Out) {
        let d = &self.def;
        out.obj()
            .field("id", &self.id)
            .field("name", &d.name)
            .field("kind", &d.kind)
            .field("weight", &d.weight)
            .field("dash", &d.dash)
            .field("colour", &d.colour)
            .field("hidden", &d.hidden)
            .field("locked", &d.locked)
            .field("holds", &self.holds)
            .field("out", &self.out)
            .field_if(d.faded, "faded", &true)
            .field_if(d.system.is_some(), "system", &d.system);
    }
}

impl FromJson for Filed {
    fn read(v: &Value) -> Result<Self, Error> {
        if String::read(v)? == "none" { Ok(Self(None)) } else { Kind::read(v).map(|k| Self(Some(k))) }
    }
}
