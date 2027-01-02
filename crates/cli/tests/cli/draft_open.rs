//! `ludwig draft open` as a program: a pad session here plays the page over real sockets, and an agent calls.

mod chat;

use ludwig_book::file::{self, Part};
use ludwig_book::model::Book;
use ludwig_sketchbook::pad::{Command as Act, Config, Pad, Stand};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

const BOOK: &str = include_str!("../../../book/tests/golden/book.json");

struct Program {
    child: Child,
    folder: PathBuf,
    address: String,
    token: String,
}

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if self.folder.is_absolute() {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }
}

type Job = Box<dyn FnOnce(&mut Pad) + Send>;

/// The page's pad, on a thread of its own as in a browser: the hand and the program's questions take turns.
struct Window {
    name: &'static str,
    jobs: Sender<Job>,
}

impl Window {
    fn with<T: Send + 'static>(&self, job: impl FnOnce(&mut Pad) -> T + Send + 'static) -> T {
        let (tell, told) = channel();
        self.jobs.send(Box::new(move |pad| tell.send(job(pad)).unwrap())).unwrap();
        told.recv().unwrap()
    }

    fn act(&self, act: Act) {
        self.with(|pad| pad.command(act).map(drop)).unwrap();
    }

    fn book(&self) -> Book {
        self.with(|pad| pad.book().clone())
    }
}

struct Got {
    status: u16,
    head: String,
    body: String,
}

impl Got {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|e| panic!("{e}: {}", self.body))
    }
}

impl Program {
    /// Opens a book from a folder of its own, with stand-ins for the page's files. Nobody is asked before a commit.
    fn open(name: &str, book: &str) -> Self {
        Self::start(Self::folder(name, book), &["--approve", "checked"])
    }

    fn folder(name: &str, book: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("ludwig-draft-open-{name}-{}", std::process::id()));
        // A process number comes round again, and a folder of a run that broke off may lie there.
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        for (file, text) in [
            ("index.html", "<p>page"),
            ("drafting.wasm", "w"),
            ("analysis.wasm", "w"),
            ("files.wasm", "w"),
            ("paint.wasm", "w"),
            ("solid.wasm", "w"),
            ("b.json", book),
        ] {
            std::fs::write(folder.join(file), text).unwrap();
        }
        folder
    }

    /// The command, with the test's folder as the person's home: no test reads or writes the settings of who runs it.
    fn command(folder: &Path, more: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ludwig"));
        command.args(["draft", "open"]).arg(folder.join("b.json")).arg("--page").arg(folder).args(more);
        command.env("HOME", folder).env_remove("XDG_CONFIG_HOME");
        command
    }

    fn start(folder: PathBuf, more: &[&str]) -> Self {
        let mut child = Self::command(&folder, more)
            // The pipe closes with this process, so a killed test run leaves no program behind.
            .args(["--until", "stdin-closes"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(child.stderr.take().unwrap()).lines();
        let first = lines.next().unwrap().unwrap();
        let link = first.strip_prefix("drawing: http://").unwrap_or_else(|| panic!("{first}"));
        let (address, token) = link.split_once("/?program=ludwig#").unwrap();
        let agents = format!("agents: http://{address}/mcp with the header Authorization: Bearer {token}");
        assert_eq!(lines.next().unwrap().unwrap(), agents);
        Self { folder, address: address.to_owned(), token: token.to_owned(), child }
    }

    /// Ends it and opens the drawing again.
    fn again(mut self, more: &[&str]) -> Self {
        let folder = std::mem::take(&mut self.folder);
        drop(self);
        Self::start(folder, more)
    }

    fn file(&self) -> String {
        std::fs::read_to_string(self.folder.join("b.json")).unwrap()
    }

    fn send(&self, method: &str, path: &str, headers: &str, body: &str) -> Got {
        let mut tcp = TcpStream::connect(&self.address).unwrap();
        tcp.set_read_timeout(Some(Duration::from_secs(40))).unwrap();
        let (host, length) = (&self.address, body.len());
        write!(tcp, "{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nContent-Length: {length}\r\n{headers}\r\n{body}")
            .unwrap();
        let mut reply = Vec::new();
        tcp.read_to_end(&mut reply).unwrap();
        // A file of Ludwig's own is no text.
        let reply = String::from_utf8_lossy(&reply);
        let (head, body) = reply.split_once("\r\n\r\n").unwrap();
        let status = head.split_ascii_whitespace().nth(1).unwrap().parse().unwrap();
        Got { status, head: head.to_ascii_lowercase(), body: body.to_owned() }
    }

    /// As the page sends it.
    fn page(&self, method: &str, path: &str, body: &str) -> Got {
        let origin = format!("Origin: http://{}\r\nX-Ludwig-Session: {}\r\n", self.address, self.token);
        self.send(method, path, &origin, body)
    }

    /// An agent's message, with the session it was given.
    fn agent(&self, session: Option<&str>, message: &Value) -> Got {
        let session = session.map(|s| format!("Mcp-Session-Id: {s}\r\n")).unwrap_or_default();
        self.send("POST", "/mcp", &format!("Authorization: Bearer {}\r\n{session}", self.token), &message.to_string())
    }

    fn begin(&self) -> String {
        let hello = json!({"jsonrpc": "2.0", "id": 0, "method": "initialize",
            "params": {"protocolVersion": "2025-11-25", "capabilities": {}}});
        let got = self.agent(None, &hello);
        assert_eq!(got.status, 200, "{}", got.body);
        let line = got.head.lines().find_map(|l| l.strip_prefix("mcp-session-id: ")).expect("a session");
        let ready = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        let taken = self.agent(Some(line), &ready);
        assert_eq!((taken.status, taken.body.as_str()), (202, ""));
        line.to_owned()
    }

    /// Calls a tool: its structured answer, or the refusal's code.
    fn call(&self, session: &str, name: &str, args: Value) -> Result<Value, String> {
        let message = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": name, "arguments": args}});
        let result = self.agent(Some(session), &message).json()["result"].take();
        if result["isError"] == true {
            let text: Value = serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap();
            return Err(text["code"].as_str().unwrap().to_owned());
        }
        Ok(result["structuredContent"].clone())
    }

    /// Draws a line: the new revision.
    fn line(&self, session: &str) -> Result<Value, String> {
        let at = self.call(session, "inspect", json!({"what": "items"}))?;
        let line = json!({"revision": at["revision"], "sheet": at["sheet"], "row": "line",
            "args": {"refs": [[0, 0], [30, 40]]}, "checks": [{"item": 0, "length": 50}]});
        Ok(self.call(session, "draw", line)?["revision"].clone())
    }

    /// The page's side, for as long as this window has the drawing.
    fn answer(&self, window: &Window) {
        self.answer_whom(window, "mcp");
    }

    /// The same with another tab of its AI window on.
    fn answer_whom(&self, window: &Window, who: &str) {
        let mut said = json!({"page": window.name, "who": who});
        loop {
            let got = self.page("POST", "/page/next", &said.to_string());
            said = json!({"page": window.name, "who": who});
            match got.status {
                200 => {
                    let next = got.json();
                    if next["save"] == true {
                        assert_eq!(self.save(window).0, 200, "it has the drawing until it has saved");
                        continue;
                    }
                    let question = next["question"].as_str().unwrap().to_owned();
                    let text = window.with(move |pad| pad.answer(&question).0);
                    (said["id"], said["answer"]) = (next["id"].clone(), json!(text));
                }
                204 => {}
                409 => return,
                status => panic!("{status}: {}", got.body),
            }
        }
    }

    /// Opens the drawing in a window, on its first sheet that takes ink.
    fn window(&self, name: &'static str, seed: u32) -> Window {
        let got = self.page("GET", &format!("/page/book?page={name}"), "");
        assert_eq!(got.status, 200, "{}", got.body);
        let (jobs, todo) = channel::<Job>();
        std::thread::spawn(move || {
            let catalogue = Catalogue::with(&ludwig_drafting::ENTRIES);
            let mut pad = Pad::new(Config { project: String::new(), seed, epoch_ms: 1.0e12, catalogue });
            pad.command(Act::Resize { width: 800.0, height: 600.0, from: None }).unwrap();
            pad.command(Act::Load { book: got.body }).unwrap();
            let ink = pad.book().sheets.iter().find(|s| !s.head.locked && !s.head.meta.deleted).unwrap().id();
            pad.command(Act::Select { sheet: ink.0 }).unwrap();
            todo.into_iter().for_each(|job| job(&mut pad));
        });
        Window { name, jobs }
    }

    fn save(&self, window: &Window) -> (u16, String) {
        let got = self.page("POST", &format!("/page/book?page={}", window.name), &window.book().to_json());
        (got.status, got.json()["error"]["code"].as_str().unwrap_or_default().to_owned())
    }
}

fn new_book() -> String {
    let catalogue = Catalogue::with(&ludwig_drafting::ENTRIES);
    Pad::new(Config { project: String::new(), seed: 3, epoch_ms: 1.0e12, catalogue }).book().to_json()
}

#[test]
fn the_program_ends_when_its_caller_is_gone() {
    let mut program = Program::open("alone", &new_book());
    assert!(program.child.try_wait().unwrap().is_none(), "it runs while the pipe is open");
    drop(program.child.stdin.take());
    let ended = (0..100).find_map(|_| {
        std::thread::sleep(Duration::from_millis(50));
        program.child.try_wait().unwrap()
    });
    assert!(ended.expect("it ended within five seconds").success());
}

#[test]
fn an_agent_draws_in_the_open_window_and_the_window_saves_the_file() {
    let program = Program::open("draws", &new_book());
    let window = program.window("a", 11);
    std::thread::scope(|s| {
        s.spawn(|| program.answer(&window));
        let agent = program.begin();
        let first = program.line(&agent).unwrap();
        assert_eq!(first, window.with(|pad| pad.revision()), "the window's own session made it");
        assert_eq!(program.file(), new_book(), "the window writes the file, not the agent");
        assert_eq!(program.save(&window).0, 200);
        assert_eq!(Book::from_json(&program.file()).unwrap(), window.book());

        window.act(Act::Undo);
        let seen = program.call(&agent, "inspect", json!({"what": "items"})).unwrap();
        assert_eq!(seen["record"]["since"]["removed"].as_array().unwrap().len(), 1, "the hand's undo is told");

        // Another agent: the first is told, and the second is not told what the first had read.
        let other = program.begin();
        let list = json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"});
        assert_eq!(program.agent(Some(&agent), &list).status, 404);
        window.act(Act::Redo);
        let seen = program.call(&other, "inspect", json!({"what": "items"})).unwrap();
        assert_eq!(seen["record"]["since"], Value::Null);

        // The drawing goes to a second window; the agent goes on there, with nothing carried over.
        let at = json!({"revision": seen["revision"], "sheet": seen["sheet"], "row": "line",
            "args": {"refs": [[0, 0], [30, 40]]}});
        assert_eq!(program.save(&window).0, 200);
        let second = program.window("b", 12);
        assert_eq!(program.save(&window), (409, "taken".into()));
        let shown = &program;
        s.spawn(move || shown.answer(&second));
        assert_eq!(program.call(&other, "draw", at), Err("wrong_session".into()));
        program.line(&other).unwrap();
        program.page("GET", "/page/book?page=end", ""); // lets the second window go
    });
}

/// The page writes the file a moment after a change. A window that opened within that moment lacked the last step, and the
/// first window was not let save it any more.
#[test]
fn a_window_that_opens_right_after_a_step_has_that_step() {
    for tab in ["mcp", "local"] {
        let program = Program::open(&format!("handed-{tab}"), &new_book());
        let first = program.window("a", 11);
        std::thread::scope(|s| {
            let one = s.spawn(|| program.answer_whom(&first, tab));
            first.with(|pad| {
                pad.command(Act::Run { id: "new_sheet".into(), key: None }).unwrap();
            });
            assert_eq!(program.file(), new_book(), "not saved yet");
            // The first window's request may still be on its way.
            std::thread::sleep(Duration::from_millis(300));
            let second = program.window("b", 12);
            assert!(second.book() == first.book(), "{tab}: the second window lacks the step");
            one.join().unwrap();
            assert_eq!(program.save(&first), (409, "taken".into()));
            assert_eq!(program.save(&second).0, 200);
        });
    }
}

/// A window that was closed, or that sleeps, keeps nobody waiting for long.
#[test]
fn a_window_that_does_not_save_holds_up_the_next_for_a_moment_only() {
    let program = Program::open("silent", &new_book());
    let _first = program.window("a", 11);
    let origin = format!("Origin: http://{}\r\nX-Ludwig-Session: {}\r\n", program.address, program.token);
    let ask = |page: &str| {
        let body = json!({ "page": page }).to_string();
        let mut tcp = TcpStream::connect(&program.address).unwrap();
        let (host, length) = (&program.address, body.len());
        write!(tcp, "POST /page/next HTTP/1.1\r\nHost: {host}\r\nContent-Length: {length}\r\n{origin}\r\n{body}")
            .unwrap();
        std::thread::sleep(Duration::from_millis(300));
        tcp
    };
    let asleep = ask("a");
    let start = std::time::Instant::now();
    let _second = program.window("b", 12);
    let waited = start.elapsed();
    assert!(waited > Duration::from_millis(900) && waited < Duration::from_secs(4), "it was asked first: {waited:?}");
    drop(asleep);
    drop(ask("b"));
    let start = std::time::Instant::now();
    program.window("c", 13);
    assert!(start.elapsed() < Duration::from_millis(500), "a closed window is not asked: {:?}", start.elapsed());
}

/// The window's views are there to set where nobody is asked before a commit, too.
#[test]
fn an_agent_is_served_the_views_of_the_window() {
    let program = Program::open("views", &new_book());
    let list = json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"});
    let listed = program.agent(Some(&program.begin()), &list).json();
    let tools = listed["result"]["tools"].as_array().unwrap();
    assert!(tools.iter().any(|tool| tool["name"] == "views"), "{listed}");
}

/// N3.7d: unless told otherwise, a program beside a person commits on their yes in the window, and hears their words.
#[test]
fn an_agent_waits_for_the_yes_in_the_window() {
    let program = Program::start(Program::folder("yes", &new_book()), &[]);
    let window = program.window("a", 11);
    std::thread::scope(|s| {
        s.spawn(|| program.answer(&window));
        let agent = program.begin();
        for yes in [true, false] {
            let (program, window) = (&program, &window);
            let person = s.spawn(move || {
                let open = |pad: &mut Pad| pad.chrome().agent.last().filter(|s| s.stand == Stand::Open).cloned();
                let shown = (0..200).find_map(|_| {
                    std::thread::sleep(Duration::from_millis(50));
                    window.with(open)
                });
                let proposal = shown.expect("shown within ten seconds").proposal;
                assert_eq!(program.file(), new_book());
                window.act(Act::Answer { proposal, yes, words: String::new() });
            });
            let made = program.line(&agent);
            person.join().unwrap();
            if yes {
                assert_eq!(made.unwrap(), window.with(|pad| pad.revision()));
            } else {
                assert_eq!(made, Err("declined".into()));
            }
        }
        program.page("GET", "/page/book?page=end", "");
    });
}

/// What the person types in the window reaches the agent that waits for it, and one that works with its next answer; each
/// sentence once.
#[test]
fn an_agent_hears_what_is_written_in_the_window() {
    let program = Program::open("talk", &new_book());
    let window = program.window("a", 11);
    let agent = program.begin();
    std::thread::scope(|s| {
        s.spawn(|| program.answer(&window));
        let writes = |words: &str| window.act(Act::Tell { words: words.into() });
        program.call(&agent, "inspect", json!({"what": "sheets"})).unwrap();
        assert!(window.with(|pad| pad.chrome().ai.program).is_some(), "the window knows that one is connected");
        writes("make the patio round");
        writes("and deeper");
        let at = program.call(&agent, "inspect", json!({"what": "items"})).unwrap();
        assert_eq!(at["person_says"], json!(["make the patio round", "and deeper"]));
        let say = json!({"say": "Round and deeper.", "wait": true});
        let waiting = s.spawn(|| program.call(&agent, "talk", say));
        while !window.with(|pad| pad.chrome().ai.program.is_some_and(|p| p.waits)) {
            std::thread::sleep(Duration::from_millis(20));
        }
        writes("good");
        assert_eq!(waiting.join().unwrap(), Ok(json!({"person_says": ["good"]})));
        let talk = window.with(|pad| pad.chrome().ai.talk);
        let lines: Vec<_> = talk.iter().map(|w| (w.text.as_str(), w.read)).collect();
        let all = [("make the patio round", true), ("and deeper", true), ("Round and deeper.", false), ("good", true)];
        assert_eq!(lines, all);

        // A program that waits for a word can go on working: its next call ends the wait, which would last 40 seconds.
        let waiting = s.spawn(|| program.call(&agent, "talk", json!({"wait": true})));
        while !window.with(|pad| pad.chrome().ai.program.is_some_and(|p| p.waits)) {
            std::thread::sleep(Duration::from_millis(20));
        }
        let since = Instant::now();
        program.call(&agent, "inspect", json!({"what": "sheets"})).unwrap();
        assert!(since.elapsed() < Duration::from_secs(10), "{:?}", since.elapsed());
        assert!(waiting.join().unwrap().unwrap()["again"].is_string());
        program.page("GET", "/page/book?page=end", "");
    });
}

/// An issue, a picture and the browser's tab are called after the file, which only the program knows (2.11).
#[test]
fn the_page_is_told_what_its_file_is_called() {
    let program = Program::open("named", BOOK);
    let got = program.page("GET", "/page/book?page=a", "");
    assert!(got.head.contains("\r\nx-ludwig-name: b\r\n"), "{}", got.head);
}

#[test]
fn the_file_is_written_only_as_a_book_and_only_over_what_was_read() {
    let program = Program::open("saves", BOOK);
    let window = program.window("a", 11);
    assert_eq!(program.page("POST", "/page/book?page=a", "{}").status, 422);
    assert_eq!(program.page("POST", "/page/book", BOOK).status, 400);
    assert_eq!(program.page("POST", "/page/book?page=b", BOOK).status, 409);
    assert_eq!(program.file(), BOOK);

    // A book with a picture is written as Ludwig's own file, and one whose picture is not what its name says is not written.
    let text = serde_json::to_string(BOOK).unwrap();
    let packed = |name: &str, book: &str| {
        format!(
            r#"{{"format":"ludwig.sketch-file/1","book":{book},"pictures":{{"{name}":"data:image/png;base64,AP8Q"}}}}"#
        )
    };
    let name = file::digest(b"\0\xff\x10");
    assert_eq!(program.page("POST", "/page/book?page=a", &packed(&name, &text)).status, 200);
    let bytes = std::fs::read(program.folder.join("b.json")).unwrap();
    let kept = file::read(&bytes).unwrap();
    assert_eq!((&*kept.book, &*kept.parts), (BOOK, &[Part::picture("image/png", b"\0\xff\x10"[..].into())][..]));
    for (name, book) in [("0", text.as_str()), (&name, r#""{}""#)] {
        assert_eq!(program.page("POST", "/page/book?page=a", &packed(name, book)).status, 422);
    }
    assert!(std::fs::read(program.folder.join("b.json")).unwrap() == bytes, "nothing else was written");

    std::fs::write(program.folder.join("b.json"), BOOK).unwrap();
    assert_eq!(program.save(&window), (409, "file_changed".into()));
    assert_eq!(program.file(), BOOK, "another program's work stays");
    assert_eq!(program.window("a", 11).book(), Book::from_json(BOOK).unwrap(), "read again");
    assert_eq!(program.save(&window).0, 200);
}

/// The page sends the book as it is, and the program packs it where the file it opened was packed.
#[test]
fn a_packed_file_is_saved_packed_for_a_window() {
    let program = Program::open("packs", BOOK);
    let path = program.folder.join("b.json");
    let small = file::File { book: BOOK.into(), parts: Vec::new(), packed: true }.write().unwrap();
    std::fs::write(&path, &small).unwrap();
    assert_eq!(program.page("GET", "/page/book?page=a", "").status, 200);
    let more = BOOK.replacen('{', "{ ", 1);
    assert_eq!(program.page("POST", "/page/book?page=a", &more).status, 200);
    let now = std::fs::read(&path).unwrap();
    let now = file::read(&now).unwrap();
    assert!(now.packed && now.book == more);
}

#[test]
fn the_page_is_open_and_the_rest_needs_the_token() {
    let folder = Program::folder("rules", BOOK);
    for file in ["villa-vergon.mies", "villa-vergon.webp", "mine.mies"] {
        std::fs::write(folder.join(file), file).unwrap();
    }
    let program = Program::start(folder, &["--approve", "checked"]);
    let plain = |method: &str, path: &str| program.send(method, path, "", "");
    let page = plain("GET", "/?program=ludwig");
    assert_eq!((page.status, page.body.as_str()), (200, "<p>page"));
    let module = plain("GET", "/drafting.wasm?v=1");
    assert!(module.status == 200 && module.head.contains("content-type: application/wasm"), "{}", module.head);
    for shown in ["villa-vergon.mies", "villa-vergon.webp"] {
        let got = plain("GET", &format!("/{shown}"));
        assert_eq!((got.status, got.body.as_str()), (200, shown), "the project that comes with the page");
    }
    for path in ["/b.json", "/mine.mies", "/../b.json", "/page"] {
        assert_eq!(plain("GET", path).status, 404, "{path}");
    }
    for (method, path) in [("GET", "/page/book?page=a"), ("POST", "/page/next"), ("POST", "/mcp"), ("GET", "/mcp")] {
        assert_eq!(plain(method, path).status, 403, "{path}");
    }
    let got = program.page("GET", "/mcp", "");
    assert!(got.status == 405 && got.head.contains("allow: post"), "{}", got.head);
    assert_eq!(program.page("DELETE", "/mcp", "").status, 405);
    assert_eq!(program.page("POST", "/page/next", "{}").status, 400);
    let foreign = format!("Origin: http://site.test\r\nAuthorization: Bearer {}\r\n", program.token);
    assert_eq!(program.send("POST", "/mcp", &foreign, "{}").status, 403);
}

#[test]
fn a_book_or_a_page_that_is_not_there_is_named() {
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_ludwig")).args(["draft", "open"]).args(args).output().unwrap();
        assert!(!out.status.success());
        String::from_utf8(out.stderr).unwrap()
    };
    let here = env!("CARGO_MANIFEST_DIR");
    assert!(run(&["x.json", "--page", here]).contains("no index.html"));
    let folder = std::env::temp_dir().join(format!("ludwig-page-unbuilt-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("index.html"), "<p>page").unwrap();
    let unbuilt = run(&["x.json", "--page", folder.to_str().unwrap()]);
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(unbuilt.contains("no drafting.wasm: build the page with tools/pad.sh"), "{unbuilt}");
    assert!(run(&["x.json", "--page"]).contains("ludwig draft open BOOK"));
    assert!(run(&["x.json", "--approve", "maybe"]).contains("checked, ask or propose"));
}

/// The files that keep an address under this home, wherever the system has its settings.
#[cfg(unix)]
fn kept(home: &Path) -> Vec<PathBuf> {
    let folder = ["Library/Application Support/Ludwig/open", ".config/ludwig/open"].map(|f| home.join(f));
    let files = folder.iter().filter_map(|f| std::fs::read_dir(f).ok()).flatten();
    files.map(|f| f.unwrap().path()).collect()
}

/// Compared without printing either: a token never reaches a test's output.
#[cfg(unix)]
#[test]
fn a_drawing_keeps_its_address_and_only_the_person_can_read_it() {
    use std::os::unix::fs::PermissionsExt;
    let first = Program::open("kept", BOOK);
    let (address, token) = (first.address.clone(), first.token.clone());
    let same = |p: &Program| (p.address == address, p.token == token);
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let files = kept(&first.folder);
    assert_eq!(files.len(), 1, "one file, nothing left beside it");
    let file = files[0].clone();
    assert_eq!((mode(&file), mode(file.parent().unwrap())), (0o600, 0o700));
    assert!(!first.file().contains(&token), "the book never holds it");

    // Opened twice at once: the port is said, and the first goes on.
    let twice = Program::command(&first.folder, &[]).output().unwrap();
    let said = String::from_utf8(twice.stderr).unwrap();
    let port = address.rsplit_once(':').unwrap().1;
    assert!(!twice.status.success() && said.contains(&format!("port {port} is taken")) && !said.contains(&token));
    first.begin();

    let second = first.again(&[]);
    assert_eq!(same(&second), (true, true), "the same address and token");
    second.begin();
    let renewed = second.again(&["--new-token"]);
    assert_eq!(same(&renewed), (true, false), "a flag makes a new token");
    let old = format!("Authorization: Bearer {token}\r\n");
    assert_eq!(renewed.send("POST", "/mcp", &old, "{}").status, 403, "the old one is over");
    let newer = renewed.token.clone();
    let third = renewed.again(&[]);
    assert!(third.token == newer, "and the new one stays");

    // Others could read it, so it is not trusted: said, and made anew.
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
    let mut third = third;
    let _ = (third.child.kill(), third.child.wait());
    let mut child = Program::command(&third.folder, &["--until", "stdin-closes"])
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let first_line = BufReader::new(child.stderr.take().unwrap()).lines().next().unwrap().unwrap();
    assert!(first_line.contains("others on this computer can read it") && !first_line.contains(&newer));
    let _ = (child.kill(), child.wait());
}

/// As a double click opens it (N3.8i): the browser is told the address, the same drawing again shows the window that is
/// there, another program on its port is never taken for it, and with no window the program ends.
#[cfg(unix)]
#[test]
fn a_drawing_shows_itself_once_and_ends_with_its_window() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Program::folder("show", BOOK);
    // Stands in for the browser: it writes down what it is told to open, and takes its time as one does that was not running.
    let (bin, told) = (folder.join("bin"), folder.join("told.txt"));
    std::fs::create_dir_all(&bin).unwrap();
    for name in ["open", "xdg-open"] {
        std::fs::write(bin.join(name), format!("#!/bin/sh\necho \"$1\" >> '{}'\nsleep 1.5\n", told.display())).unwrap();
        std::fs::set_permissions(bin.join(name), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = format!("{}:/usr/bin:/bin", bin.display());
    let open = |idle: &str| {
        let mut command = Program::command(&folder, &["--show", "--idle", idle]);
        command.env("PATH", &path).stdin(Stdio::null()).stderr(Stdio::null()).spawn().unwrap()
    };
    let links = |count: usize| {
        let read = || std::fs::read_to_string(&told).unwrap_or_default();
        (0..200).find(|_| {
            std::thread::sleep(Duration::from_millis(25));
            read().lines().count() >= count
        });
        read().lines().map(str::to_owned).collect::<Vec<_>>()
    };
    let ended = |child: &mut Child, seconds: u32| {
        (0..seconds * 20).find_map(|_| {
            std::thread::sleep(Duration::from_millis(50));
            child.try_wait().unwrap()
        })
    };
    let mut first = open("2");
    let link = links(1).remove(0);
    assert!(link.starts_with("http://127.0.0.1:") && link.contains("/?program=ludwig#"), "the address with its token");
    let mut again = open("2");
    assert!(ended(&mut again, 5).expect("the second ends at once").success());
    let both = links(2);
    assert!(both.len() == 2 && both[0] == both[1], "the same window twice");
    assert!(ended(&mut first, 10).expect("with no window it ends").success());

    // Something else has its port now: it gets a new one, and no token.
    let port = link.trim_start_matches("http://127.0.0.1:").split('/').next().unwrap().to_owned();
    let other = std::net::TcpListener::bind(format!("127.0.0.1:{port}")).unwrap();
    let mut third = open("2");
    let elsewhere = links(3).pop().unwrap();
    assert!(elsewhere.contains("/?program=ludwig#") && !elsewhere.contains(&format!(":{port}/")), "another port");
    drop(other);
    assert!(ended(&mut third, 10).is_some());

    // So does another drawing of ours: its window is not shown for this one.
    let port = elsewhere.trim_start_matches("http://127.0.0.1:").split('/').next().unwrap().to_owned();
    let mut another = Program::start(Program::folder("show-another", BOOK), &["--port", &port]);
    let mut fourth = open("2");
    let last = links(4).pop().unwrap();
    assert!(!last.contains(&format!(":{port}/")) && !last.contains(&another.token), "its own window");
    assert!(ended(&mut fourth, 10).is_some() && another.child.try_wait().unwrap().is_none());
    let _ = std::fs::remove_dir_all(&folder);
}

#[cfg(unix)]
#[test]
fn a_log_gets_no_token() {
    let program = Program::open("log", BOOK);
    let (folder, token) = (program.folder.clone(), program.token.clone());
    let log = folder.join("log.txt");
    let mut child = Program::command(&folder, &["--port", "0"])
        .stdin(Stdio::null())
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let said = (0..200).find_map(|_| {
        std::thread::sleep(Duration::from_millis(25));
        std::fs::read_to_string(&log).ok().filter(|t| t.lines().count() == 2 && t.ends_with('\n'))
    });
    let _ = (child.kill(), child.wait());
    let said = said.expect("both lines within five seconds");
    assert!(said.contains("/mcp; the token is not written to a log") && !said.contains(&token));
}
