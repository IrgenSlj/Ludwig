//! The analysis module of Ludwig 2D's page: `ludwig_plane::region` and `offset::path` behind
//! plain exported functions, so the drafting module need not link the arrangement.
//!
//! The page loads it after first paint. When a drafting tool asks for a region or an offset, the page copies the question's bytes
//! into this module's exchange buffer ([`io_reserve`]), calls [`analysis_serve`] and copies the answer from
//! [`io_ptr`] back. This crate holds only the export attributes; every rule lives in `ludwig-plane`.
//!
//! Build: `cargo build -p ludwig-analysis-web --target wasm32-unknown-unknown --profile wasm`.

#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::too_many_lines))]

use ludwig_plane::{offset, shapes};
use std::cell::RefCell;

thread_local! {
    static IO: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static REGIONS: RefCell<ludwig_plane::region::Cache> = RefCell::default();
}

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

/// Answers the question in the buffer's first `n` bytes and leaves the answer there; returns its length, 0 for a
/// question from another build.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn analysis_serve(n: u32) -> u32 {
    IO.with(|io| {
        let mut io = io.borrow_mut();
        let answer = io.get(..n as usize).map_or_else(Vec::new, |question| {
            offset::serve(question)
                .or_else(|| shapes::serve(question))
                .unwrap_or_else(|| REGIONS.with(|regions| regions.borrow_mut().serve(question)))
        });
        *io = answer;
        io.len() as u32
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ludwig_math::tol::Tol;
    use ludwig_math::vec::Point2;
    use ludwig_plane::curve::{Curve, Seg};
    use ludwig_plane::region;

    #[test]
    fn a_question_in_the_buffer_gets_the_region_answer() {
        let corners = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0), (0.0, 0.0)];
        let square: Vec<Curve> = corners
            .windows(2)
            .map(|w| {
                Seg::new(Point2::new(w[0].0, w[0].1), Point2::new(w[1].0, w[1].1), Tol::RESOLUTION).unwrap().into()
            })
            .collect();
        let question = region::ask(&square, Point2::new(5.0, 5.0), Tol::RESOLUTION);
        io_reserve(question.len() as u32);
        IO.with(|io| io.borrow_mut().copy_from_slice(&question));
        let n = analysis_serve(question.len() as u32) as usize;
        assert_eq!(IO.with(|io| io.borrow()[..n].to_vec()), region::serve(&question));
        let found = region::answer(&IO.with(|io| io.borrow().clone()), Tol::RESOLUTION).unwrap().unwrap();
        assert!((found.moments.area - 100.0).abs() < 1e-12);
        assert_eq!(analysis_serve(question.len() as u32 + 1), 0, "past the buffer: no question");
    }
}
