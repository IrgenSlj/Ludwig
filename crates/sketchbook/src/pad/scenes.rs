//! The window of the scenes (4.4): the kept views in their order, which is the order of the show. The row `view` keeps, changes,
//! sorts and removes them; where a view of 3D stands is the page's.

use super::Pad;
use super::command::PadError;
use ludwig_ops::modes::Mode;

impl Pad {
    /// Opens or shuts the window; a sketch has none.
    pub(super) fn show_scenes(&mut self) -> Result<(), PadError> {
        self.scenes = !self.scenes && self.mode != Mode::Sketch;
        self.changed.chrome = true;
        Ok(())
    }

    /// Their names, in order.
    pub(super) fn scenes_view(&self) -> Option<Vec<String>> {
        let open = self.scenes && self.mode != Mode::Sketch;
        open.then(|| self.book.live_eyes().map(|eye| eye.def.name.clone()).collect())
    }
}
