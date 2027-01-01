//! The paper's grain: how high each stock stands, for the media that lie on it and for the light on the page.

use ludwig_book::paper::Stock;
use ludwig_paint::grain::{Grain, PERIOD};

/// The grain of a stock.
pub fn of(stock: Stock) -> Grain {
    match stock {
        Stock::Satin | Stock::Gloss | Stock::Smooth | Stock::Tracing | Stock::Detail => Grain::SMOOTH,
        Stock::Matte | Stock::Blueprint | Stock::Blackboard => Grain::FINE,
        Stock::Watercolour => Grain::ROUGH,
        Stock::Brown | Stock::Grey => Grain::CARD,
    }
}

/// The number under which the page asks for a stock's relief ([`tile`]); 0 where its hills are too low to be seen.
pub fn code(stock: Stock) -> u32 {
    let seen = matches!(stock, Stock::Watercolour | Stock::Brown | Stock::Grey);
    Stock::ALL.iter().position(|s| *s == stock).filter(|_| seen).map_or(0, |i| i as u32 + 1)
}

/// The heights of the relief with this number, [`PERIOD`] cells wide and high, a byte each, the lowest row first.
pub fn tile(code: u32) -> Option<Vec<u8>> {
    let grain = of(*Stock::ALL.get((code as usize).checked_sub(1)?)?);
    Some((0..PERIOD * PERIOD).map(|i| grain.height(i % PERIOD, i / PERIOD)).collect())
}
