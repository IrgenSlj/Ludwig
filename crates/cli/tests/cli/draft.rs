use std::io::{ErrorKind, Write};
use std::process::{Command, Output, Stdio};

use ludwig_book::file::{self, Part};
use ludwig_book::model::{Book, Strokes};
use serde_json::Value;

const BOOK: &str = include_str!("../../../book/tests/golden/book.json");

pub(crate) fn run(args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ludwig"))
        .arg("draft")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A program that refuses its options goes without reading the book.
    if let Err(why) = child.stdin.take().unwrap().write_all(input.as_bytes()) {
        assert_eq!(why.kind(), ErrorKind::BrokenPipe, "{why}");
    }
    child.wait_with_output().unwrap()
}

fn json(args: &[&str], input: &str) -> Value {
    let result = run(args, input);
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    serde_json::from_slice(&result.stdout).unwrap()
}

#[test]
fn the_cli_reads_native_books_and_reports_the_source_frame() {
    let book = Book::from_json(BOOK).unwrap();
    let normalized = run(&["normalize", "-"], BOOK);
    assert!(normalized.status.success());
    assert_eq!(String::from_utf8(normalized.stdout).unwrap(), format!("{}\n", book.to_json()));

    let sheets = json(&["sheets", "-"], BOOK);
    assert_eq!(sheets["format"], "ludwig.draft-sheets/1");
    assert_eq!(sheets["rows"][0]["anchor"]["scale"], 50.0);
    let sheet = book.sheets.iter().find(|s| !s.head.meta.deleted && s.live().next().is_some()).unwrap();
    let item = sheet.live().next().unwrap();
    let detail = json(&["item", "-", &sheet.head.meta.id, &item.meta.id], BOOK);
    assert_eq!(detail["sheet"]["id"], sheet.head.meta.id);
    assert_eq!(detail["item"], serde_json::from_str::<Value>(&ludwig_book::json::to_string(item)).unwrap());

    let invalid = run(&["normalize", "-"], r#"{"format":"ludwig.sketch/999","project":"p","sheets":[]}"#);
    assert_eq!(invalid.status.code(), Some(3));
    assert!(invalid.stdout.is_empty());
    assert!(String::from_utf8(invalid.stderr).unwrap().contains("expected ludwig.sketch/1"));
}

#[test]
fn issued_files_say_that_a_placed_vector_is_too_short_to_print() {
    let mut book: Value = serde_json::from_str(include_str!("../../../book/tests/golden/page-a4-book.json")).unwrap();
    let sheet = &mut book["sheets"][0];
    let id = sheet["head"]["meta"]["id"].as_str().unwrap().to_owned();
    let line = &mut sheet["items"][0];
    line["body"]["start"] = serde_json::json!([0, 0]);
    line["body"]["spans"][0]["to"] = serde_json::json!([1, 0]);
    line["place"] = serde_json::json!([0.0000005, 0.0, 209.999998, 297.0]);
    for kind in ["svg", "pdf"] {
        let issued = run(&[kind, "-", &id], &book.to_string());
        assert!(issued.status.success() && !issued.stdout.is_empty());
        let said = String::from_utf8_lossy(&issued.stderr);
        assert!(said.contains("too short to print at this scale: 1"), "{said}");
    }
}

#[test]
fn inspection_pages_live_items_and_discovery_lists_only_callable_rows() {
    let mut book = Book::from_json(BOOK).unwrap();
    let sheet = book.sheets.iter_mut().find(|s| !s.head.meta.deleted && s.live().next().is_some()).unwrap();
    let template = sheet.live().next().unwrap().clone();
    sheet.items = (0..203)
        .map(|n| {
            let mut item = template.clone();
            item.meta.id = format!("item-{n:03}");
            item.meta.deleted = n == 30;
            item
        })
        .collect();
    let sheet = sheet.head.meta.id.clone();
    let input = book.to_json();
    let first = json(&["items", "-", &sheet], &input);
    let tail = json(&["items", "-", &sheet, "200"], &input);
    assert_eq!(first["rows"].as_array().unwrap().len(), 200);
    assert_eq!(first["next_offset"], 200);
    assert_eq!(first["rows"][199]["id"], "item-200");
    assert_eq!(tail["rows"].as_array().unwrap().len(), 2);
    assert_eq!(tail["rows"][0]["id"], "item-201");
    assert!(tail["next_offset"].is_null());
    let deleted = run(&["item", "-", &sheet, "item-030"], &input);
    assert_eq!(deleted.status.code(), Some(1));
    assert!(deleted.stdout.is_empty());

    let mut solid: Value = serde_json::from_str(&input).unwrap();
    let part = |id: &str, deleted: bool| {
        serde_json::json!({"meta": {"id": id, "version": 1, "nonce": 1, "deleted": deleted, "order": "V", "at_ms": 0},
            "name": "Frame", "of": sheet, "outline": "item-00", "depth": 90, "places": []})
    };
    solid["parts"] = serde_json::json!([part("a", false), part("b", true)]);
    let parts = json(&["parts", "-"], &solid.to_string());
    let row =
        serde_json::json!({"id": "a", "name": "Frame", "of": sheet, "outline": "item-00", "depth": 90.0, "places": []});
    assert_eq!((&parts["format"], &parts["rows"]), (&"ludwig.draft-parts/1".into(), &serde_json::json!([row])));
    let meta = |id: &str, deleted: bool| {
        let mut meta = part(id, deleted)["meta"].take();
        meta["id"] = id.into();
        meta
    };
    let walls = |id: &str, gone: bool| serde_json::json!({"meta": meta(id, gone), "name": "Walls", "weight": 50});
    solid["layers"] = serde_json::json!([walls("l1", false), walls("l2", true)]);
    let layers = json(&["layers", "-"], &solid.to_string());
    let row = serde_json::json!({"id": "l1", "name": "Walls", "weight": 50});
    assert_eq!((&layers["format"], &layers["rows"]), (&"ludwig.draft-layers/1".into(), &serde_json::json!([row])));

    let caps = json(&["capabilities"], "");
    assert_eq!(caps["format"], "ludwig.draft-capabilities/1");
    let callable = caps["callable"].as_array().unwrap();
    for id in [
        "line",
        "polyline",
        "circle",
        "arc",
        "ellipse",
        "smooth_curve",
        "rectangle",
        "polygon",
        "trim",
        "extend",
        "fillet",
        "chamfer",
        "offset",
        "move_edge",
        "move",
        "copy",
        "rotate",
        "mirror",
        "scale",
        "array",
        "hatch",
        "text",
        "new_figure",
        "import_dxf",
        "place_view",
        "extrude",
    ] {
        assert!(callable.iter().any(|name| name == id));
    }
    assert!(callable.iter().all(|id| id != "watercolour"));
    let rows = caps["rows"].as_array().unwrap();
    assert_eq!(rows.len(), callable.len());
    for (row, id) in rows.iter().zip(callable) {
        assert_eq!(&row["id"], id);
        assert!(row["name"].is_string());
        assert!(row["example"].is_object());
    }
    assert_eq!(
        caps["reference_kinds"],
        serde_json::json!([
            "end",
            "intersection",
            "middle",
            "centre",
            "quadrant",
            "perpendicular",
            "tangent",
            "nearest",
            "guides",
            "guide_curve",
            "along"
        ])
    );
}

#[test]
fn the_loopback_server_shares_cli_results_and_requires_session_access() {
    use std::io::{BufRead, BufReader, Read};
    use std::net::TcpStream;
    use std::process::Child;
    use std::time::Duration;

    struct Server(Child);
    impl Drop for Server {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    let mut server = Server(
        Command::new(env!("CARGO_BIN_EXE_ludwig"))
            .args(["draft", "serve", concat!(env!("CARGO_MANIFEST_DIR"), "/../book/tests/golden/book.json")])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut ready = String::new();
    BufReader::new(server.0.stderr.take().unwrap()).read_line(&mut ready).unwrap();
    let (address, token) = ready.trim().strip_prefix("http://").unwrap().split_once("/#").unwrap();

    let request = |method, path, host, token, body: &str| {
        let mut tcp = TcpStream::connect(address).unwrap();
        tcp.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        write!(
            tcp,
            "{method} {path} HTTP/1.1\r\nHost: {host}\r\nX-Ludwig-Session: {token}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut reply = String::new();
        tcp.read_to_string(&mut reply).unwrap();
        let (head, body) = reply.split_once("\r\n\r\n").unwrap();
        let status: u16 = head.split_ascii_whitespace().nth(1).unwrap().parse().unwrap();
        (status, body.to_owned())
    };
    let capabilities = "/api/draft/capabilities";
    assert_eq!(request("GET", capabilities, address, "wrong", "").0, 403);
    assert_eq!(request("GET", capabilities, "example.test", token, "").0, 403);
    let (status, body) = request("GET", capabilities, address, token, "");
    assert_eq!(status, 200);
    assert_eq!(body, String::from_utf8(run(&["capabilities"], "").stdout).unwrap().trim_end());

    let inspect = "/api/draft/inspect";
    let (status, body) = request("POST", inspect, address, token, r#"{"kind":"sheets"}"#);
    assert_eq!(status, 200);
    assert_eq!(body, String::from_utf8(run(&["sheets", "-"], BOOK).stdout).unwrap().trim_end());
    let (status, body) = request("POST", inspect, address, token, r#"{"kind":"items","sheet":"p1","offset":1}"#);
    assert_eq!(status, 200);
    assert_eq!(body, String::from_utf8(run(&["items", "-", "p1", "1"], BOOK).stdout).unwrap().trim_end());
    assert_eq!(request("POST", inspect, address, token, r#"{"kind":"sheets","offset":-1}"#).0, 400);
    assert_eq!(request("POST", inspect, address, token, r#"{"kind":"items","sheet":"missing"}"#).0, 404);
    assert_eq!(request("POST", "/api/draft/commit", address, token, "{}").0, 404);
}

#[test]
fn the_cli_writes_a_paper_sheet_as_its_svg_and_its_pdf_byte_for_byte() {
    let golden =
        |name: &str| std::fs::read_to_string(format!("{}/../book/tests/golden/{name}", env!("CARGO_MANIFEST_DIR")));
    let (book, want) = (golden("page-a4-book.json").unwrap(), golden("page-a4.svg").unwrap());
    let out = run(&["svg", "-", "s"], &book);
    assert!(out.status.success() && out.stderr.is_empty(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(out.stdout == want.as_bytes(), "the CLI's SVG is not the page's");
    let pdf = run(&["pdf", "-", "s"], &book);
    assert!(pdf.status.success() && pdf.stderr.is_empty(), "{}", String::from_utf8_lossy(&pdf.stderr));
    assert!(pdf.stdout == golden("page-a4.pdf").unwrap().as_bytes(), "the CLI's PDF is not the page's");

    let missing = run(&["svg", "-", "gone"], &book);
    assert_eq!(missing.status.code(), Some(1));
    assert!(missing.stdout.is_empty() && String::from_utf8(missing.stderr).unwrap().contains("no live sheet \"gone\""));
    let sheets = Book::from_json(BOOK).unwrap().sheets;
    let svg = |i: usize| run(&["svg", "-", &sheets[i].head.meta.id], BOOK);
    let (paper, view, no_size) = (svg(0), svg(1), svg(5));
    let say = |o: &Output| String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(paper.status.success() && paper.stdout.starts_with(b"<?xml"));
    assert_eq!(say(&paper), "left out (no ink on paper yet): j k\n", "a note and a picture named");
    assert!(view.status.code() == Some(1) && view.stdout.is_empty() && say(&view).contains("not on paper"));
    assert!(no_size.status.code() == Some(1) && say(&no_size).contains("no paper size"));
    let pdf = run(&["pdf", "-", &sheets[1].head.meta.id], BOOK);
    assert!(pdf.status.code() == Some(1) && pdf.stdout.is_empty() && say(&pdf).contains("not on paper"));
}

#[test]
fn the_cli_writes_a_figure_and_a_page_as_dxf_and_names_what_is_lost() {
    let mut book: Value = serde_json::from_str(BOOK).unwrap();
    let sheets = book["sheets"].as_array().unwrap();
    let at =
        sheets.iter().position(|s| s["head"]["anchor"]["view"].is_string() && s["head"]["meta"]["deleted"] != true);
    let at = at.expect("the golden book has a figure");
    let id = sheets[at]["head"]["meta"]["id"].as_str().unwrap().to_owned();
    let [paper, no_size] = [0, 5].map(|i| sheets[i]["head"]["meta"]["id"].as_str().unwrap().to_owned());
    let page: Value = serde_json::from_str(include_str!("../../../book/tests/golden/page-a4-book.json")).unwrap();
    // Six paths, a line in ink and a dimension.
    book["sheets"][at]["items"] = page["sheets"][0]["items"].clone();
    let out = run(&["dxf", "-", &id], &book.to_string());
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.starts_with("0\nSECTION\n2\nHEADER\n") && text.ends_with("0\nEOF\n"));
    assert_eq!(text.lines().filter(|l| ["LWPOLYLINE", "CIRCLE"].contains(l)).count(), 6);
    let lost = String::from_utf8(out.stderr).unwrap();
    assert_eq!(lost, "lost: a dimension, kept as its lines and its number: d\nlost: ink: hand\n");

    let page = run(&["dxf", "-", &paper], &book.to_string());
    assert!(page.status.success() && String::from_utf8_lossy(&page.stdout).contains("AcDbViewport"));
    assert!(String::from_utf8(page.stderr).unwrap().contains("lost: ink: a c d e f g\n"));

    let refused = run(&["dxf", "-", &no_size], &book.to_string());
    assert!(refused.status.code() == Some(1) && refused.stdout.is_empty());
    assert!(String::from_utf8(refused.stderr).unwrap().contains("no paper size"));
}

#[test]
fn the_cli_writes_what_a_laser_is_to_do() {
    let mut book: Value = serde_json::from_str(include_str!("../../../book/tests/golden/page-a4-book.json")).unwrap();
    let id = book["sheets"][0]["head"]["meta"]["id"].as_str().unwrap().to_owned();
    let none = run(&["laser", "-", &id], &book.to_string());
    assert!(none.status.code() == Some(1) && String::from_utf8_lossy(&none.stderr).contains("nothing on this sheet"));
    for item in book["sheets"][0]["items"].as_array_mut().unwrap() {
        for (name, job) in [("circle", "cut"), ("line", "score"), ("box", "engrave")] {
            if item["meta"]["id"] == name {
                item["burn"] = job.into();
            }
        }
    }
    let made = |beam: &[&str]| run(&[&["laser", "-", &id], beam].concat(), &book.to_string());
    let (usual, wide) = (made(&[]), made(&["--beam", "0.4"]));
    assert!(usual.status.success() && wide.status.success(), "{}", String::from_utf8_lossy(&usual.stderr));
    let text = String::from_utf8(usual.stdout.clone()).unwrap();
    let at = ["Engrave", "Score", "Cut"].map(|layer| text.rfind(&format!("\n8\n{layer}\n")).expect(layer));
    assert!(at.is_sorted(), "in the order they are burnt: {at:?}");
    assert!(usual.stdout != wide.stdout, "the circle is cut by the beam's width");
    assert_eq!(usual.stdout, made(&["--beam", "0.2"]).stdout, "a beam of 0.2 mm where none is said");
    assert_eq!(made(&["--beam", "wide"]).status.code(), Some(2));
}

/// More than a pipe holds, so the program has always gone before all of it is written.
#[test]
fn a_wrong_option_is_refused_without_waiting_for_the_book() {
    let refused = run(&["laser", "-", "page", "--beam", "wide"], &" ".repeat(1 << 20));
    assert_eq!(refused.status.code(), Some(2), "{}", String::from_utf8_lossy(&refused.stderr));
}

/// Out as DXF and in again: the same curves at true size, on a figure of the saved book, with its losses told.
#[test]
fn the_cli_reads_a_dxf_file_into_a_saved_book() {
    let dir = std::env::temp_dir().join(format!("ludwig-import-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let at = |name: &str| dir.join(name).to_str().unwrap().to_owned();
    let (book, file, bare) = (at("book.json"), at("Site plan.dxf"), at("bare.dxf"));
    std::fs::write(&book, BOOK).unwrap();
    let bytes = include_bytes!("../../../book/tests/golden/figure.dxf");
    let golden = &ludwig_book::dxf::read::text(bytes);
    std::fs::write(&file, bytes).unwrap();
    std::fs::write(&bare, golden.replace("$INSUNITS", "$NOTUNITS")).unwrap();

    let refused = run(&["import", &book, &bare], "");
    let why = String::from_utf8(refused.stderr).unwrap();
    assert!(refused.status.code() == Some(1) && refused.stdout.is_empty(), "{why}");
    assert!(why.contains("does not state its unit") && why.contains("--unit"), "{why}");
    assert_eq!(std::fs::read_to_string(&book).unwrap(), BOOK, "a refusal leaves the book as it was");

    let made = run(&["import", &book, &file], "");
    let said = String::from_utf8(made.stderr).unwrap();
    assert!(made.status.success(), "{said}");
    assert!(said.contains("makes the drawing Site plan with "), "{said}");
    let id = String::from_utf8(made.stdout).unwrap().trim().to_owned();
    let again = run(&["dxf", &book, &id], "");
    assert!(again.status.success());
    let curves = |text: &str| {
        let of = |kind: &str| text.matches(&format!("\n0\n{kind}\n")).count();
        [of("LINE") + of("LWPOLYLINE"), of("CIRCLE"), of("TEXT")]
    };
    let again = ludwig_book::dxf::read::text(&again.stdout);
    assert!(curves(golden).iter().all(|&n| n > 0), "{:?}", curves(golden));
    assert!(!said.contains("not read"), "what we write, we read: {said}");
    assert_eq!(curves(&again), curves(golden));

    let named = run(&["import", &book, &bare, "--unit", "m", "--name", "Big"], "");
    assert!(String::from_utf8(named.stderr).unwrap().contains("makes the drawing Big with "));

    // A weight the file leaves open is asked for by colour, and answered the same way.
    std::fs::write(&bare, "0 SECTION 2 ENTITIES 0 LINE 62 1 10 0 20 0 11 9 21 0 0 ENDSEC 0 EOF".replace(' ', "\n"))
        .unwrap();
    let weighed = |more: &[&str]| run(&[&["import", &book, &bare, "--unit", "m"], more].concat(), "");
    let said = String::from_utf8(weighed(&[]).stderr).unwrap();
    assert!(said.contains("by colour: #ff0000 0.25 mm (1)"), "{said}");
    let said = String::from_utf8(weighed(&["--weight", "#ff0000=50"]).stderr).unwrap();
    assert!(said.contains("by colour: #ff0000 0.50 mm (1)"), "{said}");
    let wrong = weighed(&["--weight", "red"]);
    assert_eq!(wrong.status.code(), Some(2), "{}", String::from_utf8_lossy(&wrong.stderr));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A drawing made and drawn on from the terminal, one command at a time, by the rows an agent calls.
/// O11: a command on a `.mies` file keeps its picture and a part of a program that is not here; one on a text leaves a text.
#[test]
fn a_command_keeps_what_stands_beside_the_book() {
    let dir = std::env::temp_dir().join(format!("ludwig-beside-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let line = r#"{"refs":[[10,20],[40,60]]}"#;
    let path = |name: &str| dir.join(name).to_str().unwrap().to_owned();
    let mies = path("house.mies");
    assert!(run(&["new", &mies], "").status.success());
    let bytes = std::fs::read(&mies).unwrap();
    let mut file = file::read(&bytes).unwrap();
    file.parts.push(Part::picture("image/png", b"a picture"[..].into()));
    file.parts.push(Part {
        name: "model/energy.bin".into(),
        kind: "application/x-energy".into(),
        bytes: [0, 255][..].into(),
    });
    let parts = file.parts.clone();
    std::fs::write(&mies, file.write().unwrap()).unwrap();
    for n in 1..=2 {
        json(&["call", &mies, "line", line], "");
        let bytes = std::fs::read(&mies).unwrap();
        let now = file::read(&bytes).unwrap();
        assert!(parts.iter().all(|p| now.parts.contains(p)), "command {n}: {:?}", now.parts);
        let saves = now.parts.iter().find(|p| p.name == "host/saves.json").unwrap();
        let saves: Value = serde_json::from_slice(&saves.bytes).unwrap();
        assert_eq!(saves.as_array().unwrap().len(), n, "{saves}");
        assert_eq!(Book::from_json(&now.book).unwrap().sheets[0].items.len(), n);
    }

    let text = path("house.json");
    assert!(run(&["new", &text], "").status.success());
    json(&["call", &text, "line", line], "");
    let saved: Value = serde_json::from_slice(&std::fs::read(&text).unwrap()).unwrap();
    assert_eq!(saved["ludwig_saved_commits"].as_array().unwrap().len(), 1);
    std::fs::remove_dir_all(dir).unwrap();
}

/// O11: a new drawing with no ending to its name is Ludwig's own file; one that says its ending keeps it.
#[test]
fn a_new_drawing_is_a_mies_file() {
    let dir = std::env::temp_dir().join(format!("ludwig-mies-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (asked, made) in [("house", "house.mies"), ("barn.mies", "barn.mies"), ("shed.json", "shed.json")] {
        let out = run(&["new", dir.join(asked).to_str().unwrap()], "");
        let told = String::from_utf8(out.stderr).unwrap();
        assert!(out.status.success() && told.contains("house.mies") == (asked == "house"), "{asked}: {told}");
        let sheets = json(&["sheets", dir.join(made).to_str().unwrap()], "");
        assert_eq!(sheets["rows"].as_array().unwrap().len(), 1, "{made}: {sheets}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_cli_makes_a_book_and_runs_one_command_on_it() {
    let dir = std::env::temp_dir().join(format!("ludwig-call-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let book = dir.join("new.json").to_str().unwrap().to_owned();
    let saved = || std::fs::read_to_string(&book).unwrap();
    let refused = |args: &[&str]| {
        let before = saved();
        let out = run(args, "y\n");
        // A call's refusal is data as well: tests/cli/refusals.rs.
        let data = out.stdout.starts_with(b"{\"refused\":");
        assert!(!out.status.success() && data == (args[0] == "call") && saved() == before, "{args:?}");
        String::from_utf8(out.stderr).unwrap()
    };
    let made = run(&["new", &book], "");
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    let sheet = String::from_utf8(made.stdout).unwrap().trim().to_owned();
    assert!(refused(&["new", &book]).contains("there already"));
    // It begins as the page's: one view that every project has, and nothing on it (V573).
    let begun = json(&["sheets", &book], "");
    assert_eq!(begun["rows"].as_array().map(Vec::len), Some(1), "{begun}");
    assert_eq!(
        (&begun["rows"][0]["name"], &begun["rows"][0]["id"]),
        (&"Top".into(), &sheet.as_str().into()),
        "{begun}"
    );

    let line = r#"{"refs":[[10,20],[40,60]]}"#;
    let drawn = json(&["call", &book, "line", line, "--checks", r#"[{"item":0,"length":50}]"#], "");
    let id = drawn["made"][0]["id"].as_str().unwrap_or_else(|| panic!("{drawn}")).to_owned();
    let items = json(&["items", &book, &sheet], "");
    assert_eq!(items["rows"][0]["id"], id.as_str(), "{items}");
    let figure = json(&["call", &book, "new_figure", r#"{"name":"Plan"}"#], "");
    let on = figure["figures"][0]["id"].as_str().unwrap_or_else(|| panic!("{figure}")).to_owned();
    json(&["call", &book, "layer", r#"{"layer":"Walls"}"#], "");
    json(&["call", &book, "rectangle", r#"{"corners":[[0,0],[4000,3000]]}"#, "--sheet", &on, "--layer", "Walls"], "");
    let area = json(&["call", &book, "area", r#"{"at":[100,100]}"#, "--sheet", &on], "");
    assert!(area.to_string().contains("12000000"), "{area}");

    let then = r#"[{"row":"extrude","args":{"outline":"step:0","depth":20}}]"#;
    let square = r#"{"corners":[[0,0],[40,30]]}"#;
    let plate = json(&["call", &book, "rectangle", square, "--sheet", &on, "--then", then], "");
    assert_eq!(plate["parts"][0]["outline"], plate["made"][0]["id"], "{plate}");
    let wrong = refused(&["call", &book, "rectangle", square, "--sheet", &on, "--then", r#"[{"id":"extrude"}]"#]);
    assert!(wrong.contains("--then wants"), "{wrong}");

    assert!(refused(&["call", &book, "lines", line]).contains("draft capabilities"));
    assert!(refused(&["call", &book, "line", "{refs"]).contains("no JSON"));
    let short = refused(&["call", &book, "line", line, "--checks", r#"[{"item":0,"length":49}]"#]);
    assert!(short.contains("check is not met"), "{short}");
    // A yes that is piped in is no person's.
    let gone = refused(&["call", &book, "delete", &format!(r#"{{"items":["{id}"]}}"#), "--sheet", &sheet]);
    assert!(gone.contains("a person has to say yes"), "{gone}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// With no window a figure's lines are as wide as its usual scale asks, 1:50, or the scale it has on a page. They were drawn
/// for 1:1 before 2026-12-30, hairs on a house.
#[test]
fn a_figure_drawn_with_no_window_has_the_lines_of_its_scale() {
    let dir = std::env::temp_dir().join(format!("ludwig-nib-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let book = dir.join("new.json").to_str().unwrap().to_owned();
    assert!(run(&["new", &book], "").status.success());
    let figure = |name: &str| {
        let made = json(&["call", &book, "new_figure", &format!(r#"{{"name":"{name}"}}"#)], "");
        made["figures"][0]["id"].as_str().unwrap_or_else(|| panic!("{made}")).to_owned()
    };
    let drawn_for = |on: &str| {
        json(&["call", &book, "rectangle", r#"{"corners":[[0,0],[4000,3000]]}"#, "--sheet", on], "");
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(&book).unwrap()).unwrap();
        let sheet = saved["sheets"].as_array().unwrap().iter().find(|s| s["head"]["meta"]["id"] == on).unwrap();
        (sheet["items"][0]["body"]["scale"].as_f64().unwrap() / (25.4 / 96.0)).round()
    };
    let (under, top) = (figure("Under"), figure("Top"));
    assert_eq!([&top, &under].map(|on| drawn_for(on)), [50.0, 50.0]);
    let placed = figure("Placed");
    let view = format!(r#"{{"figure":"{placed}","scale":20,"middle":[100,100]}}"#);
    json(&["call", &book, "new_sheet", r#"{"name":"Page"}"#], ""); // a new project has views alone, and no page
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(&book).unwrap()).unwrap();
    let page = saved["sheets"].as_array().unwrap().iter().find(|s| s["head"]["name"] == "Page").unwrap();
    json(&["call", &book, "place_view", &view, "--sheet", page["head"]["meta"]["id"].as_str().unwrap()], "");
    assert_eq!(drawn_for(&placed), 20.0);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The command line takes a row's arguments as an agent's call does: a field the row does not know was passed over before
/// 2026-12-25, so a line asked to be copied was moved.
#[test]
fn a_call_with_a_field_the_row_does_not_know_is_refused() {
    let book = std::env::temp_dir().join(format!("ludwig-stray-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&book);
    let path = book.to_str().unwrap();
    assert!(run(&["new", path], "").status.success());
    let made = json(&["call", path, "line", r#"{"refs": [[0, 0], [100, 0]]}"#], "");
    let line = made["made"][0]["id"].as_str().unwrap();
    let before = std::fs::read(&book).unwrap();
    let copy = format!(r#"{{"items": ["{line}"], "base": [0, 0], "target": [10, 0], "copy": true}}"#);
    let first = r#"{"refs": [[0, 50], [100, 50]]}"#;
    let then = format!(r#"[{{"row": "move", "args": {copy}}}]"#);
    for (args, at) in [
        (vec!["call", path, "move", &copy], "args.copy"),
        (vec!["call", path, "line", first, "--then", &then], "then[0].args.copy"),
    ] {
        let out = run(&args, "");
        let said = String::from_utf8(out.stderr).unwrap();
        assert!(!out.status.success() && said.contains(&format!("unknown argument `{at}`")), "{said}");
        assert!(std::fs::read(&book).unwrap() == before, "nothing is saved");
    }
}

/// An answer too long to read tells the first and how many there are; it is no reason to refuse the step.
#[test]
fn a_call_that_makes_a_thousand_things_is_answered_in_short() {
    let book = std::env::temp_dir().join(format!("ludwig-many-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&book);
    let path = book.to_str().unwrap();
    assert!(run(&["new", path], "").status.success());
    let made = json(&["call", path, "circle", r#"{"center": [0, 0], "radius": 5}"#], "");
    let circle = made["made"][0]["id"].as_str().unwrap();
    let array = format!(r#"{{"items": ["{circle}"], "columns": 40, "rows": 40, "spacing": [20, 20]}}"#);
    let made = json(&["call", path, "array", &array], "");
    assert_eq!((made["made"].as_array().unwrap().len(), &made["made_count"]), (200, &serde_json::json!(1599)));
}

/// A packed copy is small and has all that the book has; what is drawn in it is saved packed, and it is unpacked when asked for.
#[test]
fn a_packed_copy_stays_packed_until_it_is_unpacked() {
    let dir = std::env::temp_dir().join(format!("ludwig-packed-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let at = |name: &str| dir.join(name).to_str().unwrap().to_owned();
    let [plain, small, back] = ["Plain.mies", "small.json", "back.mies"].map(at);
    std::fs::write(at("book.json"), BOOK).unwrap();
    let done = |args: &[&str]| {
        let made = run(args, "");
        assert!(made.status.success(), "{args:?}: {}", String::from_utf8_lossy(&made.stderr));
    };
    done(&["unpack", &at("book.json"), &plain]);
    done(&["pack", &plain, &small]);
    let of = |path: &str| std::fs::read(path).unwrap();
    assert!(of(&small).len() * 2 < of(&plain).len());
    done(&["unpack", &small, &back]);
    let book = |path: &str| Book::from_json(&file::read(&of(path)).unwrap().book).unwrap();
    assert_eq!((book(&plain).strokes, book(&back).strokes), (Strokes::Listed, Strokes::Steps));
    assert!(Book { strokes: Strokes::Listed, ..book(&back) } == book(&plain));

    done(&["call", &small, "circle", r#"{"center": [0, 0], "radius": 5}"#]);
    let bytes = of(&small);
    let file = file::read(&bytes).unwrap();
    assert!(file.packed && file.book.len() > BOOK.len() && file.parts.iter().any(|p| p.name == "host/saves.json"));
    assert_eq!(run(&["pack", &plain, &small], "").status.code(), Some(3), "a file that is there is not written over");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// One line is deleted in it: the copy has it no more, the book keeps it, and a file that is there is not written over.
#[test]
fn a_clean_copy_leaves_the_book_as_it_is() {
    let dir = std::env::temp_dir().join(format!("ludwig-clean-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let at = |name: &str| dir.join(name).to_str().unwrap().to_owned();
    let (book, copy) = (at("book.json"), at("Copy.mies"));
    let mut all = Book::from_json(BOOK).unwrap();
    let gone = all.sheets.iter().flat_map(|s| &s.items).filter(|i| i.meta.deleted).count();
    all.sheets.iter_mut().flat_map(|s| &mut s.items).rfind(|i| !i.meta.deleted).unwrap().meta.deleted = true;
    let text = all.to_json();
    std::fs::write(&book, &text).unwrap();

    let made = run(&["clean", &book, &copy], "");
    let said = String::from_utf8(made.stderr).unwrap();
    assert!(made.status.success() && said.starts_with("Left out: "), "{said}");
    let bytes = std::fs::read(&copy).unwrap();
    let read = Book::from_json(&file::read(&bytes).unwrap().book).unwrap();
    let count = |book: &Book| book.sheets.iter().map(|s| s.items.len()).sum::<usize>();
    assert!(count(&read) < count(&all) && count(&all) - count(&read) <= gone + 1);
    assert_eq!(std::fs::read_to_string(&book).unwrap(), text);

    let again = run(&["clean", &book, &copy], "");
    assert!(String::from_utf8(again.stderr).unwrap().contains("is there already"));
    assert_eq!(std::fs::read(&copy).unwrap(), bytes);
    std::fs::remove_dir_all(&dir).unwrap();
}
