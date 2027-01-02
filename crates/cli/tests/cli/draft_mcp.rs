//! `ludwig draft mcp BOOK` as a client meets it: a line drawn over stdio is saved and reopens, a book changed on
//! disk is read again before anything commits, `--approve ask` saves on the person's yes only, and
//! `--approve propose` writes nothing. A stateless client draws with no `initialize`. The arched frame's region is
//! kept over MCP to its exact perimeter.

use crate::draft::run;
use ludwig_book::file::{File, Part};
use ludwig_book::model::{Body, Book};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

mod contact;

const EMPTY: &str = r#"{"format":"ludwig.sketch/1","project":"p","sheets":[]}"#;

struct Client {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    next: u64,
}

impl Client {
    fn start(book: &Path, extra: &[&str]) -> Self {
        Self::open(book, extra, json!({}))
    }

    /// With the client's capabilities.
    fn open(book: &Path, extra: &[&str], capabilities: Value) -> Self {
        let mut client = Self::spawn(book, extra);
        let init = client.request("initialize", json!({"protocolVersion": "2025-11-25", "capabilities": capabilities}));
        assert_eq!(init["result"]["protocolVersion"], "2025-11-25");
        writeln!(client.input, r#"{{"jsonrpc":"2.0","method":"notifications/initialized"}}"#).unwrap();
        client
    }

    /// With no `initialize`.
    fn spawn(book: &Path, extra: &[&str]) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_ludwig"))
            .args(["draft", "mcp"])
            .arg(book)
            .args(if extra.contains(&"--steps") { &[][..] } else { &["--steps", "two"] })
            .args(extra)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let (input, output) = (child.stdin.take().unwrap(), BufReader::new(child.stdout.take().unwrap()));
        Self { child, input, output, next: 0 }
    }

    fn send(&mut self, method: &str, params: Value) {
        self.next += 1;
        let line = json!({"jsonrpc": "2.0", "id": self.next, "method": method, "params": params});
        writeln!(self.input, "{line}").unwrap();
    }

    fn read(&mut self) -> Value {
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.send(method, params);
        let answer = self.read();
        assert_eq!(answer["id"], self.next);
        answer
    }

    /// A tool's structured answer, or its refusal's code.
    fn call(&mut self, name: &str, arguments: Value) -> Result<Value, String> {
        let answer = self.request("tools/call", json!({"name": name, "arguments": arguments}));
        outcome(&answer)
    }

    /// The question a `commit` asks the person first.
    fn commit_asking(&mut self, proposal: &Value) -> Value {
        self.send("tools/call", json!({"name": "commit", "arguments": {"proposal": proposal}}));
        let ask = self.read();
        assert_eq!(ask["method"], "elicitation/create", "{ask}");
        ask
    }

    /// The person's answer to `ask`, then the commit's own answer.
    fn answer(&mut self, ask: &Value, result: Value) -> Result<Value, String> {
        writeln!(self.input, "{}", json!({"jsonrpc": "2.0", "id": ask["id"], "result": result})).unwrap();
        let answer = self.read();
        assert_eq!(answer["id"], self.next);
        outcome(&answer)
    }

    /// A stateless call from a client that shows forms, with `more` params: its result.
    fn stateless(&mut self, name: &str, arguments: Value, more: Value) -> Value {
        let meta = json!({
            "io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientCapabilities": {"elicitation": {"form": {}}},
        });
        let mut params = json!({"name": name, "arguments": arguments, "_meta": meta});
        for (key, value) in more.as_object().into_iter().flatten() {
            params[key] = value.clone();
        }
        self.request("tools/call", params)["result"].clone()
    }

    fn propose_line(&mut self, revision: &Value) -> Result<Value, String> {
        let args = json!({"refs": [[10.0, 20.0], [40.0, 60.0]]});
        let checks = json!([{"item": 0, "length": 50.0}]);
        self.call(
            "propose",
            json!({"revision": revision, "sheet": "sheet-1", "row": "line", "args": args, "checks": checks}),
        )
    }

    /// Proposes a row on the current revision and commits it; the proposal's record.
    fn draw(&mut self, row: &str, args: Value) -> Value {
        self.draw_on(json!({"what": "items"}), row, args)
    }

    /// The same on the sheet the query opens.
    fn draw_on(&mut self, query: Value, row: &str, args: Value) -> Value {
        let read = self.call("inspect", query).unwrap();
        let scope = json!({"revision": read["revision"], "sheet": read["sheet"], "row": row, "args": args});
        let proposed = self.call("propose", scope).unwrap();
        assert_eq!(proposed["ok"], true, "{proposed}");
        self.call("commit", json!({"proposal": proposed["proposal"]})).unwrap();
        proposed["record"].clone()
    }

    fn close(mut self) {
        drop(self.input);
        let mut rest = String::new();
        std::io::Read::read_to_string(&mut self.output, &mut rest).unwrap();
        assert_eq!(rest, "", "stdout carries answers only");
        assert!(self.child.wait().unwrap().success());
    }
}

/// A tool's structured answer, or its refusal's code.
fn outcome(answer: &Value) -> Result<Value, String> {
    let result = &answer["result"];
    if result["isError"] == true {
        let refusal: Value = serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap();
        return Err(refusal["code"].as_str().unwrap().to_owned());
    }
    Ok(result["structuredContent"].clone())
}

fn book(test: &str, text: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("book.json");
    std::fs::write(&path, text).unwrap();
    path
}

fn lines_on(path: &Path) -> usize {
    let book = Book::from_json(&std::fs::read_to_string(path).unwrap()).unwrap();
    book.sheets.iter().filter(|s| !s.head.meta.deleted).map(|s| s.live().count()).sum()
}

#[test]
fn a_line_drawn_over_mcp_is_saved_and_reopens() {
    let path = book("saved", EMPTY);
    let mut client = Client::start(&path, &[]);
    let read = client.call("inspect", json!({"what": "items"})).unwrap();
    let proposed = client.propose_line(&read["revision"]).unwrap();
    assert_eq!(proposed["ok"], true);
    let committed = client.call("commit", json!({"proposal": proposed["proposal"]})).unwrap();
    assert!(committed["revision"].as_u64() > read["revision"].as_u64());
    assert_eq!(lines_on(&path), 1);
    assert!(
        std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .all(|entry| { !entry.unwrap().file_name().to_string_lossy().starts_with(".ludwig-save-") })
    );
    assert_eq!(client.call("commit", json!({"proposal": proposed["proposal"]})).unwrap(), committed);
    assert_eq!(client.propose_line(&read["revision"]), Err("stale".into()));
    client.close();

    let mut again = Client::start(&path, &[]);
    let read = again.call("inspect", json!({"what": "items"})).unwrap();
    assert_eq!(read["record"]["rows"].as_array().unwrap().len(), 1);
    let proposed = again.propose_line(&read["revision"]).unwrap();
    again.call("commit", json!({"proposal": proposed["proposal"]})).unwrap();
    assert_eq!(lines_on(&path), 2);
    again.close();
}

/// A program that stays open for hours says of each change when it was made, and not when the program began.
#[test]
fn each_change_has_the_time_it_was_made_at() {
    let path = book("when", EMPTY);
    let mut client = Client::start(&path, &[]);
    let wall = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    let mut then = vec![];
    for _ in 0..2 {
        std::thread::sleep(std::time::Duration::from_millis(60));
        let before = wall();
        client.draw("line", json!({"refs": [[10.0, 20.0], [40.0, 60.0]]}));
        then.push((before, wall()));
    }
    client.close();
    let book = Book::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let made: Vec<u64> = book.sheets.iter().flat_map(|s| s.live()).map(|i| i.meta.at_ms).collect();
    assert!(made.iter().zip(&then).all(|(at, (from, to))| (from - 2..=to + 2).contains(at)), "{made:?} in {then:?}");
    assert_eq!(made.len(), 2);
}

/// The lines of the book's one section once the file is opened, each as long as it is wide; the file itself has none of them.
fn cut_on(path: &Path) -> Vec<f64> {
    let text = std::fs::read_to_string(path).unwrap();
    let (bare, book) = (Book::from_json(&text).unwrap(), crate::bench::opened(&text));
    assert_eq!(ludwig_book::section::views(&bare).next().unwrap().0.live().count(), 0);
    let (sheet, ..) = ludwig_book::section::views(&book).next().unwrap();
    let wide = |i: &ludwig_book::model::Item| {
        let Body::Path(line) = &i.body else { panic!() };
        let x = || line.path.spans().map(|s| s.to().x);
        x().fold(f64::MIN, f64::max) - x().fold(f64::MAX, f64::min)
    };
    sheet.live().map(wide).collect()
}

#[test]
fn a_section_drawn_over_mcp_is_cut_and_follows_in_the_saved_book() {
    let path = book("section", EMPTY);
    let mut client = Client::start(&path, &[]);
    let made = client.draw("new_figure", json!({"name": "Plan"}));
    let on = json!({"what": "items", "sheet": made["figures"][0]["id"]});
    let mut draw = |row: &str, args: Value| client.draw_on(on.clone(), row, args);
    let made = draw("rectangle", json!({"corners": [[0.0, 0.0], [1200.0, 1450.0]]}));
    let outline = &made["made"][0]["id"];
    draw("extrude", json!({"outline": outline, "depth": 90.0}));
    draw("section", json!({"from": [0.0, 700.0], "to": [1200.0, 700.0], "name": "Section A"}));
    assert_eq!(cut_on(&path), [1200.0]);
    draw("move_edge", json!({"edges": [{"item": outline, "span": 1}], "by": 300.0}));
    assert_eq!(cut_on(&path), [1500.0], "cut again in the save of the change");
    client.close();
}

#[test]
fn a_solid_drawn_over_mcp_leaves_as_step() {
    let path = book("step", EMPTY);
    let name = path.to_str().unwrap();
    let refused = run(&["step", name], "");
    assert!(refused.status.code() == Some(1) && refused.stdout.is_empty());
    assert!(String::from_utf8(refused.stderr).unwrap().contains("there is no solid to write"));
    let mut client = Client::start(&path, &[]);
    let made = client.draw("new_figure", json!({"name": "Plan"}));
    let on = json!({"what": "items", "sheet": made["figures"][0]["id"]});
    let made = client.draw_on(on.clone(), "rectangle", json!({"corners": [[0.0, 0.0], [1200.0, 1450.0]]}));
    let origins = json!([[0, 0, 0], [1350, 0, 0]]);
    let args = json!({"outline": made["made"][0]["id"], "depth": 90.0, "name": "Frame", "origins": origins});
    client.draw_on(on, "extrude", args);
    client.close();
    let out = run(&["step", name], "");
    assert!(out.status.success() && out.stderr.is_empty(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.starts_with("ISO-10303-21;\n") && text.ends_with("END-ISO-10303-21;\n"));
    let count = |what: &str| text.matches(what).count();
    assert_eq!((count("=PRODUCT('Frame',"), count("=NEXT_ASSEMBLY_USAGE_OCCURRENCE(")), (1, 2));
}

/// N3.8g: what the person wrote down for the project stands in its file, and an agent on that file is told it with its first look.
#[test]
fn what_holds_for_the_project_is_told_over_mcp() {
    let rules = br#"{"kind":"ludwig.rules","version":1,"lines":["Steel is white"]}"#;
    let part = Part { name: "rules.json".into(), kind: "application/json".into(), bytes: rules[..].into() };
    let bytes = File { book: EMPTY.into(), parts: vec![part], packed: false }.write().unwrap();
    let path = book("rules", "");
    std::fs::write(&path, bytes).unwrap();
    let mut client = Client::start(&path, &[]);
    let look = |client: &mut Client| client.call("inspect", json!({"what": "sheets"})).unwrap();
    let first = look(&mut client);
    assert_eq!(first["record"]["holds_for_this_project"], json!(["Steel is white"]), "{first}");
    assert_eq!(look(&mut client)["record"].get("holds_for_this_project"), None, "once is enough");
    client.close();
    std::fs::remove_file(path).unwrap();
}

#[test]
fn a_book_changed_on_disk_is_read_again_before_anything_commits() {
    let path = book("changed", EMPTY);
    let mut client = Client::start(&path, &[]);
    let read = client.call("inspect", json!({"what": "items"})).unwrap();
    let proposed = client.propose_line(&read["revision"]).unwrap();
    let other = EMPTY.replace(r#""p""#, r#""q""#);
    std::fs::write(&path, &other).unwrap();
    assert_eq!(client.call("commit", json!({"proposal": proposed["proposal"]})), Err("file_changed".into()));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), other);
    assert_eq!(client.propose_line(&read["revision"]), Err("stale".into()));

    std::fs::write(&path, "{").unwrap();
    assert_eq!(client.propose_line(&read["revision"]), Err("file_changed".into()));
    std::fs::write(&path, &other).unwrap();
    let read = client.call("inspect", json!({"what": "items"})).unwrap();
    let proposed = client.propose_line(&read["revision"]).unwrap();
    client.call("commit", json!({"proposal": proposed["proposal"]})).unwrap();
    let saved = Book::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!((saved.project.as_str(), lines_on(&path)), ("q", 1));
    client.close();
}

/// A page that shows a figure with nothing on it yet. The page is on top, so it is the sheet the book opens on.
fn figure() -> String {
    use ludwig_book::edit::{Edit, History, Stamp, commit};
    use ludwig_book::frame::Frame;
    use ludwig_book::model::{Anchor, ItemId, Pen, SheetId, SheetKind, View};

    let sheet = |id: &str, anchor| {
        let (id, name) = (SheetId(id.into()), id.into());
        Edit::AddSheet { id, name, kind: SheetKind::Paper, anchor }
    };
    let view = Body::View(View::whole(SheetId("frame".into()), 50.0));
    let edits = vec![
        sheet("frame", Anchor::View { view: "plan".into(), frame: Frame::plan(Default::default()) }),
        sheet("page", Anchor::PAGE),
        Edit::Add {
            sheet: SheetId("page".into()),
            id: ItemId("shown".into()),
            pen: Pen::default(),
            layer: None,
            body: view,
        },
    ];
    let mut book = Book::new("Frame");
    commit(&mut book, &mut History::default(), edits, Stamp { nonce: 1, at_ms: 0 }).unwrap();
    book.to_json()
}

/// The linked opening with no window: the figure drawn, made solid, widened, and what that reaches.
#[test]
fn a_program_alone_draws_a_figure_makes_it_solid_and_widens_its_opening() {
    let path = book("figure", &figure());
    let mut client = Client::start(&path, &[]);
    assert_eq!(client.call("inspect", json!({"what": "sheets"})).unwrap()["sheet"], "page");
    client.call("inspect", json!({"what": "items", "sheet": "frame"})).unwrap();
    let mut rectangle = |corners: Value| {
        client.draw("rectangle", json!({"corners": corners}));
        let rows = client.call("inspect", json!({"what": "items"})).unwrap()["record"]["rows"].take();
        rows.as_array().unwrap().last().unwrap()["id"].clone()
    };
    let outline = rectangle(json!([[0, 0], [1200, 1450]]));
    let opening = rectangle(json!([[110, 200], [1090, 1380]]));
    client.draw("extrude", json!({"outline": outline, "depth": 90, "origins": [[0, 0, 0], [1350, 0, 0]]}));

    // Written by another program: read again, and still on the figure, not back on the page on top.
    let text = std::fs::read_to_string(&path).unwrap();
    let other = text.replace(r#""project":"Frame""#, r#""project":"Frames""#);
    assert_ne!(text, other);
    std::fs::write(&path, other).unwrap();
    let read = client.call("inspect", json!({"what": "items"})).unwrap();
    assert_eq!(read["sheet"], "frame");
    let jambs = json!({"edges": [{"item": opening, "span": 1}, {"item": opening, "span": 3}], "by": 10});
    let ask = json!({"revision": read["revision"], "sheet": "frame", "row": "move_edge", "args": jambs});
    let proposed = client.call("propose", ask).unwrap();
    let reach = &proposed["record"]["reach"];
    let edge = |span: u64| json!({"sheet": "frame", "item": opening, "span": span});
    assert_eq!((&reach["edges"], &reach["parts"][0]["places"]), (&json!([edge(1), edge(3)]), &json!(2)));
    assert_eq!(reach["sheets"], json!(["page"]));
    client.call("commit", json!({"proposal": proposed["proposal"]})).unwrap();
    client.close();
    let saved = Book::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!((saved.project.as_str(), saved.parts.len()), ("Frames", 1));

    // Its sheet as DXF, on A3: the outline and the widened opening at true size, where each of the two stands, behind a window at 1:50.
    let mut on_a3: Value = serde_json::from_str(&saved.to_json()).unwrap();
    let page = on_a3["sheets"].as_array_mut().unwrap().iter_mut().find(|s| s["head"]["meta"]["id"] == "page").unwrap();
    page["head"]["rect"] = json!([0, 0, 420, 297]);
    std::fs::write(&path, on_a3.to_string()).unwrap();
    let ludwig =
        Command::new(env!("CARGO_BIN_EXE_ludwig")).args(["draft", "dxf"]).arg(&path).arg("page").output().unwrap();
    assert!(ludwig.status.success() && ludwig.stderr.is_empty(), "{}", String::from_utf8_lossy(&ludwig.stderr));
    let text = String::from_utf8(ludwig.stdout).unwrap();
    let record = |kind: &str| -> Vec<Vec<(&str, f64)>> {
        let groups: Vec<_> = text.lines().collect::<Vec<_>>().chunks(2).map(|g| (g[0], g[1])).collect();
        let starts: Vec<_> =
            groups.iter().enumerate().filter(|(_, g)| **g == ("0", kind)).map(|(i, _)| i + 1).collect();
        let to_end = |i: usize| groups[i..].iter().take_while(|g| g.0 != "0");
        starts.iter().map(|&i| to_end(i).filter_map(|g| Some((g.0, g.1.parse().ok()?))).collect()).collect()
    };
    let wide = |r: &[(&str, f64)]| {
        let x: Vec<f64> = r.iter().filter(|g| g.0 == "10").map(|g| g.1).collect();
        x.iter().copied().fold(f64::MIN, f64::max) - x.iter().copied().fold(f64::MAX, f64::min)
    };
    let drawn = record("LWPOLYLINE");
    let both = [1200.0, 1000.0, 1200.0, 1000.0];
    assert_eq!(drawn.iter().map(|r| wide(r)).collect::<Vec<_>>(), both, "980 and 10 a side, at each of its places");
    let window = record("VIEWPORT").pop().unwrap();
    let of = |code| window.iter().find(|g| g.0 == code).unwrap().1;
    assert!((of("45") / of("41") - 50.0).abs() < 1e-9);
}

#[test]
fn a_commit_whose_reply_was_lost_can_be_retried_after_reopen() {
    let path = book("lost-reply", EMPTY);
    let mut client = Client::start(&path, &[]);
    let base = client.call("inspect", json!({"what": "items"})).unwrap();
    let proposal = client.propose_line(&base["revision"]).unwrap();
    let commit = json!({"proposal": proposal["proposal"]});
    client.send("tools/call", json!({"name": "commit", "arguments": commit}));
    // Let the process finish the request, then drop its response without processing it.
    drop(client.input);
    assert!(client.child.wait().unwrap().success());
    let old = std::fs::read(&path).unwrap();
    assert_eq!(lines_on(&path), 1);

    let mut reopened = Client::start(&path, &["--approve", "ask"]);
    let receipt = reopened.call("commit", commit.clone()).unwrap();
    assert_eq!(receipt["proposal"], proposal["proposal"]);
    assert!(receipt["revision"].as_u64() > base["revision"].as_u64());
    assert_eq!(std::fs::read(&path).unwrap(), old);
    reopened.close();

    let mut next = Client::start(&path, &[]);
    next.draw("line", json!({"refs": [[1, 0], [8, 0]]}));
    assert_eq!(next.call("commit", commit).unwrap(), receipt);
    assert_eq!(lines_on(&path), 2);
    next.close();
}

#[test]
fn competing_commits_save_the_acknowledged_line_and_refresh_idle_inspection() {
    let path = book("competing", EMPTY);
    let mut clients = [Client::start(&path, &[]), Client::start(&path, &[])];
    let mut idle = Client::start(&path, &[]);
    let inspect = json!({"what": "items"});
    let base = idle.call("inspect", inspect.clone()).unwrap();
    assert_eq!(base["record"]["rows"], json!([]));

    let lines = [[[10, 20], [40, 60]], [[-8, 4], [16, 11]]];
    let proposals = std::array::from_fn::<_, 2, _>(|i| {
        let read = clients[i].call("inspect", inspect.clone()).unwrap();
        assert_eq!(read["revision"], base["revision"]);
        clients[i]
            .call(
                "propose",
                json!({
                    "revision": read["revision"], "sheet": "sheet-1", "row": "line", "args": {"refs": lines[i]}
                }),
            )
            .unwrap()["proposal"]
            .clone()
    });
    // Both proposals exist before either process can enter its commit.
    // Hold the document lock while sending both requests so they contend at the save boundary.
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path.with_file_name("book.json.ludwig-lock"))
        .unwrap();
    lock.lock().unwrap();
    for (client, proposal) in clients.iter_mut().zip(proposals) {
        client.send("tools/call", json!({"name": "commit", "arguments": {"proposal": proposal}}));
    }
    lock.unlock().unwrap();
    let answers = clients.each_mut().map(|client| outcome(&client.read()));
    let winner = match &answers {
        [Ok(_), Err(loser)] if loser == "file_changed" => 0,
        [Err(loser), Ok(_)] if loser == "file_changed" => 1,
        _ => panic!("expected one successful commit and one conflict, got {answers:?}"),
    };

    let saved = Book::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let items = saved.sheets[0].live().collect::<Vec<_>>();
    let [item] = items.as_slice() else { panic!("expected one saved item") };
    let Body::Path(line) = &item.body else { panic!("expected the saved line") };
    let (a, b) = line.path.curves()[0].ends().unwrap();
    assert_eq!([[a.x, a.y], [b.x, b.y]], lines[winner].map(|p| p.map(f64::from)));

    idle.call("inspect", json!({"what": "sheets"})).unwrap();
    assert_eq!(idle.call("inspect", json!({"what": "items", "offset": 1})), Err("file_changed".into()));
    let fresh = idle.call("inspect", inspect).unwrap();
    assert_ne!(fresh["revision"], base["revision"]);
    assert_eq!(fresh["record"]["rows"][0]["id"], item.meta.id);
    for client in clients {
        client.close();
    }
    idle.close();
}

/// A reading over MCP writes nothing: the saved book is the same bytes after it. A book changed on disk is read
/// again before a reading too.
#[test]
fn a_room_is_measured_and_the_book_is_not_written() {
    let path = book("measure", EMPTY);
    let mut client = Client::start(&path, &[]);
    client.draw("rectangle", json!({"corners": [[0, 0], [200, 100]]}));
    let saved = std::fs::read(&path).unwrap();
    let read = client.call("inspect", json!({"what": "items"})).unwrap();
    let area = json!({"revision": read["revision"], "sheet": "sheet-1", "row": "area", "args": {"at": [50, 50]}});
    let answer = client.call("measure", area.clone()).unwrap();
    assert_eq!(
        answer["values"][0],
        json!({"name": "area", "value": 20000.0, "units": "paper_mm^2", "method": "exact"})
    );
    assert_eq!(std::fs::read(&path).unwrap(), saved);
    std::fs::write(&path, EMPTY.replace(r#""p""#, r#""q""#)).unwrap();
    assert_eq!(client.call("measure", area), Err("file_changed".into()));
    client.close();
}

#[test]
fn approve_ask_saves_on_the_persons_yes_only() {
    let path = book("ask", EMPTY);
    let mut client = Client::open(&path, &["--approve", "ask"], json!({"elicitation": {"form": {}}}));
    let read = client.call("inspect", json!({"what": "items"})).unwrap();
    let proposed = client.propose_line(&read["revision"]).unwrap();
    let ask = client.commit_asking(&proposed["proposal"]);
    assert!(ask["params"]["message"].as_str().unwrap().contains("makes 1 item (length 50)"), "{ask}");
    assert_eq!(client.answer(&ask, json!({"action": "decline"})), Err("declined".into()));
    assert_eq!(lines_on(&path), 0);

    let ask = client.commit_asking(&proposed["proposal"]);
    client.answer(&ask, json!({"action": "accept", "content": {"commit": true}})).unwrap();
    assert_eq!(lines_on(&path), 1);

    // The book changes on disk while the person reads the question: their yes is refused, the file kept.
    let read = client.call("inspect", json!({"what": "items"})).unwrap();
    let proposed = client.propose_line(&read["revision"]).unwrap();
    let ask = client.commit_asking(&proposed["proposal"]);
    std::fs::write(&path, EMPTY).unwrap();
    let yes = json!({"action": "accept", "content": {"commit": true}});
    assert_eq!(client.answer(&ask, yes), Err("file_changed".into()));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), EMPTY);
    client.close();
}

#[test]
fn a_stateless_client_draws_with_no_handshake() {
    let path = book("stateless", EMPTY);
    let mut client = Client::spawn(&path, &["--approve", "ask"]);
    let read = client.stateless("inspect", json!({"what": "items"}), json!({}));
    let args = json!({"refs": [[10.0, 20.0], [40.0, 60.0]]});
    let revision = &read["structuredContent"]["revision"];
    let line = json!({"revision": revision, "sheet": "sheet-1", "row": "line", "args": args});
    let proposed = client.stateless("propose", line, json!({}));
    let commit = json!({"proposal": proposed["structuredContent"]["proposal"]});
    let ask = client.stateless("commit", commit.clone(), json!({}));
    assert_eq!(ask["resultType"], "input_required", "{ask}");
    assert_eq!(lines_on(&path), 0);

    let yes = json!({"action": "accept", "content": {"commit": true}});
    let answer = json!({"inputResponses": {"commit": yes}, "requestState": ask["requestState"]});
    let done = client.stateless("commit", commit, answer);
    assert_eq!((&done["resultType"], &done["isError"]), (&json!("complete"), &json!(false)), "{done}");
    assert_eq!(lines_on(&path), 1);
    client.close();
}

#[test]
fn approve_never_serves_no_commit_and_writes_nothing() {
    let path = book("propose", EMPTY);
    let mut client = Client::start(&path, &["--approve", "propose"]);
    let listed = client.request("tools/list", json!({}));
    let names: Vec<_> = listed["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].clone()).collect();
    assert_eq!(names, ["rows", "inspect", "measure", "propose"]);
    let read = client.call("inspect", json!({"what": "items"})).unwrap();
    let proposed = client.propose_line(&read["revision"]).unwrap();
    let refused =
        client.request("tools/call", json!({"name": "commit", "arguments": {"proposal": proposed["proposal"]}}));
    assert_eq!(refused["error"]["code"], -32602);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), EMPTY);
    client.close();
}

#[test]
fn usage_errors_exit_before_the_protocol_starts() {
    let missing = Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-such-book.json");
    let path = book("usage", EMPTY);
    let (missing, path) = (missing.to_str().unwrap(), path.to_str().unwrap());
    for (args, exit) in [(vec!["-"], 2), (vec![missing], 3), (vec![path, "--approve", "maybe"], 2)] {
        let out = Command::new(env!("CARGO_BIN_EXE_ludwig")).args(["draft", "mcp"]).args(&args).output().unwrap();
        assert_eq!(out.status.code(), Some(exit), "{args:?}");
        assert!(out.stdout.is_empty());
    }
}

#[cfg(unix)]
#[test]
fn a_commit_that_cannot_be_saved_is_undone() {
    use std::os::unix::fs::PermissionsExt;
    let path = book("unsaved", EMPTY);
    let dir = path.parent().unwrap();
    // Let the host acquire the lock, so the failure is at staging the candidate.
    std::fs::File::create(path.with_file_name("book.json.ludwig-lock")).unwrap();
    let mut client = Client::start(&path, &[]);
    let read = client.call("inspect", json!({"what": "items"})).unwrap();
    let proposed = client.propose_line(&read["revision"]).unwrap();
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    if std::fs::write(dir.join("probe"), "").is_ok() {
        // Permissions do not bind this user (root): nothing to test here.
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        return client.close();
    }
    let refused = client.call("commit", json!({"proposal": proposed["proposal"]}));
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(refused, Err("save_failed".into()));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), EMPTY);
    let read = client.call("inspect", json!({"what": "items"})).unwrap();
    assert_eq!(read["record"]["rows"], json!([]));
    let proposed = client.propose_line(&read["revision"]).unwrap();
    client.call("commit", json!({"proposal": proposed["proposal"]})).unwrap();
    assert_eq!(lines_on(&path), 1);
    client.close();
}

#[test]
fn the_arched_frames_region_is_kept_over_mcp_to_its_exact_perimeter() {
    let path = book("arched", EMPTY);
    let mut client = Client::start(&path, &[]);
    client.draw("polyline", json!({"refs": [[0, 1450], [0, 0], [1200, 0], [1200, 1450]]}));
    client.draw("arc", json!({"center": [600, 325], "start": [1200, 1450], "end": [0, 1450], "ccw": true}));
    client.draw("rectangle", json!({"corners": [[110, 200], [1090, 1380]]}));
    let record = client.draw("boundary", json!({"at": [50, 50]}));
    let lengths: Vec<f64> =
        record["made"].as_array().unwrap().iter().map(|m| m["perimeter"].as_f64().unwrap()).collect();
    assert_eq!(lengths.len(), 2, "the outline and the opening");
    assert_eq!(lengths[1], 2.0 * (980.0 + 1180.0));
    // The plane's own measure of this face (crates/plane/tests/plane/graph.rs): both rims.
    assert!((lengths[0] + lengths[1] - 9_669.391_181_947_007).abs() < 1e-9, "{lengths:?}");
    client.close();
    assert_eq!(lines_on(&path), 5);
}

#[test]
fn a_trim_proposal_reports_a_lost_dimension_before_saving_it() {
    let path = book("unresolved-dimension", EMPTY);
    let mut client = Client::start(&path, &[]);
    let circle = client.draw("circle", json!({"center": [40, 40], "radius": 10}))["made"][0]["id"].clone();
    let boundary = client.draw("line", json!({"refs": [[46, 25], [46, 55]]}))["made"][0]["id"].clone();
    let dimension = client
        .draw("dimension", json!({"a":{"on":"centre","curve":{"item":circle}},"b":[60,40],"line":[40,20],"text":"20"}))
        ["made"][0]["id"]
        .clone();
    client.close();
    let mut client = Client::open(&path, &["--approve", "ask"], json!({"elicitation": {"form": {}}}));
    let revision = client.call("inspect", json!({"what": "items"})).unwrap()["revision"].clone();
    let proposed = client
        .call(
            "propose",
            json!({
                "revision":revision, "sheet":"sheet-1", "row":"trim",
                "args":{"pick":{"curve":{"item":circle},"near":[50,40]},"boundaries":[{"item":boundary}]}
            }),
        )
        .unwrap();
    let changed = &proposed["record"]["changed"][1];
    assert_eq!(changed["id"], dimension);
    assert_eq!(changed["body"]["unresolved"], true);
    assert_eq!(changed["body"]["a"], json!([40.0, 40.0]));
    assert!(!std::fs::read_to_string(&path).unwrap().contains(r#""unresolved":true"#));
    let ask = client.commit_asking(&proposed["proposal"]);
    assert!(ask["params"]["message"].as_str().unwrap().contains("1 dimension unresolved"), "{ask}");
    client.answer(&ask, json!({"action": "accept", "content": {"commit": true}})).unwrap();
    client.close();
    let saved = Book::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let item = saved.sheets[0].live().find(|i| i.meta.id == dimension.as_str().unwrap()).unwrap();
    assert!(matches!(&item.body, Body::Dimension(d) if d.unresolved && d.on[0].is_none()));
}

#[test]
fn mcp_sets_a4_and_the_drawing_scale_in_one_reviewed_edit() {
    let path = book("paper-setup", EMPTY);
    let mut client = Client::open(&path, &["--approve", "ask"], json!({"elicitation": {"form": {}}}));
    let revision = client.call("inspect", json!({"what": "items"})).unwrap()["revision"].clone();
    let proposed = client
        .call(
            "propose",
            json!({
                "revision":revision, "sheet":"sheet-1", "row":"edit_paper",
                "args":{"format":"A4","scale":50}
            }),
        )
        .unwrap();
    let paper = &proposed["record"]["paper"];
    assert_eq!(paper["rect"], json!([-105.0, -148.5, 105.0, 148.5]));
    assert_eq!(paper["anchor"]["scale"], 50.0);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), EMPTY);
    let ask = client.commit_asking(&proposed["proposal"]);
    assert!(ask["params"]["message"].as_str().unwrap().contains("210 × 297 mm at 1:50"), "{ask}");
    client.answer(&ask, json!({"action": "accept", "content": {"commit": true}})).unwrap();
    client.close();
    let saved = Book::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(saved.sheets[0].head.anchor.world_per_unit(), Some(50.0));
    let rect = saved.sheets[0].head.rect.unwrap();
    assert_eq!((rect.max.x - rect.min.x, rect.max.y - rect.min.y), (210.0, 297.0));
}

#[test]
fn an_a4_arch_is_drawn_trimmed_reopened_and_issued_over_the_cli() {
    let path = book("a4-acceptance", EMPTY);
    let mut client = Client::start(&path, &[]);
    let mut draw = |row, args| client.draw(row, args)["made"][0]["id"].clone();
    draw("edit_paper", json!({"format":"A4","scale":50}));
    let base = draw("polyline", json!({"refs":[[-10,10],[-10,-10],[10,-10]]}));
    let right = draw("line", json!({"refs":[[10,10],[10,-16]]}));
    let base_edge = json!({"item":base,"span":1});
    let end = |curve: Value, t| json!({"on":"end","curve":curve,"t":t});
    draw("arc", json!({"through":[end(json!({"item":right}),0),[0,20],end(json!({"item":base}),0)]}));
    draw("circle", json!({"center":[0,0],"radius":4}));
    let dim = draw(
        "dimension",
        json!({
            "a":{"on":"middle","curve":base_edge},"b":end(json!({"item":base}),1),"along":0,"line":[0,-20]
        }),
    );
    client.draw("trim", json!({"pick":{"curve":{"item":right},"near":[10,-14]},"boundaries":[base_edge]}));
    client.close();

    let mut reopened = Client::start(&path, &[]);
    let current = reopened.call("inspect", json!({"what":"item","id":right})).unwrap();
    assert_eq!(current["record"]["geometry"]["length"], 20.0);
    let detail = Command::new(env!("CARGO_BIN_EXE_ludwig"))
        .args(["draft", "item"])
        .arg(&path)
        .args(["sheet-1", dim.as_str().unwrap()])
        .output()
        .unwrap();
    assert!(detail.status.success(), "{}", String::from_utf8_lossy(&detail.stderr));
    let detail: Value = serde_json::from_slice(&detail.stdout).unwrap();
    let dimension = &detail["item"]["body"];
    assert_eq!(dimension["a"], json!([0.0, -10.0]));
    assert_eq!(dimension["a_on"]["curve"], base_edge);
    assert_eq!(dimension["text"], "500");
    let region = reopened
        .call(
            "measure",
            json!({
                "revision":current["revision"],"sheet":"sheet-1","row":"area","args":{"at":[7,0]}
            }),
        )
        .unwrap();
    let values = region["values"].as_array().unwrap();
    let measure = |name| values.iter().find(|row| row["name"] == name).unwrap()["value"].as_f64().unwrap();
    assert!((measure("area") - (400.0 + 34.0 * std::f64::consts::PI)).abs() < 1e-8);
    assert!((measure("perimeter") - (60.0 + 18.0 * std::f64::consts::PI)).abs() < 1e-8);
    reopened.close();

    for kind in ["svg", "pdf"] {
        let output = Command::new(env!("CARGO_BIN_EXE_ludwig"))
            .args(["draft", kind])
            .arg(&path)
            .arg("sheet-1")
            .output()
            .unwrap();
        assert!(output.status.success() && output.stderr.is_empty(), "{}", String::from_utf8_lossy(&output.stderr));
        std::fs::write(path.with_extension(kind), output.stdout).unwrap();
    }
}

#[test]
fn an_unwritable_region_reports_its_arc_error_and_leaves_the_session_usable() {
    for order in 0..8 {
        let path = book(&format!("shifted-diameter-{order}"), EMPTY);
        let mut client = Client::start(&path, &[]);
        let mut ends = [[10.0, 0.0], [-10.0, 0.0]];
        let mut diameter = [[10.0 - 0.8e-6, 0.0], [-10.0 - 0.8e-6, 0.0]];
        if order & 1 != 0 {
            ends.reverse();
        }
        if order & 2 != 0 {
            diameter.reverse();
        }
        let mut calls = [
            ("arc", json!({"center": [0, 0], "start": ends[0], "end": ends[1], "ccw": order & 1 == 0})),
            ("line", json!({"refs": diameter})),
        ];
        if order & 4 != 0 {
            calls.reverse();
        }
        for (row, args) in calls {
            client.draw(row, args);
        }

        let bytes = std::fs::read(&path).unwrap();
        let read = client.call("inspect", json!({"what": "items"})).unwrap();
        for (tool, row) in [("propose", "boundary"), ("measure", "area")] {
            let reply = client.request(
                "tools/call",
                json!({"name": tool, "arguments": {
                    "revision": read["revision"], "sheet": read["sheet"], "row": row, "args": {"at": [0, 5]}
                }}),
            );
            assert_eq!(outcome(&reply), Err("refused".into()));
            let error: Value = serde_json::from_str(reply["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
            let message = error["message"].as_str().unwrap();
            assert!(
                message.ends_with("the region loop fails at (-10.0000008, 0.0) because an arc end is off its circle"),
                "{message}"
            );
        }
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        client.draw("line", json!({"refs": [[40, 0], [42, 0]]}));
        client.close();
        assert_eq!(lines_on(&path), 3);
    }
}
