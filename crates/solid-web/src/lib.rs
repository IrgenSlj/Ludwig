//! The 3D module of Ludwig's page (L5): the parts of the open book as solids on Ludwig's own kernel, and the
//! view they are seen and picked in, behind plain exported functions.
//!
//! The page loads it when 3D is first opened, or when a book has a section to cut, and hands it the parts of the book after
//! each change. It never changes a book: an edit goes to the pad's session, and this follows. The page writes into the exchange buffer ([`io_reserve`])
//! and reads each answer from [`io_ptr`]; [`Host`] has the rules, and this file only the export attributes.
//!
//! Build: `cargo build -p ludwig-solid-web --target wasm32-unknown-unknown --profile wasm`.

#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::too_many_lines))]

mod ahead;
mod camera;
mod host;
mod walk;

pub use host::{Host, Move, Through};
use ludwig_book::json::from_str;
use ludwig_book::model::PlaceId;
use std::cell::RefCell;

/// Set in a returned length when the answer is a refusal.
pub const REFUSED: u32 = 1 << 31;

thread_local! {
    static HOST: RefCell<Host> = RefCell::default();
    static IO: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Leaves an answer in the buffer; its length.
fn put(answer: impl Into<Vec<u8>>) -> u32 {
    IO.with(|io| {
        *io.borrow_mut() = answer.into();
        io.borrow().len() as u32
    })
}

/// The exchange buffer's address in linear memory; it moves when the buffer grows.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn io_ptr() -> u32 {
    IO.with(|io| io.borrow().as_ptr() as usize as u32)
}

/// Sizes the buffer to `n` bytes for the page to write into; returns its address.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn io_reserve(n: u32) -> u32 {
    IO.with(|io| {
        let mut io = io.borrow_mut();
        io.resize(n as usize, 0);
        io.as_ptr() as usize as u32
    })
}

/// Follows the book in the buffer's first `n` bytes ([`Host::follow`]); the length of the parts' JSON, or
/// [`REFUSED`] plus the length of the reason.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_follow(n: u32) -> u32 {
    let mut book = IO.with(|io| std::mem::take(&mut *io.borrow_mut()));
    book.truncate(n as usize);
    match HOST.with(|h| h.borrow_mut().follow(&book)) {
        Ok(parts) => put(parts),
        Err(why) => REFUSED | put(why),
    }
}

/// How often it read another book ([`Host::reads`]).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_reads() -> u32 {
    HOST.with(|h| h.borrow().reads())
}

/// Cuts the sections of the book in the buffer's first `n` bytes ([`Host::cut`]); the length of the cuts' JSON, or
/// [`REFUSED`] plus the length of the reason. With none it is that of the sign of the book it has ([`Host::has`]).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_cut(n: u32) -> u32 {
    let mut book = IO.with(|io| std::mem::take(&mut *io.borrow_mut()));
    book.truncate(n as usize);
    if n == 0 {
        return put(HOST.with(|h| h.borrow().has().bytes().to_vec()));
    }
    HOST.with(|h| match h.borrow_mut().cut(&book) {
        Ok(cuts) => put(cuts),
        Err(why) => REFUSED | put(why),
    })
}

/// Takes the book in the buffer's first `n` bytes, to make its solids with [`solid_grow`]; 0 where it is none.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_begin(n: u32) -> u32 {
    let mut book = IO.with(|io| std::mem::take(&mut *io.borrow_mut()));
    book.truncate(n as usize);
    HOST.with(|h| h.borrow_mut().begin(&book)).is_ok().into()
}

/// Makes `many` of them from number `from` on ([`Host::grow`]); 0 once all are made.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_grow(from: u32, many: u32) -> u32 {
    HOST.with(|h| h.borrow_mut().grow(from as usize, many as usize)).into()
}

/// The solids as a STEP file ([`Host::step`]). The buffer's first `n` bytes are the time as 19 letters, then the book. The length
/// of the answer's JSON, or [`REFUSED`] plus the length of the reason.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_step(n: u32) -> u32 {
    let mut book = IO.with(|io| std::mem::take(&mut *io.borrow_mut()));
    book.truncate(n as usize);
    let (when, book) = book.split_at(19.min(book.len()));
    let when = std::str::from_utf8(when).unwrap_or_default();
    match HOST.with(|h| h.borrow_mut().step(when, book)) {
        Ok(file) => put(file),
        Err(why) => REFUSED | put(why),
    }
}

/// The mesh of the part at `i` ([`Host::mesh`]); its length, 0 for a part with no solid.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_mesh(i: u32) -> u32 {
    put(HOST.with(|h| h.borrow().mesh(i as usize)))
}

/// The view every later call moves, reads and picks in ([`Host::look`]).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_look(i: u32) {
    HOST.with(|h| h.borrow_mut().look(i as usize));
}

/// Dresses the solids in the view as the JSON in the buffer's first `n` bytes says, or for none only asks ([`Host::dress`]); the
/// length of what they wear as JSON, or [`REFUSED`] plus the length of the reason.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_dress(n: u32) -> u32 {
    let mut dress = IO.with(|io| std::mem::take(&mut *io.borrow_mut()));
    dress.truncate(n as usize);
    let said = std::str::from_utf8(&dress).unwrap_or("not text");
    match (!said.is_empty()).then(|| from_str(said)).transpose().map_err(|e| e.to_string()) {
        Ok(dress) => put(HOST.with(|h| h.borrow_mut().dress(dress))),
        Err(why) => REFUSED | put(why),
    }
}

/// Has the view look through the camera that the JSON in the buffer's first `n` bytes says, or for none only asks ([`Host::camera`]);
/// the length of the one it has as JSON, or [`REFUSED`] plus the length of the reason.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_camera(n: u32) -> u32 {
    let mut said = IO.with(|io| std::mem::take(&mut *io.borrow_mut()));
    said.truncate(n as usize);
    let said = std::str::from_utf8(&said).unwrap_or("not text");
    let to = (!said.is_empty()).then(|| from_str(said)).transpose().map_err(|e| e.to_string());
    match to.and_then(|to| HOST.with(|h| h.borrow_mut().camera(to))) {
        Ok(has) => put(has),
        Err(why) => REFUSED | put(why),
    }
}

/// Moves the view.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_view(kind: u32, a: f64, b: f64, c: f64) {
    if let Some(by) = Move::of(kind, a, b, c) {
        HOST.with(|h| h.borrow_mut().turn(by));
    }
}

/// Leaves what view `i` is painted with as it stands now ([`Host::looks_of`]); its length.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_looks(i: u32) -> u32 {
    put(HOST.with(|h| h.borrow_mut().looks_of(i as usize)))
}

/// The lines the view paints beside the solids, by their boxes in the buffer's first `n` bytes ([`Host::lines`]).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_lines(n: u32) {
    let mut boxes = IO.with(|io| std::mem::take(&mut *io.borrow_mut()));
    boxes.truncate(n as usize);
    HOST.with(|h| h.borrow_mut().lines(&boxes));
}

/// Names what the next move is about ([`Host::name`]), as the JSON in the buffer's first `n` bytes says, and leaves how many solids it
/// is; its length, or [`REFUSED`] plus the length of the reason.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_name(n: u32) -> u32 {
    let mut said = IO.with(|io| std::mem::take(&mut *io.borrow_mut()));
    said.truncate(n as usize);
    match from_str(std::str::from_utf8(&said).unwrap_or("not text")).map_err(|e| e.to_string()) {
        Ok(to) => put(HOST.with(|h| h.borrow_mut().name(&to)).to_string()),
        Err(why) => REFUSED | put(why),
    }
}

/// What there is to say of the walk at `i` in the list of kept views ([`Host::walk`]); its length.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_walk(i: u32) -> u32 {
    put(HOST.with(|h| h.borrow().walk(i as usize)))
}

/// Where the view stands ([`Host::stand`]); its length.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_stand() -> u32 {
    put(HOST.with(|h| h.borrow().stand()))
}

/// What is seen from `many` of `of` spots of the sky ([`Host::sky`]), each `step` farther than the one before, from `from` such steps on and round
/// again; its length.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_sky(from: u32, many: u32, step: u32, of: u32) -> u32 {
    let of = of.max(1);
    let spots =
        (from..from.saturating_add(many.min(of))).map(|k| (u64::from(k) * u64::from(step) % u64::from(of)) as u32);
    put(HOST.with(|h| h.borrow().sky(spots, of)))
}

/// The ways to all `of` spots of the sky ([`Host::ways`]); their length.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_ways(of: u32) -> u32 {
    put(Host::ways(of))
}

/// The solids on the ground from straight above, for their shade from the sky ([`Host::over`]); its length.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_over() -> u32 {
    put(HOST.with(|h| h.borrow().over()))
}

/// All solids from straight above and what each of so many spots of the sky sees of them ([`Host::skies`]); its length.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_skies(many: u32) -> u32 {
    put(HOST.with(|h| h.borrow().skies(many)))
}

/// Where the view looks from, for a sheet to lie over it ([`Host::frame`]); its length.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_frame() -> u32 {
    put(HOST.with(|h| h.borrow().frame()))
}

/// Looks from where a sheet over the model does, or straight at a drawing of it, as the JSON in the buffer's first `n` bytes says ([`Host::through`]), and leaves what
/// to paint with ([`Host::looks`]); its length, or [`REFUSED`] plus the length of the reason.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_through(n: u32) -> u32 {
    let mut said = IO.with(|io| std::mem::take(&mut *io.borrow_mut()));
    said.truncate(n as usize);
    match from_str(std::str::from_utf8(&said).unwrap_or("not text")).map_err(|e| e.to_string()) {
        Ok(by) => HOST.with(|h| {
            let mut host = h.borrow_mut();
            if host.through(by) { put(host.looks()) } else { REFUSED | put("no view of 3D looks so".to_owned()) }
        }),
        Err(why) => REFUSED | put(why),
    }
}

/// Has the section whose id is the buffer's first `n` bytes cut the view open, and with `before` not 0 has the view look straight at it
/// ([`Host::section`]); leaves what to paint with ([`Host::looks`]). Its length, or 0 where there is no such section.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_section(n: u32, before: u32) -> u32 {
    let mut said = IO.with(|io| std::mem::take(&mut *io.borrow_mut()));
    said.truncate(n as usize);
    let id = std::str::from_utf8(&said).unwrap_or_default();
    HOST.with(|h| {
        let mut host = h.borrow_mut();
        if host.section(id, before != 0) { put(host.looks()) } else { 0 }
    })
}

/// The solid that a click at a point of the screen takes, a line of it no farther than `px` ([`Host::pick`]); its length, 0 for none.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_pick(x: f64, y: f64, px: f64) -> u32 {
    put(HOST.with(|h| h.borrow().pick(x, y, px)))
}

/// A face plane or the ends of a straight edge, in world coordinates.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_reference(x: f64, y: f64, px: f64, kind: u32) -> u32 {
    put(HOST.with(|h| h.borrow_mut().reference(x, y, px, kind)))
}

/// The solids in a window from corner to corner of it, px of the view ([`Host::within`]); its length.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_within(x0: f64, y0: f64, x1: f64, y1: f64) -> u32 {
    put(HOST.with(|h| h.borrow().within([x0, y0], [x1, y1])))
}

/// The line of sight under a point of the screen, and the place on a solid within `px` of it, but none of the kinds left `out`
/// ([`Host::sight_but`]); its length.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_sight(x: f64, y: f64, px: f64, out: u32) -> u32 {
    put(HOST.with(|h| h.borrow().sight_but(x, y, px, out)))
}

/// The corners of the part at `i` of the report at one of its places ([`Host::corners`]); their length.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_corners(i: u32, place: u32) -> u32 {
    put(HOST.with(|h| h.borrow().corners(i as usize, PlaceId(place))))
}

/// What the part at `i` of the report clashes with at one of its places, and the nearest of the others ([`Host::beside`]);
/// its length.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn solid_beside(i: u32, place: u32) -> u32 {
    put(HOST.with(|h| h.borrow_mut().beside(i as usize, PlaceId(place))))
}
