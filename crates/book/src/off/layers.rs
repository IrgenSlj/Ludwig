//! The layers hidden, locked or set alone: the edits that do it, by hand and by call.

use super::{Act, Mark, Others, act, depth, is_own};
use crate::edit::Edit;
use crate::layer::{Layer, LayerDef, LayerId, leaving};
use crate::model::{Book, Hid, Sheet, SheetHead, SheetId, SheetKind};

/// Whose layers are meant: a sketch's own, or the project's.
pub type Of<'a> = Option<&'a SheetId>;

impl Book {
    fn meant<'a>(&'a self, of: Of<'a>) -> impl Iterator<Item = &'a Layer> {
        self.layers.iter().filter(move |l| !l.meta.deleted && l.def.of.as_ref() == of)
    }

    /// The drawings that hide such layers besides what the model hides: not one of one's own, which has a list for itself.
    fn heads<'a>(&'a self, of: Of<'a>) -> impl Iterator<Item = &'a SheetHead> {
        let mine = move |s: &&Sheet| match of {
            Some(sketch) => s.head.meta.id == sketch.0,
            None => s.head.kind != SheetKind::Trace && !is_own(s),
        };
        self.sheets.iter().filter(|s| !s.head.meta.deleted).filter(mine).map(|s| &s.head)
    }

    /// The drawing in hand, where it hides these layers for itself.
    fn hides_alone(&self, of: Of, on: Option<&SheetId>) -> Option<&SheetHead> {
        self.sheet(on?).filter(|s| of.is_none() && is_own(s)).map(|s| &s.head)
    }

    /// The layers that the drawing in hand hides, each once: with those the model hides where it goes by that.
    pub fn hidden_on(&self, on: &SheetId) -> Vec<LayerId> {
        self.sheet(on)
            .map_or_else(Vec::new, |s| if is_own(s) { self.layers_out(&s.head) } else { s.head.without.clone() })
    }

    /// Whether the drawing in hand hides layers and things for itself, and not in the model.
    pub fn hides_there_alone(&self, on: &SheetId) -> bool {
        self.sheet(on).is_some_and(is_own)
    }

    /// What the eye of these layers does with the drawing in hand: one of one's own hides or shows them for itself, a view of the model does so
    /// in the model, and so in all its views (V555). With `unfade` they are faint nowhere after it.
    pub fn by_eye(&self, on: &SheetId, layers: &[LayerId], out: bool, unfade: bool) -> Vec<Edit> {
        let own = self.hides_there_alone(on);
        let set = |id: &LayerId| {
            let was = &self.layer(id)?.def;
            let hidden = if own { was.hidden } else { out };
            let def = LayerDef { hidden, faded: was.faded && !unfade, ..was.clone() };
            (def != *was).then(|| Edit::SetLayer { id: id.clone(), def })
        };
        let here = self.hidden_on(on);
        // A view of the model from an older file may hide some by a list of its own: what is shown leaves it.
        let without = if own || !out { leaving(&here, layers, out) } else { here.clone() };
        let list = (without != here).then(|| Edit::HideLayers { sheet: on.clone(), without });
        layers.iter().filter_map(set).chain(list).collect()
    }

    /// Whether a layer of these is out of sight as the commands have it: in the drawing in hand where it hides for itself, else in the model.
    pub fn layer_off(&self, of: Of, on: Option<&SheetId>, layer: &Layer) -> bool {
        self.hides_alone(of, on).map_or(layer.def.hidden, |head| head.left_out().layer(layer))
    }

    /// Whether layers are alone, the others hidden.
    pub fn layers_alone(&self, of: Of, on: Option<&SheetId>) -> bool {
        let deep = self.deep(of);
        let hid = |l: &Layer| l.def.hidden && l.def.was.last().is_some_and(|b| b.at == deep && !b.off.hidden);
        self.hides_alone(of, on).is_some_and(|h| !h.was.is_empty()) || self.meant(of).any(hid)
    }

    /// How many times layers are set alone with the drawing `on` in hand, one inside the other.
    pub fn layers_deep(&self, of: Of, on: Option<&SheetId>) -> u32 {
        let here = self.hides_alone(of, on).and_then(|h| h.was.last()).map_or(0, |hid| hid.at);
        if here > 0 { here } else { self.deep(of) }
    }

    /// The same in the model.
    fn deep(&self, of: Of) -> u32 {
        let marks: Vec<Mark> = self.meant(of).map(|l| l.def.mark()).collect();
        let heads = self.heads(of).filter_map(|h| h.was.last()).map(|l| l.at);
        heads.fold(depth(&marks), u32::max)
    }

    /// The edits that do it to the layers `picked`, with the drawing in hand, `on`: one that is to be seen is not hidden there
    /// either. None where all is so already.
    pub fn mend_layers(&self, of: Of, on: Option<&SheetId>, what: Act, picked: &[LayerId]) -> Vec<Edit> {
        let all: Vec<&Layer> = self.meant(of).collect();
        if let Some(head) = self.hides_alone(of, on) {
            return self.mend_own(head, &all, what, picked);
        }
        let mut marks: Vec<(Mark, bool)> = all.iter().map(|l| (l.def.mark(), picked.contains(&l.id()))).collect();
        act(&mut marks, what);
        let set = all.into_iter().zip(marks).filter(|(l, (to, _))| l.def.mark() != *to);
        let mut edits: Vec<Edit> =
            set.map(|(l, (to, _))| Edit::SetLayer { id: l.id(), def: l.def.clone().marked(to) }).collect();
        edits.extend(self.mend_lists(of, on, what, picked));
        edits
    }

    /// The same on a drawing that hides for itself: what is hidden is its own list, what is faint or locked is so in the model.
    fn mend_own(&self, head: &SheetHead, all: &[&Layer], what: Act, picked: &[LayerId]) -> Vec<Edit> {
        let (was, deep) = (self.layers_out(head), head.was.last().map_or(0, |hid| hid.at));
        let ids = || all.iter().map(|l| l.id());
        let deeper = |now: &Vec<LayerId>| {
            let hid = (*now != was).then(|| Hid { at: deep + 1, without: was.clone() });
            head.was.iter().cloned().chain(hid).collect()
        };
        let (now, before): (Vec<LayerId>, Vec<Hid>) = match what {
            Act::Hide => (leaving(&was, picked, true), Vec::new()),
            Act::Show | Act::Free => (leaving(&was, picked, false), Vec::new()),
            Act::Alone(Others::Hidden) => {
                let more = ids().filter(|l| !was.contains(l));
                let now = was.iter().cloned().chain(more).filter(|l| !picked.contains(l)).collect();
                let before = deeper(&now);
                (now, before)
            }
            Act::SwapHidden => (ids().filter(|l| !was.contains(l)).collect(), Vec::new()),
            Act::Back if deep > 0 => {
                let (last, rest) = head.was.split_last().expect("one is deep");
                (last.without.clone(), rest.to_vec())
            }
            Act::Alone(_) => (leaving(&was, picked, false), head.was.clone()),
            Act::Lock | Act::Unlock | Act::Back | Act::SwapLocked => (was.clone(), head.was.clone()),
        };
        let mut edits = Vec::new();
        if now != was || before != head.was {
            edits.push(Edit::SetAside { sheet: SheetId(head.meta.id.clone()), without: now, was: before });
        }
        if matches!(what, Act::Hide | Act::Alone(Others::Hidden) | Act::SwapHidden) || what == Act::Back && deep > 0 {
            return edits;
        }
        let mut marks: Vec<(Mark, bool)> = all.iter().map(|l| (l.def.mark(), picked.contains(&l.id()))).collect();
        act(&mut marks, what);
        for (layer, (mut to, _)) in all.iter().zip(marks) {
            let was = layer.def.mark();
            if what != Act::Back {
                to.off.hidden = was.off.hidden;
            }
            if to.off != was.off || what == Act::Back && to != was {
                edits.push(Edit::SetLayer { id: layer.id(), def: layer.def.clone().marked(to) });
            }
        }
        edits
    }

    /// The same for the lists of what drawings hide alone.
    fn mend_lists(&self, of: Of, on: Option<&SheetId>, what: Act, picked: &[LayerId]) -> Vec<Edit> {
        let deep = self.deep(of);
        if what == Act::Back {
            let back = |h: &SheetHead| {
                let mut was = h.was.clone();
                let without = was.pop_if(|hid| hid.at == deep)?.without;
                Some(Edit::SetAside { sheet: SheetId(h.meta.id.clone()), without, was })
            };
            return self.heads(of).filter_map(back).collect();
        }
        let Some(Sheet { head, .. }) = on.and_then(|on| self.sheet(on)) else { return Vec::new() };
        let without = leaving(&head.without, picked, false);
        if without == head.without {
            return Vec::new();
        }
        let sheet = SheetId(head.meta.id.clone());
        match what {
            Act::Alone(_) => {
                let hid = Hid { at: deep + 1, without: head.without.clone() };
                vec![Edit::SetAside { sheet, without, was: head.was.iter().cloned().chain([hid]).collect() }]
            }
            Act::Show | Act::Free => vec![Edit::HideLayers { sheet, without }],
            _ => Vec::new(),
        }
    }
}
