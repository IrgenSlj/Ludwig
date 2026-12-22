//! Ludwig Pad as a WebAssembly module: one [`Bridge`] behind plain exported functions.
//!
//! This crate holds only the export attributes. Every rule lives in `ludwig-sketchbook`; the functions here
//! forward numbers to the bridge and return its results. The client writes commands and books into the exchange
//! buffer and reads every output from it; it asks for the buffer's address with [`io_ptr`] after each call, since
//! the buffer may move when it grows.
//!
//! Build: `cargo build -p ludwig-sketchbook-web --target wasm32-unknown-unknown --profile wasm`. With the feature
//! `drafting` the same exports run a session with Ludwig's 2D drafting tools on top of the pad's: the second module,
//! which the pad's client loads on a page of its own. That module finds regions through two imports, `analysis.ask`
//! and `analysis.take`, which the page fills from its third module, `ludwig-analysis-web` (`docs/PLANE.md` 11.4a).

use std::cell::RefCell;

use ludwig_sketchbook::pad::Config;
use ludwig_sketchbook::tool::catalogue::Catalogue;
use ludwig_sketchbook::wire::{Bridge, RawInput};

thread_local! {
    static PAD: RefCell<Option<Bridge>> = const { RefCell::new(None) };
}

/// The session's tools: the pad's, with Ludwig's drafting tools on top in the `drafting` build.
fn catalogue() -> Catalogue {
    #[cfg(feature = "drafting")]
    return Catalogue::with(&ludwig_drafting::ENTRIES);
    #[cfg(not(feature = "drafting"))]
    Catalogue::pad()
}

/// Runs `f` on the bridge, or returns 0 before [`pad_new`].
fn with(f: impl FnOnce(&mut Bridge) -> u32) -> u32 {
    PAD.with(|p| p.borrow_mut().as_mut().map_or(0, f))
}

/// Starts a pad with an empty book; `seed` makes item ids distinct between devices, `epoch_ms` is the wall clock
/// at start. Returns [`Bridge::all`].
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_new(seed: u32, epoch_ms: f64) -> u32 {
    let bridge = Bridge::new(Config { project: "sketch".into(), seed, epoch_ms, catalogue: catalogue() });
    PAD.with(|p| *p.borrow_mut() = Some(bridge));
    #[cfg(all(feature = "drafting", target_arch = "wasm32"))]
    ludwig_drafting::analysis(analysis::ask);
    Bridge::all()
}

/// The drafting tools' region questions, sent to the page's analysis module as bytes.
#[cfg(all(feature = "drafting", target_arch = "wasm32"))]
#[allow(unsafe_code)]
mod analysis {
    #[link(wasm_import_module = "analysis")]
    unsafe extern "C" {
        /// Hands the analysis module `len` bytes at `question`; returns its answer's length, or -1 until it has
        /// loaded.
        #[link_name = "ask"]
        fn page_ask(question: *const u8, len: u32) -> i32;
        /// Copies the answer just measured to `answer`.
        #[link_name = "take"]
        fn page_take(answer: *mut u8);
    }

    /// The analysis module's answer; `None` until it has loaded.
    pub(crate) fn ask(question: &[u8]) -> Option<Vec<u8>> {
        // SAFETY: the page reads `len` bytes at `question` during the call and keeps no pointer to them.
        let n = unsafe { page_ask(question.as_ptr(), question.len() as u32) };
        let mut answer = vec![0; usize::try_from(n).ok()?];
        // SAFETY: the page writes the answer it just measured, `answer.len()` bytes, and keeps no pointer to it.
        unsafe { page_take(answer.as_mut_ptr()) };
        Some(answer)
    }
}

/// The exchange buffer's address in linear memory.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn io_ptr() -> u32 {
    PAD.with(|p| p.borrow().as_ref().map_or(0, |b| b.buffer().as_ptr() as usize as u32))
}

/// Grows the buffer to at least `n` bytes for the client to write into; returns its address.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn io_reserve(n: u32) -> u32 {
    with(|b| b.reserve(n as usize).as_ptr() as usize as u32)
}

/// One pointer event (codes as in [`RawInput`]); returns effect bits.
#[allow(unsafe_code, clippy::too_many_arguments)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_input(
    phase: u32,
    pointer: u32,
    id: u32,
    button: u32,
    x: f64,
    y: f64,
    pressure: f64,
    tilt_deg: f64,
    t_ms: f64,
    mods: u32,
    clicks: u32,
    resting: u32,
) -> u32 {
    with(|b| b.input(RawInput { phase, pointer, id, button, x, y, pressure, tilt_deg, t_ms, mods, clicks, resting }))
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_wheel(x: f64, y: f64, dx: f64, dy: f64, mods: u32, t_ms: f64) -> u32 {
    with(|b| b.wheel(x, y, dx, dy, mods, t_ms))
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_tick(t_ms: f64) -> u32 {
    with(|b| b.tick(t_ms))
}

/// Runs the JSON command in the first `len` bytes of the buffer.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_command(len: u32) -> u32 {
    with(|b| b.command(len as usize))
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_scene() -> u32 {
    with(Bridge::scene)
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_chrome() -> u32 {
    with(Bridge::chrome)
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_book() -> u32 {
    with(Bridge::book)
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_view() -> u32 {
    with(Bridge::view)
}

/// The active sheet's page as SVG, or as PDF when `pdf` is not 0 (`Bridge::page`), or
/// [`REFUSED`](ludwig_sketchbook::wire::REFUSED) and the reason.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_page(pdf: u32) -> u32 {
    with(|b| b.page(pdf != 0))
}

/// A row's batch, dry (`Bridge::call`): Ludwig's module only, as the pad's own rows take no call.
#[cfg(feature = "drafting")]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_call(len: u32) -> u32 {
    with(|b| b.call(len as usize))
}

/// Writes the parts for the 3D module (`Bridge::parts`).
#[cfg(feature = "drafting")]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_parts() -> u32 {
    with(|b| b.parts())
}

/// Commits the proposal (`Bridge::commit`).
#[cfg(feature = "drafting")]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_commit(len: u32) -> u32 {
    with(|b| b.commit(len as usize))
}

/// Answers a program beside the hand (`Bridge::answer`).
#[cfg(feature = "drafting")]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_answer(len: u32) -> u32 {
    with(|b| b.answer(len as usize))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_runs_before_the_pad_starts() {
        assert_eq!(pad_tick(0.0), 0);
        assert_eq!(io_ptr(), 0);
    }

    #[test]
    fn a_command_goes_through_the_buffer() {
        assert_eq!(pad_new(1, 0.0), Bridge::all());
        let json = br#"{"do":"pick","tool":"pen"}"#;
        let at = io_reserve(json.len() as u32);
        assert_ne!(at, 0);
        PAD.with(|p| p.borrow_mut().as_mut().unwrap().reserve(json.len())[..json.len()].copy_from_slice(json));
        assert_eq!(pad_command(json.len() as u32) & (1 << 31), 0);
        assert_eq!(pad_view(), 48);
    }
}
