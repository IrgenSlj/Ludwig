//! Where a sheet's items lie, by id, for a batch that names many of them.
//!
//! An edit by hand names a few items, and walking the sheet for each is the quickest way. A file read in or a whole
//! drawing moved names tens of thousands, and walking the sheet for each took 54 s for 50,000. So after a few looks in
//! one sheet the ids go into a table of positions. Our own, as the standard maps cost the pad's module more than it
//! has room for.

use crate::model::{Item, Sheet, SheetId};

/// Looks in one sheet that are walked before the table is worth making.
const WALKED: usize = 16;
const FREE: u32 = u32::MAX;

/// The table of one sheet, the last one looked in.
#[derive(Default)]
pub(super) struct Index {
    sheet: Option<SheetId>,
    looks: usize,
    /// Positions by the hash of their item's id, each at its slot or the next free one; a power of two long.
    slots: Vec<u32>,
    /// The sheet's first items are in the table, this many.
    held: usize,
}

impl Index {
    /// The items moved within their sheet or one was taken out, so the positions no longer hold.
    pub fn forget(&mut self) {
        self.slots.clear();
        self.held = 0;
    }

    /// Where the item `id` lies in the sheet's list.
    pub fn find(&mut self, sheet: &Sheet, id: &str) -> Option<usize> {
        if self.sheet.as_ref().is_none_or(|s| s.0 != sheet.head.meta.id) {
            *self = Index { sheet: Some(sheet.id()), ..Index::default() };
        }
        self.looks += 1;
        if self.looks <= WALKED {
            return sheet.items.iter().position(|i| i.meta.id == id);
        }
        self.hold(&sheet.items);
        let mut slot = self.slot(id);
        while self.slots[slot] != FREE {
            let at = self.slots[slot] as usize;
            if sheet.items[at].meta.id == id {
                return Some(at);
            }
            slot = (slot + 1) & (self.slots.len() - 1);
        }
        None
    }

    /// Takes in the items added on top since the last look; at least half the slots stay free.
    fn hold(&mut self, items: &[Item]) {
        if self.slots.len() < 2 * items.len() + 2 {
            self.slots = vec![FREE; (4 * items.len() + 4).next_power_of_two()];
            self.held = 0;
        }
        for (at, item) in items.iter().enumerate().skip(self.held) {
            let mut slot = self.slot(&item.meta.id);
            while self.slots[slot] != FREE {
                slot = (slot + 1) & (self.slots.len() - 1);
            }
            self.slots[slot] = at as u32;
        }
        self.held = items.len();
    }

    /// The slot an id starts at: its FNV-1a hash.
    fn slot(&self, id: &str) -> usize {
        let hash = id.bytes().fold(0x811c_9dc5_u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
        hash as usize & (self.slots.len() - 1)
    }
}
