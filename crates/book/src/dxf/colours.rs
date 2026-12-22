//! A file's colours: as a thing says its own, and as the format numbers them.

use super::read::Record;
use crate::pen::{Colour, Opacity};

/// What a thing says of its colour; black or white, as the paper has it, is `None`.
#[derive(Clone, Copy)]
pub(super) enum Said {
    Layer,
    Block,
    Is(Option<Colour>),
}

pub(super) fn said(r: &Record) -> Said {
    if r.text(420).is_some() {
        return Said::Is(Some(Colour((r.int(420) & 0xff_ffff) as u32)));
    }
    match r.text(62).map(|_| r.int(62)) {
        None | Some(256) => Said::Layer,
        Some(0) => Said::Block,
        // A layer that is off has its number below zero.
        Some(n) => Said::Is(numbered(n.unsigned_abs())),
    }
}

/// How much of what lies under it a thing hides; at least the least we have.
pub(super) fn opacity(r: &Record) -> Opacity {
    let own = r.int(440);
    let by_value = own >> 24 == 2;
    let shown = if by_value { (own & 0xff) as f64 / 255.0 } else { 1.0 };
    Opacity::new(shown.max(0.1)).unwrap_or_default()
}

/// The colour of a number from 1 to 255: seven pure ones, two greys, 24 hues 15 degrees apart, each in five strengths
/// and every second one half pale, and six more greys.
pub(super) fn numbered(n: u64) -> Option<Colour> {
    const STRENGTHS: [u32; 5] = [255, 165, 127, 76, 38];
    let rgb = |r: u32, g: u32, b: u32| Some(Colour(r << 16 | g << 8 | b));
    let grey = |v: u32| rgb(v, v, v);
    let n = n as u32;
    match n {
        1..=6 => {
            let on = |bits: u32| if bits >> (n - 1) & 1 == 1 { 255 } else { 0 };
            rgb(on(0b10_0011), on(0b00_1110), on(0b11_1000))
        }
        8 => grey(128),
        9 => grey(192),
        10..=249 => {
            let (hue, shade) = (n / 10 - 1, n % 10);
            let strong = STRENGTHS[(shade / 2) as usize];
            let pale = if shade % 2 == 1 { strong / 2 } else { 0 };
            // Along each sixth of the circle one channel is full, one empty and one on its way, in quarters.
            let (sixth, quarter) = (hue / 4, hue % 4);
            let part = |of: u32| pale + (strong - pale) * of / 4;
            let (full, up, down, none) = (part(4), part(quarter), part(4 - quarter), part(0));
            match sixth {
                0 => rgb(full, up, none),
                1 => rgb(down, full, none),
                2 => rgb(none, full, up),
                3 => rgb(none, down, full),
                4 => rgb(up, none, full),
                _ => rgb(full, none, down),
            }
        }
        250..=255 => grey([51, 91, 132, 173, 214, 255][(n - 250) as usize]),
        _ => None,
    }
}

/// The number of the colour nearest to this one; our own ink is black or white, as the paper has it.
pub(super) fn number(colour: Option<Colour>) -> u64 {
    let Some(Colour(rgb)) = colour else { return 7 };
    let off = |n: &u64| {
        let of = numbered(*n).map_or(0, |c| c.0);
        let apart = |shift: u32| u64::from((rgb >> shift & 0xff).abs_diff(of >> shift & 0xff)).pow(2);
        apart(16) + apart(8) + apart(0)
    };
    (1..=255).filter(|n| *n != 7).min_by_key(off).unwrap_or(7)
}

/// Whether the format has the colour itself.
pub(super) fn exact(colour: Colour) -> bool {
    numbered(number(Some(colour))) == Some(colour)
}
