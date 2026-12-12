//! Ludwig in the browser, for the public test site only: the preview's routes over one engine session on the
//! pure-Rust test kernel, behind plain exported functions (DECISIONS "Ludwig on the test site runs on the test
//! kernel"). The test kernel never ships; this module is how a tablet reaches Ludwig before the shipped kernel runs
//! in a browser.
//!
//! The client writes a request into the exchange buffer as `METHOD /path?query`, a newline, then the JSON body; it
//! reads the reply's JSON from the buffer, and the status is the call's result. It asks for the buffer's address
//! with [`io_ptr`] after each call, since the buffer may move when it grows.
//!
//! Build: `tools/web.sh` (`cargo build -p ludwig-preview-web --target wasm32-unknown-unknown --profile wasm`).

use std::cell::RefCell;

use ludwig_engine::persist;
use ludwig_engine::session::Session;
use ludwig_preview::api::{self, Files, Reply, Request};

/// One session and the buffer the client exchanges with it.
#[derive(Default)]
pub struct Host {
    session: Option<Session>,
    io: Vec<u8>,
}

impl Host {
    /// Opens the document in `text` (`ludwig.document/1`), or the frame detail when `text` is empty.
    pub fn open(&mut self, text: &[u8]) -> Reply {
        let doc = if text.is_empty() {
            Ok(persist::frame_detail())
        } else {
            std::str::from_utf8(text)
                .map_err(|e| Reply::error(400, "bad_request", &e.to_string()))
                .and_then(|t| persist::from_json(t).map_err(|e| Reply::error(422, e.code, &e.detail)))
        };
        let kernel = ludwig_geometry_truck::open().map_err(|e| Reply::error(500, "kernel", &e.to_string()));
        match doc.and_then(|d| kernel.map(|k| (d, k))) {
            Ok((doc, kernel)) => match Session::open(doc, kernel) {
                Ok(session) => {
                    let state = api::state(&session);
                    self.session = Some(session);
                    Reply::json(200, &state)
                }
                Err(e) => Reply::error(422, e.code, &e.detail),
            },
            Err(reply) => reply,
        }
    }

    /// Answers one framed request: `METHOD /path?query`, a newline, the body.
    pub fn request(&mut self, framed: &[u8]) -> Reply {
        let Some(session) = self.session.as_mut() else {
            return Reply::error(409, "not_open", "no document is open");
        };
        match parse(framed) {
            Some(req) => api::route(session, Files::default(), &req),
            None => Reply::error(400, "bad_request", "expected METHOD /path?query, a newline, then the body"),
        }
    }

    /// Puts the reply in the buffer and returns its status.
    fn answer(&mut self, reply: Reply) -> u32 {
        self.io = reply.body;
        u32::from(reply.status)
    }
}

/// Reads a framed request; the body may be empty.
pub fn parse(framed: &[u8]) -> Option<Request> {
    let end = framed.iter().position(|&b| b == b'\n').unwrap_or(framed.len());
    let line = std::str::from_utf8(&framed[..end]).ok()?;
    let (method, target) = line.split_once(' ')?;
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    if !path.starts_with('/') {
        return None;
    }
    let body = framed.get(end + 1..).unwrap_or_default().to_vec();
    Some(Request { method: method.into(), path: path.into(), query: query.into(), body, ..Request::default() })
}

thread_local! {
    static HOST: RefCell<Host> = RefCell::new(Host::default());
}

/// Runs `f` on the host with the first `len` bytes of the buffer.
fn with_input(len: u32, f: impl FnOnce(&mut Host, Vec<u8>) -> Reply) -> u32 {
    HOST.with(|h| {
        let mut host = h.borrow_mut();
        let mut input = std::mem::take(&mut host.io);
        input.truncate(len as usize);
        let reply = f(&mut host, input);
        host.answer(reply)
    })
}

/// The exchange buffer's address in linear memory.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn io_ptr() -> u32 {
    HOST.with(|h| h.borrow().io.as_ptr() as usize as u32)
}

/// The length of the reply in the buffer.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn io_len() -> u32 {
    HOST.with(|h| h.borrow().io.len() as u32)
}

/// Sizes the buffer to `n` bytes for the client to write into; returns its address.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn io_reserve(n: u32) -> u32 {
    HOST.with(|h| {
        let io = &mut h.borrow_mut().io;
        io.clear();
        io.resize(n as usize, 0);
        io.as_ptr() as usize as u32
    })
}

/// Opens the document in the first `len` bytes of the buffer (none: the frame detail); returns the status, with the
/// state or the error in the buffer.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn ludwig_open(len: u32) -> u32 {
    with_input(len, |host, text| host.open(&text))
}

/// Answers the framed request in the first `len` bytes of the buffer; returns the status, with the reply in the
/// buffer.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn ludwig_request(len: u32) -> u32 {
    with_input(len, |host, framed| host.request(&framed))
}
