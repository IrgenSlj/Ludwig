//! The paint module of Ludwig's page: `ludwig_paint::ask` behind plain exported functions.
//!
//! The page loads it after first paint. It copies a question's bytes into this module's exchange buffer ([`io_reserve`]), calls
//! [`paint_show`], reads the answer from [`io_ptr`], and fetches the tiles that changed one by one. This crate holds only the
//! export attributes; every rule lives in `ludwig-paint`, with its tests.
//!
//! Build: `cargo build -p ludwig-paint-web --target wasm32-unknown-unknown --profile wasm`.

#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::too_many_lines))]

use ludwig_paint::ask::Runs;
use std::cell::RefCell;

thread_local! {
    static IO: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static RUNS: RefCell<Runs> = RefCell::default();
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
