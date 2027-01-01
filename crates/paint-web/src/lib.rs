//! The paint module of Ludwig's page: `ludwig_paint::ask` behind plain exported functions.
//!
//! The page loads it after first paint. It copies a question's bytes into this module's exchange buffer ([`io_reserve`]), calls
//! [`paint_show`], reads the answer from [`io_ptr`], and fetches the tiles that changed one by one. This crate holds only the
//! export attributes; every rule lives in `ludwig-paint`, with its tests.
//!
//! Build: `cargo build -p ludwig-paint-web --target wasm32-unknown-unknown --profile wasm`.

#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::too_many_lines))]

use ludwig_paint::ask::Runs;
use ludwig_paint::tray::Slot;
use std::array::from_fn;
use std::cell::RefCell;

thread_local! {
    static IO: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static RUNS: RefCell<Runs> = RefCell::default();
    /// Eight for paint with water, then eight for thick paint.
    static SLOTS: RefCell<[Slot; 16]> = RefCell::new(from_fn(|n| if n < 8 { Slot::default() } else { Slot::thick() }));
}

/// What a question that is none is answered with.
const REFUSED: u32 = u32::MAX;

/// The exchange buffer's address in linear memory; it moves when the buffer grows.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn io_ptr() -> u32 {
    IO.with(|io| io.borrow().as_ptr() as usize as u32)
}

/// Sizes the buffer to `n` bytes for the page to write a question into; returns its address.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn io_reserve(n: u32) -> u32 {
    IO.with(|io| {
        let mut io = io.borrow_mut();
        io.resize(n as usize, 0);
        io.as_ptr() as usize as u32
    })
}

/// Puts an answer in the buffer and returns its length.
fn put(answer: Option<Vec<u8>>) -> u32 {
    let Some(answer) = answer else { return REFUSED };
    IO.with(|io| {
        *io.borrow_mut() = answer;
        io.borrow().len() as u32
    })
}

/// Shows a run as the question in the buffer's first `n` bytes says (`Runs::show`).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn paint_show(n: u32) -> u32 {
    let question = IO.with(|io| io.borrow().get(..n as usize).map(<[u8]>::to_vec));
    put(question.and_then(|q| RUNS.with(|runs| runs.borrow_mut().show(&q))))
}

/// Has the light on a run come from elsewhere (`Runs::lit`): to the right, up and out of the sheet.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn paint_lit(run: u32, x: f32, y: f32, up: f32) -> u32 {
    put(RUNS.with(|runs| runs.borrow_mut().lit(run, [x, y, up])))
}

/// Takes the washes of the question in the buffer's first `n` bytes (`Runs::wet`); 0 if it is one.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn paint_wet(n: u32) -> u32 {
    let question = IO.with(|io| io.borrow().get(..n as usize).map(<[u8]>::to_vec));
    let taken = question.and_then(|q| RUNS.with(|runs| runs.borrow_mut().wet(&q)));
    taken.map_or(REFUSED, |()| 0)
}

/// Has a run's water go on (`Runs::flow`).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn paint_flow(run: u32, until: f64, most: u32) -> u32 {
    put(RUNS.with(|runs| runs.borrow_mut().flow(run, until, most)))
}

/// Puts the picture of a run's tile in the buffer (`Runs::tile`).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn paint_tile(run: u32, i: i32, j: i32) -> u32 {
    put(RUNS.with(|runs| runs.borrow().tile(run, (i, j))))
}

/// Forgets a run.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn paint_end(run: u32) {
    RUNS.with(|runs| runs.borrow_mut().end(run));
}

/// Does something in a slot of the palette; one that there is not is answered with [`REFUSED`].
fn slot(n: u32, act: impl FnOnce(&mut Slot) -> u32) -> u32 {
    SLOTS.with(|slots| slots.borrow_mut().get_mut(n as usize).map_or(REFUSED, act))
}

/// The brush comes down in a slot with a colour, 0xRRGGBB (`Slot::press`). Places are in cells from the slot's top left.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn tray_press(n: u32, x: f32, y: f32, colour: u32) -> u32 {
    let [_, red, green, blue] = colour.to_be_bytes();
    slot(n, |slot| {
        slot.press([x, y], [red, green, blue]);
        0
    })
}

/// It goes on to a place (`Slot::stir`).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn tray_stir(n: u32, x: f32, y: f32) -> u32 {
    slot(n, |slot| {
        slot.stir([x, y]);
        0
    })
}

/// It lifts, with the colour 0xRRGGBB (`Slot::lift`), or [`REFUSED`] where it is dry.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn tray_lift(n: u32) -> u32 {
    slot(n, |slot| slot.lift().map_or(REFUSED, |[red, green, blue]| u32::from_be_bytes([0, red, green, blue])))
}

/// What lies in a slot runs on (`Slot::go`): 1 while it does.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn tray_go(n: u32, steps: u32) -> u32 {
    slot(n, |slot| u32::from(slot.go(steps)))
}

/// Empties a slot.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn tray_empty(n: u32) -> u32 {
    slot(n, |slot| {
        slot.empty();
        0
    })
}

/// Puts the picture of a slot in the buffer (`Slot::picture`).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn tray_picture(n: u32) -> u32 {
    put(SLOTS.with(|slots| slots.borrow().get(n as usize).map(Slot::picture)))
}
