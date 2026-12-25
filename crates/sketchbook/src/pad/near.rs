//! The values at the pointer (C7): a secondary click, or two fingers tapped on glass, brings the value keys of the
//! tool in hand to where it happened, as photo editors do. They stay while values are set there. A press on the
//! sheet, Esc, another tool or presenting sends them back to the rail; that press, and a tap series it begins,
//! draws nothing.

use super::Pad;
use crate::Point2;
use crate::tool::catalogue::LUDWIG;
use ludwig_ops::REST;

impl Pad {
    /// The values come to `at`, screen px, when the tool reads any and nothing is in progress. At rest two `fingers` open
    /// the keys that fit what is chosen.
    pub(super) fn values_here(&mut self, at: Point2, fingers: bool) {
        if LUDWIG && fingers && self.life.current() == REST {
            return self.secondary(at, None);
        }
        if self.controls().is_empty() || self.tool.busy() || self.presenting {
            return;
        }
        self.values_at = Some(at);
        self.changed.chrome = true;
    }

    /// Sends the values back to the rail; whether they were out.
    pub(super) fn values_home(&mut self) -> bool {
        let out = self.values_at.take().is_some();
        self.changed.chrome |= out;
        out
    }

    /// A press begins on the sheet with `count` in its tap series: whether it is kept from the tool because it
    /// sent the values home, or followed such a press in one series.
    pub(super) fn homing(&mut self, count: u32) -> bool {
        self.homing = self.values_home() || (self.homing && count > 1);
        self.homing
    }
}
