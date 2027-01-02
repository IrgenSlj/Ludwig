//! `ludwig draft open BOOK`: the drawing open in a window on this computer, and an agent beside the hand
//! (docs/AGENT.md "The hosts"). The page holds the drawing and makes every change; this program gives it the file,
//! writes the file back, and passes an agent's calls (MCP over HTTP POST) to it.

use super::agent::chat::Chat;
use super::disk;
use super::fail::{Done, Fail};
use super::relay::{PATIENCE, Relay, taken};
use super::show;
use ludwig_agent::page::PageDocument;
use ludwig_book::file::{self, File};
use ludwig_local::kept::{Address, Kept, settings};
use ludwig_local::saved_file::{OpenedFile, SaveError};
use ludwig_local::{Call, Reply, Rules, Watch, new_token, serve_local};
use ludwig_mcp::http::{Answer, Http, Post};
use ludwig_mcp::{Approval, MAX_LINE};
use std::collections::BTreeMap;
use std::io::{ErrorKind, IsTerminal};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

/// The largest book taken from the page, pictures included.
const MAX_BOOK: u64 = 256 << 20;
/// Where the page's chat looks for a model on this computer, unless `--models` says.
const MODELS: &str = "http://localhost:11434/v1";

struct Options<'a> {
    book: &'a str,
    /// The one asked for; else the one the drawing keeps.
    port: Option<u16>,
    new_token: bool,
    approval: Approval,
    /// An agent draws a step in one call.
    one: bool,
    page: &'a str,
    /// The model server the page's chat talks to.
    models: &'a str,
    /// End when standard input closes, which it does when the program that started this one is gone, killed or not.
    with_caller: bool,
    /// Show the window in the person's browser: the one that has the drawing already, if one does.
    show: bool,
    /// End once no window has had the drawing for so long.
    idle: Option<Duration>,
}

fn options(args: &[String]) -> Done<Options<'_>> {
    let usage = || Fail::usage("open");
    let (book, mut rest) = args.split_first().ok_or_else(usage)?;
    let approval = Approval::Window;
    let mut options = Options {
        book,
        port: None,
        new_token: false,
        approval,
        one: true,
        page: "apps/pad",
        models: MODELS,
        with_caller: false,
        show: false,
        idle: None,
    };
    loop {
        if rest.first().is_some_and(|flag| flag == "--new-token") {
            options.new_token = true;
            rest = &rest[1..];
            continue;
        }
        if rest.first().is_some_and(|flag| flag == "--show") {
            options.show = true;
            rest = &rest[1..];
            continue;
        }
        let [flag, value, after @ ..] = rest else { break };
        match flag.as_str() {
            "--port" => {
                options.port =
                    Some(value.parse().map_err(|_| Fail::wrong(format!("--port needs 0..=65535, got {value:?}")))?);
            }
            "--approve" => options.approval = super::mcp::approval(value)?,
            "--steps" => options.one = super::mcp::one(value)?,
            "--page" => options.page = value,
            "--models" => options.models = value,
            "--idle" => {
                let seconds = value.parse::<u32>().ok().filter(|n| *n > 0);
                let seconds =
                    seconds.ok_or_else(|| Fail::wrong(format!("--idle needs whole seconds, got {value:?}")))?;
                options.idle = Some(Duration::from_secs(seconds.into()));
            }
            "--until" if value == "stdin-closes" => options.with_caller = true,
            _ => return Err(usage()),
        }
        rest = after;
    }
    if rest.is_empty() { Ok(options) } else { Err(usage()) }
}

pub fn run(args: &[String]) -> Done {
    let options = options(args)?;
    let chat = Chat::new(options.models).map_err(Fail::wrong)?;
    let path = Path::new(options.book);
    let files = page(Path::new(options.page)).map_err(Fail::file)?;
    let (file, packed) = opened(path).map_err(Fail::file)?;
    let place = settings().and_then(|folder| Kept::of(&folder, path).ok());
    let kept = place.as_ref().and_then(|place| {
        place.read().unwrap_or_else(|why| {
            eprintln!("a new address is made, as the one kept in {:?} is not used: {why}", place.file());
            None
        })
    });
    let token = kept.as_ref().filter(|_| !options.new_token).map_or_else(new_token, |k| k.token.clone());
    let before = kept.as_ref().filter(|_| options.show && options.port.is_none() && !options.new_token);
    if let Some(open) = before.filter(|k| show::has(k.port, &k.token)) {
        return show::browser(&link(open.port, &open.token)).map_err(Fail::file);
    }
    // Its old port may have gone to another program: a window that is shown needs no address the person knows.
    let lost = before.is_some_and(|k| !show::free(k.port));
    let wanted = options.port.or(kept.as_ref().map(|k| k.port).filter(|_| !lost)).unwrap_or(0);
    let rules = Rules { token: &token, open: |path| !path.starts_with("/page/") && path != "/mcp", body: MAX_BOOK };
    // A kept token is told to the person at a terminal or to the program that asked for it, never to a log.
    let told = options.with_caller || std::io::stderr().is_terminal();
    let ready = |port| {
        let address = Address { port, token: token.clone() };
        let saved = kept.as_ref() == Some(&address) || place.as_ref().is_some_and(|p| p.write(&address).is_ok());
        if !saved {
            eprintln!("this address lasts until the program ends: it could not be kept in your settings");
        }
        match place.as_ref().filter(|_| saved && !told) {
            Some(place) => {
                eprintln!(
                    "drawing: http://127.0.0.1:{port}/?program=ludwig; this alone opens an empty one, `ludwig draft open BOOK --show` opens it with its token"
                );
                eprintln!(
                    "agents: http://127.0.0.1:{port}/mcp; the token is not written to a log, it is in {:?}",
                    place.file()
                );
            }
            None => {
                eprintln!("drawing: {}", link(port, &token));
                eprintln!("agents: http://127.0.0.1:{port}/mcp with the header Authorization: Bearer {token}");
            }
        }
        if options.show {
            // Beside the answers: a browser takes seconds to start, and the same drawing opened again meanwhile asks who is here.
            let link = link(port, &token);
            std::thread::spawn(move || show::browser(&link).unwrap_or_else(|why| eprintln!("{why}")));
        }
    };
    if options.with_caller {
        std::thread::spawn(|| {
            let _ = std::io::copy(&mut std::io::stdin().lock(), &mut std::io::sink());
            // As Ctrl-C ends it: a save lands whole or not at all.
            std::process::exit(0);
        });
    }
    let relay = Relay::new(PATIENCE);
    let (calls, asked) = channel();
    let (texts, written) = channel();
    let mut host = Host {
        path,
        file,
        packed,
        files,
        relay: &relay,
        calls,
        chat: &chat,
        texts,
        line: None,
        coming: None,
        seen: Instant::now(),
    };
    std::thread::scope(|s| {
        s.spawn(|| agent(&relay, options.approval, options.one, asked));
        s.spawn(|| chat.serve(&relay, written));
        let served = serve_local(wanted, rules, ready, |call, _| match call {
            Some(call) => host.take(call),
            None => {
                relay.tidy();
                host.tidy();
                if options.idle.is_some_and(|idle| host.alone() >= idle) {
                    // Every save is made on this thread, so none is cut short.
                    std::process::exit(0);
                }
            }
        });
        drop(host);
        served.map_err(|e| Fail::file(match e.kind() {
            ErrorKind::AddrInUse => format!(
                "draft open: port {wanted} is taken. This drawing may be open already: close that one, or give this one another port with --port"
            ),
            _ => format!("draft open: {e}"),
        }))
    })
}

/// Where the window is, with the token that opens it.
fn link(port: u16, token: &str) -> String {
    format!("http://127.0.0.1:{port}/?program=ludwig#{token}")
}

/// The file at `path`, whose book reads, and whether it is a packed one.
fn opened(path: &Path) -> Result<(OpenedFile, bool), String> {
    let file = OpenedFile::open(path).map_err(|e| format!("opening {path:?}: {e}"))?;
    let bytes = file.bytes().ok_or_else(|| super::book::missing(path))?;
    let packed = disk::whole(bytes).map_err(|why| format!("{path:?}: {why}"))?.0.packed;
    Ok((file, packed))
}

/// The page's files, by the path each is asked for.
fn page(folder: &Path) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let failed = |e| format!("reading the page in {folder:?}: {e}");
    let mut files = BTreeMap::new();
    for entry in std::fs::read_dir(folder).map_err(failed)? {
        let path = entry.map_err(failed)?.path();
        if let Some(name) = path.file_name().and_then(|n| n.to_str()).filter(|n| media(n).is_some()) {
            files.insert(format!("/{name}"), std::fs::read(&path).map_err(failed)?);
        }
    }
    for needed in ["/index.html", "/drafting.wasm", "/analysis.wasm", "/paint.wasm", "/files.wasm", "/solid.wasm"] {
        if !files.contains_key(needed) {
            return Err(format!(
                "{folder:?} has no {}: build the page with tools/pad.sh, or name it with --page",
                needed.strip_prefix('/').unwrap_or(needed)
            ));
        }
    }
    Ok(files)
}

/// The projects that come with the page: no other file of these kinds in the folder is given out.
const SHOWN: [&str; 2] = ["villa-vergon.mies", "villa-vergon.webp"];

fn media(name: &str) -> Option<&'static str> {
    if SHOWN.contains(&name) {
        return Some("application/octet-stream");
    }
    match name.rsplit_once('.')?.1 {
        "html" => Some("text/html; charset=utf-8"),
        "css" => Some("text/css; charset=utf-8"),
        "js" => Some("text/javascript; charset=utf-8"),
        "wasm" => Some("application/wasm"),
        _ => None,
    }
}

/// How long a window that asks for the drawing waits for the one that has it to save.
const LATE: Duration = Duration::from_secs(1);

/// Everything but the agent's calls, on the thread that takes the requests.
struct Host<'a> {
    path: &'a Path,
    file: OpenedFile,
    /// It came packed, so it is saved so, whatever the page sends.
    packed: bool,
    files: BTreeMap<String, Vec<u8>>,
    relay: &'a Relay,
    calls: Sender<Call>,
    chat: &'a Chat,
    texts: Sender<Call>,
    /// The line of the window that has the drawing, as it last asked.
    line: Option<Watch>,
    /// A window that waits for the drawing while the one that has it saves.
    coming: Option<(Call, Instant)>,
    /// When something was last asked, or a window last seen to be there.
    seen: Instant,
}

impl Host<'_> {
    fn take(&mut self, mut call: Call) {
        self.tidy();
        self.seen = Instant::now();
        let request = &mut call.request;
        let reply = match (request.method.as_str(), request.path.as_str()) {
            ("POST", "/page/next") => {
                let body = std::mem::take(&mut request.body);
                let line = call.watch();
                if self.relay.next(&body, Box::new(|reply| call.answer(reply))) {
                    self.line = line;
                    self.let_in();
                }
                return;
            }
            ("GET", "/page/models") => return self.chat.list(call),
            ("POST", "/page/chat" | "/page/choices") => return drop(self.texts.send(call)),
            ("POST", "/page/stop") => {
                self.chat.stop();
                Reply::json(200, &serde_json::json!({}))
            }
            ("GET", "/page/book") => return self.come(call),
            ("POST", "/page/book") => {
                let body = std::mem::take(&mut request.body);
                self.keep(&request.query, body)
            }
            ("POST", "/mcp") if request.body.len() > MAX_LINE => {
                Reply::error(413, "too_large", "the message is over 4 MiB")
            }
            ("POST", "/mcp") => {
                self.relay.call_came();
                return drop(self.calls.send(call));
            }
            (_, "/mcp") => Reply { headers: vec![("Allow", "POST".into())], ..Reply::error(405, "post_only", "") },
            ("GET", path) => match self.files.get_key_value(if path == "/" { "/index.html" } else { path }) {
                Some((name, bytes)) => {
                    let media = name.strip_prefix('/').and_then(media).expect("only files with one are read");
                    Reply { status: 200, headers: vec![("Content-Type", media.into())], body: bytes.clone() }
                }
                None => Reply::error(404, "not_found", path),
            },
            (_, path) => Reply::error(404, "not_found", path),
        };
        call.answer(reply);
    }

    /// A window asks for the drawing. The page writes the file a moment after a change, so the window that has it saves first.
    fn come(&mut self, call: Call) {
        self.let_in();
        let first = self.there() && window(&call.request.query).is_some_and(|page| self.relay.save_first(page));
        self.coming = Some((call, Instant::now()));
        if !first {
            self.let_in();
        }
    }

    /// Whether the window that has the drawing is heard.
    fn there(&self) -> bool {
        self.line.as_ref().is_some_and(|line| !line.gone())
    }

    /// For how long no window has been there and nothing was asked.
    fn alone(&mut self) -> Duration {
        if self.there() {
            self.seen = Instant::now();
        }
        self.seen.elapsed()
    }

    /// Gives the drawing to the window that waits for it: the other one has saved, or is not heard.
    fn let_in(&mut self) {
        if let Some((call, _)) = self.coming.take() {
            let reply = self.give(&call.request.query);
            call.answer(reply);
        }
    }

    fn tidy(&mut self) {
        if self.coming.as_ref().is_some_and(|(_, since)| since.elapsed() >= LATE) {
            self.let_in();
        }
    }

    /// Gives the file as it is now to a window, which has the drawing from then on.
    fn give(&mut self, query: &str) -> Reply {
        let Some(page) = window(query) else { return no_window() };
        match opened(self.path) {
            Ok(now) => (self.file, self.packed) = now,
            Err(why) => return Reply::error(500, "unreadable", &why),
        }
        if !self.relay.holds(page) {
            self.chat.stop();
        }
        self.relay.claim(page);
        let body = self.file.bytes().expect("checked when opened").to_vec();
        // What the page calls the files it hands out (PLAN 2.11).
        let name = self.path.file_stem().map(|stem| in_header(&stem.to_string_lossy())).unwrap_or_default();
        Reply { status: 200, headers: vec![("Content-Type", file::TYPE.into()), ("X-Ludwig-Name", name)], body }
    }

    /// Writes the window's book to the file, unless the file is no longer the one this window read or wrote.
    fn keep(&mut self, query: &str, book: Vec<u8>) -> Reply {
        let Some(page) = window(query) else { return no_window() };
        if !self.relay.holds(page) {
            return taken();
        }
        // Read whole first, so that nothing is written that would not open.
        let book =
            disk::whole(&book).and_then(|(file, _)| disk::encode(self.path, File { packed: self.packed, ..file }));
        let book = match book {
            Ok(book) => book,
            Err(why) => return Reply::error(422, "not_a_book", &why),
        };
        match self.file.save(book) {
            Ok(()) => Reply::json(200, &serde_json::json!({})),
            Err(SaveError::Changed) => Reply::error(409, "file_changed", "the file changed outside this window"),
            Err(SaveError::Io(e) | SaveError::Uncertain(e)) => Reply::error(500, "io", &e.to_string()),
        }
    }
}

/// A name as a header can carry it: what is no plain letter or digit goes as `%` and its byte, as in an address.
fn in_header(name: &str) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-_.".contains(&b);
    name.bytes().map(|b| if plain(b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

fn window(query: &str) -> Option<&str> {
    query.strip_prefix("page=").filter(|page| !page.is_empty())
}

fn no_window() -> Reply {
    Reply::error(400, "bad_request", "name the window with ?page=")
}

/// Answers an agent's calls one at a time, each through the page.
fn agent(relay: &Relay, approval: Approval, one: bool, calls: Receiver<Call>) {
    let doc = PageDocument::new(relay, super::book::pad());
    let mut doc = if approval == Approval::Window { doc.asking() } else { doc };
    let http = Http::new(&ludwig_drafting::ARGUMENTS, approval, new_token).beside_window();
    let mut http = if one { http.in_one() } else { http };
    for call in calls {
        relay.call_taken();
        let post = Post {
            version: call.header("MCP-Protocol-Version"),
            method: call.header("Mcp-Method"),
            name: call.header("Mcp-Name"),
            session: call.header("Mcp-Session-Id"),
            // Text that is no UTF-8 is no message: an empty one is refused as that.
            body: std::str::from_utf8(&call.request.body).unwrap_or(""),
        };
        let Answer { status, session, body } = http.post(&mut doc, &post);
        let mut headers = vec![("Content-Type", "application/json".to_owned())];
        if let Some(session) = session {
            doc.begin();
            headers.push(("Mcp-Session-Id", session));
        }
        call.answer(Reply { status, headers, body: body.unwrap_or_default().into_bytes() });
    }
}
