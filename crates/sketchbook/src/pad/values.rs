//! The small line beside the pointer (V368, V400): how far and at what angle the place under it is, or the two sides of a box, each as
//! it can be typed, and what is typed in its place; on a flat view also how deep what is drawn lies, where that is not on 0 (V438). Only a mouse or a pen has it: a finger would lie on it.

use super::Pad;
use super::places::Means;
use ludwig_book::family::mm;
use ludwig_math::angle;
use ludwig_ops::REST;

/// To a tenth: a length that is not whole is seen to be none.
pub(super) fn short(n: f64) -> String {
    mm((n * 10.0).round() / 10.0)
}

impl Pad {
    /// What stands beside the pointer now; empty for nothing.
    pub fn values(&self) -> String {
        if !self.assist.now.values || self.places.pointer.is_none() || self.life.current() == REST {
            return String::new();
        }
        let far = self.how_far();
        match self.deep() {
            Some(deep) if far.is_empty() => deep,
            Some(deep) => far + "  " + &deep,
            None => far,
        }
    }

    /// How far and at what angle, or the two sides, or what is typed.
    fn how_far(&self) -> String {
        let typed = self.line.typing.trim();
        let by = self.places.sight().zip(self.base()).map(|(sight, from)| sight.at - from);
        // A number alone goes with what the pointer says of the rest; all else says all there is.
        let number = !typed.is_empty() && typed.bytes().all(|b| b.is_ascii_digit() || b == b'.');
        match (self.means(&self.talk()), by) {
            (Means::Corner, Some(by)) => {
                // The first side may stand already; then what is typed is the second.
                let sides = typed.split_once(',').unwrap_or((typed, ""));
                let (first, second) = if self.places.sided() { ("", typed) } else { sides };
                let or = |typed: &str, n: f64| if typed.is_empty() { short(n.abs()) } else { typed.into() };
                or(first, by.x) + " × " + &or(second, by.y)
            }
            (Means::Length(..), Some(by)) if typed.is_empty() || number => {
                let far = if number { typed.into() } else { short(by.length()) };
                if by.length() < 0.05 {
                    return far;
                }
                let turned = (angle::degrees(by) * 10.0).round() / 10.0;
                far + "  " + &mm(if turned < 0.0 { turned + 360.0 } else { turned }) + "°"
            }
            _ => typed.into(),
        }
    }
}
