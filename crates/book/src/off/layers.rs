//! The layers hidden, locked or set alone: the edits that do it, by hand and by call.

use super::{Act, Mark, act, depth};
use crate::edit::Edit;
use crate::layer::{Layer, LayerId, leaving};
use crate::model::{Book, Hid, SheetHead, SheetId, SheetKind};

/// Whose layers are meant: a sketch's own, or the project's.
pub type Of<'a> = Option<&'a SheetId>;

impl Book {
    fn meant<'a>(&'a self, of: Of<'a>) -> impl Iterator<Item = &'a Layer> {
        self.layers.iter().filter(move |l| !l.meta.deleted && l.def.of.as_ref() == of)
    }

    /// The drawings that can hide such layers, each for itself.
    fn heads<'a>(&'a self, of: Of<'a>) -> impl Iterator<Item = &'a SheetHead> {
        let mine = move |h: &&SheetHead| match of {
            Some(sketch) => h.meta.id == sketch.0,
            None => h.kind != SheetKind::Trace,
        };
        self.sheets.iter().map(|s| &s.head).filter(|h| !h.meta.deleted).filter(mine)
    }

    /// How many times layers are set alone, one inside the other.
    pub fn layers_deep(&self, of: Of) -> u32 {
        let marks: Vec<Mark> = self.meant(of).map(|l| l.def.mark()).collect();
        let heads = self.heads(of).filter_map(|h| h.was.last()).map(|l| l.at);
        heads.fold(depth(&marks), u32::max)
    }

    /// The edits that do it to the layers `picked`, with the drawing in hand, `on`: one that is to be seen is not hidden there
    /// either. None where all is so already.
    pub fn mend_layers(&self, of: Of, on: &SheetId, what: Act, picked: &[LayerId]) -> Vec<Edit> {
        let all: Vec<&Layer> = self.meant(of).collect();
        let mut marks: Vec<(Mark, bool)> = all.iter().map(|l| (l.def.mark(), picked.contains(&l.id()))).collect();
        act(&mut marks, what);
        let set = all.into_iter().zip(marks).filter(|(l, (to, _))| l.def.mark() != *to);
        let mut edits: Vec<Edit> =
            set.map(|(l, (to, _))| Edit::SetLayer { id: l.id(), def: l.def.clone().marked(to) }).collect();
        edits.extend(self.mend_lists(of, on, what, picked));
        edits
    }

    /// The same for the lists of what drawings hide alone.
    fn mend_lists(&self, of: Of, on: &SheetId, what: Act, picked: &[LayerId]) -> Vec<Edit> {
        let deep = self.layers_deep(of);
        if what == Act::Back {
            let back = |h: &SheetHead| {
                let mut was = h.was.clone();
                let without = was.pop_if(|hid| hid.at == deep)?.without;
                Some(Edit::SetAside { sheet: SheetId(h.meta.id.clone()), without, was })
            };
            return self.heads(of).filter_map(back).collect();
        }
        let Some(head) = self.sheet(on).map(|s| &s.head) else { return Vec::new() };
        let without = leaving(&head.without, picked, false);
        if without == head.without {
            return Vec::new();
        }
        let sheet = on.clone();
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
