//! The window of the scenes (4.4, 4.5): the kept views in their order, which is the order of the show, and how those go along that
//! are walks. The row `view` keeps, changes, sorts and removes them; where a view of 3D stands is the page's.

use super::Pad;
use super::command::PadError;
use ludwig_book::eye::EyeId;
use ludwig_book::json::{Out, ToJson};
use ludwig_book::model::{Body, ItemId};
use ludwig_book::placed;
use ludwig_book::walk::{Rail, Walk};
use ludwig_ops::modes::Mode;

/// What the window shows: `{"all": [{"name", "folder", "still", "walk"}], "line"}`.
#[derive(Clone, Debug, PartialEq)]
pub struct ScenesView {
    all: Vec<Scene>,
    /// The line that is picked alone: a new walk goes along it.
    line: Option<ItemId>,
}

#[derive(Clone, Debug, PartialEq)]
struct Scene {
    name: String,
    folder: Option<String>,
    /// A walk can go through it: it stands still, in perspective.
    still: bool,
    /// As a call says it, with all that it is.
    walk: Option<Says>,
}

#[derive(Clone, Debug, PartialEq)]
struct Says {
    walk: Walk,
    /// The names of what it goes through, those that are still there.
    through: Vec<String>,
}

impl Pad {
    /// Opens or shuts the window; a sketch has none.
    pub(super) fn show_scenes(&mut self) -> Result<(), PadError> {
        self.scenes = !self.scenes && self.mode != Mode::Sketch;
        self.changed.chrome = true;
        Ok(())
    }

    pub(super) fn scenes_view(&self) -> Option<ScenesView> {
        if !self.scenes || self.mode == Mode::Sketch {
            return None;
        }
        let name = |id: &EyeId| self.book.live_eyes().find(|e| e.id() == *id).map(|e| e.def.name.clone());
        let says = |walk: &Walk| {
            let through =
                if let Rail::Through(eyes) = &walk.by { eyes.iter().filter_map(name).collect() } else { vec![] };
            Says { walk: walk.clone(), through }
        };
        let all = self.book.live_eyes().map(|eye| Scene {
            name: eye.def.name.clone(),
            folder: eye.def.folder.clone(),
            still: eye.def.walk.is_none() && eye.def.stand.perspective,
            walk: eye.def.walk.as_ref().map(says),
        });
        Some(ScenesView { all: all.collect(), line: self.line_picked() })
    }

    fn line_picked(&self) -> Option<ItemId> {
        let [id] = &*self.tool.selection() else { return None };
        let sheet = self.book.sheet(&self.sheet).filter(|s| placed::stands(s))?;
        matches!(sheet.item(id)?.body, Body::Path(_)).then(|| id.clone())
    }
}

impl ToJson for ScenesView {
    fn write(&self, out: &mut Out) {
        let line = self.line.as_ref().map(|l| &l.0);
        out.obj().field("all", &self.all).field_if(line.is_some(), "line", &line);
    }
}

impl ToJson for Scene {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("name", &self.name).field_if(self.folder.is_some(), "folder", &self.folder);
        o.field("still", &self.still).field_if(self.walk.is_some(), "walk", &self.walk);
    }
}

impl ToJson for Says {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        match &self.walk.by {
            Rail::Line { line, eye, back, .. } => o.field("line", &line.0).field("eye", eye).field("back", back),
            Rail::Through(_) => o.field("through", &self.through),
        };
        o.field("pace", &self.walk.pace);
    }
}
