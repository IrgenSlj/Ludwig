//! The files module of Ludwig's page: what the pad's own module need not carry to draw. It writes a sheet as an SVG, a
//! PDF or a DXF file from the book's text, reads a DXF file into a drawing to import, and takes Ludwig's own file apart and puts
//! it together, all as the command line does, behind plain exported functions.
//!
//! The page loads it after first paint, or when a file is first asked for. It writes the request into the exchange
//! buffer ([`io_reserve`]) and reads each answer from [`io_ptr`]; [`write`] and [`read`] have the rules, and this file only the export
//! attributes. It never changes a book.
//!
//! Build: `cargo build -p ludwig-files-web --target wasm32-unknown-unknown --profile wasm`.

#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::too_many_lines))]

pub mod file;
mod read;
mod write;

pub use read::read;
use std::cell::RefCell;
pub use write::{Written, write};

/// Set in a returned length when the answer is a refusal.
pub const REFUSED: u32 = 1 << 31;

thread_local! {
    static IO: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    /// What the last file left out.
    static TOLD: RefCell<String> = const { RefCell::new(String::new()) };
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

/// Writes the file asked for in the buffer's first `n` bytes ([`write`]); its length, or [`REFUSED`] plus the length of
/// the reason.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn files_write(n: u32) -> u32 {
    let mut request = IO.with(|io| std::mem::take(&mut *io.borrow_mut()));
    request.truncate(n as usize);
    told(String::from_utf8(request).map_err(|_| "the book is not UTF-8 text".into()).and_then(|r| write(&r)))
}

/// Leaves a file in the buffer, and what it left out where [`files_told`] finds it.
fn told(written: Result<Written, String>) -> u32 {
    match written {
        Ok(Written { bytes, told }) => {
            TOLD.with(|t| *t.borrow_mut() = told);
            put(bytes)
        }
        Err(why) => REFUSED | put(why),
    }
}

/// Answers what stands in the buffer's first `n` bytes with `answer`: its length, or [`REFUSED`] plus the length of the reason.
fn answered<T: Into<Vec<u8>>>(n: u32, answer: fn(&[u8]) -> Result<T, String>) -> u32 {
    let mut bytes = IO.with(|io| std::mem::take(&mut *io.borrow_mut()));
    bytes.truncate(n as usize);
    match answer(&bytes) {
        Ok(answer) => put(answer),
        Err(why) => REFUSED | put(why),
    }
}

/// Reads the DXF file asked for in the buffer ([`read`]) into the drawing that a call of `import_dxf` takes.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn files_read(n: u32) -> u32 {
    answered(n, read)
}

/// Takes the saved file in the buffer apart ([`file::open`]).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn files_open(n: u32) -> u32 {
    answered(n, file::open)
}

/// Makes the `.mies` file of what is in the buffer ([`file::save`]).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn files_save(n: u32) -> u32 {
    let mut message = IO.with(|io| std::mem::take(&mut *io.borrow_mut()));
    message.truncate(n as usize);
    told(file::save(&message))
}

/// What the last file left out, in words; its length, 0 for nothing.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn files_told() -> u32 {
    put(TOLD.with(|t| t.borrow().clone()))
}
