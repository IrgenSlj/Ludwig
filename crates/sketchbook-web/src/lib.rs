//! Ludwig as a WebAssembly module: one [`Bridge`] behind plain exported functions.
//!
//! This crate holds only the export attributes. Every rule lives in `ludwig-sketchbook`; the functions here
//! forward numbers to the bridge and return its results. The client writes commands and books into the exchange
//! buffer and reads every output from it; it asks for the buffer's address with [`io_ptr`] after each call, since
//! the buffer may move when it grows.
//!
//! Build: `tools/pad.sh`, which writes it as `apps/pad/drafting.wasm`. The module asks others through two imports,
//! `modules.ask` and `modules.take`: the page passes a question about regions to `ludwig-analysis-web`, and one
//! for the sections of the book to `ludwig-solid-web`.

#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::too_many_lines))]

use std::cell::RefCell;

use ludwig_sketchbook::pad::Config;
use ludwig_sketchbook::tool::catalogue::Catalogue;
use ludwig_sketchbook::wire::{Bridge, RawInput};

thread_local! {
    static PAD: RefCell<Option<Bridge>> = const { RefCell::new(None) };
}

/// The session's tools: the sketchbook's, with the drafting tools on top.
fn catalogue() -> Catalogue {
    Catalogue::with(&ludwig_drafting::ENTRIES)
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
    #[cfg(target_arch = "wasm32")]
    let bridge = {
        ludwig_drafting::analysis(|question| modules::ask(modules::ANALYSIS, question));
        bridge.cut_by(|book| modules::ask(modules::SOLID, book))
    };
    PAD.with(|p| *p.borrow_mut() = Some(bridge));
    Bridge::all()
}

/// Questions to the page's other modules, sent as bytes.
#[cfg(target_arch = "wasm32")]
#[allow(unsafe_code)]
mod modules {
    /// Which module is asked, by the number the page knows it by (`apps/pad/wasm.js`, `Modules`).
    pub(crate) const ANALYSIS: u32 = 0;
    pub(crate) const SOLID: u32 = 1;

    #[link(wasm_import_module = "modules")]
    unsafe extern "C" {
        /// Hands the module `of` `len` bytes at `question`; returns its answer's length, or -1 until it has loaded.
        #[link_name = "ask"]
        fn page_ask(of: u32, question: *const u8, len: u32) -> i32;
        /// Copies the answer just measured to `answer`.
        #[link_name = "take"]
        fn page_take(answer: *mut u8);
    }

    /// The module's answer; `None` until it has loaded.
    pub(crate) fn ask(of: u32, question: &[u8]) -> Option<Vec<u8>> {
        // SAFETY: the page reads `len` bytes at `question` during the call and keeps no pointer to them.
        let n = unsafe { page_ask(of, question.as_ptr(), question.len() as u32) };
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
    toward_deg: f64,
) -> u32 {
    with(|b| {
        b.input(RawInput {
            phase,
            pointer,
            id,
            button,
            x,
            y,
            pressure,
            tilt_deg,
            toward_deg,
            t_ms,
            mods,
            clicks,
            resting,
        })
    })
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

/// What the time is, for the command or call that comes next.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_now(t_ms: f64) -> u32 {
    with(|b| b.now(t_ms))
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
pub extern "C" fn pad_values() -> u32 {
    with(Bridge::values)
}

/// Takes a saved file apart (`Bridge::apart`).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_apart(len: u32) -> u32 {
    with(|b| b.apart(len as usize))
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_book() -> u32 {
    with(Bridge::book)
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_saved(whole: u32) -> u32 {
    with(|b| b.saved(whole != 0))
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_view() -> u32 {
    with(Bridge::view)
}

/// A row's batch, dry (`Bridge::call`): Ludwig's module only, as the pad's own rows take no call.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_call(len: u32) -> u32 {
    with(|b| b.call(len as usize))
}

/// The book's parts, or what changed of them since the book with the sign in the buffer's first `len` bytes (`Bridge::parts_since`).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_parts_since(len: u32) -> u32 {
    with(|b| b.parts_since(len as usize))
}

/// Writes the sign of the book that the solids are made from (`Bridge::made_from`).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_made_from() -> u32 {
    with(|b| b.made_from())
}

/// Writes what the tool in hand shows in the model, for the 3D view (`Bridge::space`).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_space() -> u32 {
    with(|b| b.space())
}

/// Whether a click at this point of a 3D view would pick a line (`Bridge::meets`).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_meets(n: u32) -> u32 {
    with(|b| u32::from(b.meets(n as usize)))
}

/// What a click there would select or hold (`Bridge::takes_at`).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_takes_at(x: f64, y: f64) -> i32 {
    with(|b| b.takes_at(x, y).cast_unsigned()).cast_signed()
}

/// Writes the drawn figures' lines for the 3D view (`Bridge::figures`).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_figures(all: u32) -> u32 {
    with(|b| b.figures(all != 0))
}

/// Writes the boxes of those lines, for a 3D view that shows everything (`Bridge::reach`).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_reach(all: u32) -> u32 {
    with(|b| b.reach(all != 0))
}

/// Writes where a section cuts the solids, for the 3D view (`Bridge::section`).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_section(n: u32) -> u32 {
    with(|b| b.section(n as usize))
}

/// Writes what the chosen things have in common (`Bridge::chosen`).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_chosen(seen: u32, alone: u32) -> u32 {
    with(|b| b.chosen(seen != 0, alone != 0))
}

/// Writes the building's grid as its window lists it (`Bridge::grid`).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_grid(which: u32) -> u32 {
    with(|b| b.grid(which as usize))
}

/// Writes the lines of the grid that a drawing shows (`Bridge::grid_ends`): the one in hand, or that of the `pane`th pane from 1.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_grid_ends(pane: u32) -> u32 {
    with(|b| b.grid_ends(pane.checked_sub(1)))
}

/// The same as they lie on the ground, for a view in 3D (`Bridge::ground_ends`).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_ground_ends() -> u32 {
    with(|b| b.ground_ends())
}

/// Writes the heights of a paper's relief (`Bridge::relief`).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_relief(code: u32) -> u32 {
    with(|b| b.relief(code))
}

/// How much lies on each layer (`Bridge::on_layers`), as JSON in the buffer.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_on_layers() -> u32 {
    with(|b| b.on_layers())
}

/// Brings up the next view behind the solids, of those in sight or of `all` (`Bridge::follow`).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_follow(all: u32) -> u32 {
    with(|b| b.follow(all != 0))
}

/// Commits the proposal (`Bridge::commit`).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_commit(len: u32) -> u32 {
    with(|b| b.commit(len as usize))
}

/// Takes a script to play (`Bridge::script`).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_script(len: u32) -> u32 {
    with(|b| b.script(len as usize))
}

/// Plays its next step (`Bridge::play`).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_play() -> u32 {
    with(Bridge::play)
}

/// Answers a program beside the hand (`Bridge::answer`).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_answer(len: u32) -> u32 {
    with(|b| b.answer(len as usize))
}

/// 1 where a drawing that came in sight in `pane_show` or `pad_section` is still behind the solids: `pad_follow` goes on with it.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pad_more() -> u32 {
    with(|b| u32::from(b.pad().has_more()))
}

/// Has another 2D view of the window show a sheet (`Bridge::pane_show`), its id in the first `len` bytes of the buffer.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pane_show(i: u32, len: u32, width: f64, height: f64) -> u32 {
    with(|b| b.pane_show(i, len as usize, width, height))
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pane_scene(i: u32) -> u32 {
    with(|b| b.pane_scene(i))
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pane_frame(i: u32, x0: f64, y0: f64, x1: f64, y1: f64) {
    with(|b| {
        b.pane_frame(i, x0, y0, x1, y1);
        0
    });
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pane_view(i: u32) -> u32 {
    with(|b| b.pane_view(i))
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pane_wheel(i: u32, x: f64, y: f64, dx: f64, dy: f64, mods: u32) {
    with(|b| {
        b.pane_wheel(i, x, y, dx, dy, mods);
        0
    });
}

/// Goes a way of Zoom in every 2D view (`Bridge::zoom_each`), its id in the first `len` bytes of the buffer; returns effect bits.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn zoom_each(len: u32) -> u32 {
    with(|b| b.zoom_each(len as usize))
}

/// Works on what the view shows (`Bridge::pane_work`); returns effect bits.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn pane_work(i: u32) -> u32 {
    with(|b| b.pane_work(i))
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
