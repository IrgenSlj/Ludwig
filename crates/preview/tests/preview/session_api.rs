//! The preview API end to end on the pure-Rust kernel: revisions, dry runs,
//! stale rejection, undo/redo, meshes, save/reopen and the access checks.

use ludwig_engine::session::Session;
use ludwig_engine::{model::Document, persist};
use ludwig_preview::saved_file::OpenedFile;
use ludwig_preview::{Preview, Request};
use serde_json::{Value, json};

const PORT: u16 = 4567;

fn reopen(path: &std::path::Path) -> Document {
    persist::from_json(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn request(p: &Preview, method: &str, path: &str, body: Value) -> Request {
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    Request {
        method: method.into(),
        path: path.into(),
        query: query.into(),
        host: Some(format!("127.0.0.1:{PORT}")),
        token: Some(p.token().to_owned()),
        body: if body.is_null() { vec![] } else { serde_json::to_vec(&body).unwrap() },
    }
}

#[test]
fn edit_preview_undo_save_and_reopen() {
    let dir = std::env::temp_dir().join(format!("ludwig-preview-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let doc_path = dir.join("doc.ludwig.json");
    let session = Session::open(persist::frame_detail(), ludwig_geometry_truck::open().unwrap()).unwrap();
    let mut p = Preview::new(session, OpenedFile::open(&doc_path).unwrap(), PORT);
    let mut call = |method: &str, path: &str, body: Value| {
        let req = request(&p, method, path, body);
        let r = p.handle(&req);
        (r.status, r.value())
    };

    let (status, state) = call("GET", "/api/state", Value::Null);
    assert_eq!(status, 200);
    assert_eq!(state["revision"], 1);
    assert_eq!(state["document"]["instances"].as_array().unwrap().len(), 6);
    let part = state["document"]["parts"][0]["id"].as_u64().unwrap();
    let volume = state["parts"][0]["volume_mm3"].as_f64().unwrap();
    // Truck measures from a mesh; the exact value is 63457819.06421 mm³.
    assert!((volume - 63_457_819.064).abs() < 1_000.0, "{volume}");

    let (status, mesh) = call("GET", &format!("/api/mesh?part={part}"), Value::Null);
    assert_eq!(status, 200);
    let n = mesh["positions"].as_array().unwrap().len();
    assert!(n > 0 && n % 3 == 0 && mesh["normals"].as_array().unwrap().len() == n);
    assert!(mesh["edges"].as_array().unwrap().len() >= 12);

    // A dry run validates and reports but commits nothing.
    let grid = json!({"op": "set_array", "part": part, "columns": 2, "rows": 1, "pitch_mm": [1300, 0]});
    let (status, r) = call("POST", "/api/command", json!({"base_revision": 1, "command": grid, "dry_run": true}));
    assert_eq!((status, r["outcome"]["committed"].as_bool()), (200, Some(false)));
    assert_eq!(r["state"]["revision"], 1);

    let (status, r) = call("POST", "/api/command", json!({"base_revision": 1, "command": grid}));
    assert_eq!(status, 200);
    assert_eq!(r["state"]["revision"], 2);
    assert_eq!(r["outcome"]["rebuilt"], json!([]), "an array change rebuilds no geometry");
    assert_eq!(r["state"]["document"]["instances"].as_array().unwrap().len(), 2);

    // A proposal from an old revision is refused and changes nothing.
    let (status, r) = call("POST", "/api/command", json!({"base_revision": 1, "command": grid}));
    assert_eq!((status, r["error"]["code"].as_str()), (409, Some("stale_revision")));

    // A rejected value names the problem and leaves the revision alone.
    let deep = json!({"op": "set_depth", "part": part, "depth_mm": -5});
    let (status, r) = call("POST", "/api/command", json!({"base_revision": 2, "command": deep}));
    assert_eq!((status, r["error"]["code"].as_str()), (422, Some("non_positive_depth")));

    let (status, r) = call("POST", "/api/undo", json!({"base_revision": 2}));
    assert_eq!(status, 200);
    assert_eq!((r["state"]["revision"].as_u64(), r["state"]["can_redo"].as_bool()), (Some(3), Some(true)));
    assert_eq!(r["state"]["document"]["instances"].as_array().unwrap().len(), 6);
    let (status, r) = call("POST", "/api/redo", json!({"base_revision": 3}));
    assert_eq!((status, r["state"]["revision"].as_u64()), (200, Some(4)));
    assert_eq!(r["state"]["document"]["instances"].as_array().unwrap().len(), 2);

    // Truck has no plane section: the request names that, not a crash.
    let (status, r) = call("GET", "/api/section?axis=x&offset=600", Value::Null);
    assert_eq!((status, r["error"]["code"].as_str()), (422, Some("kernel_unsupported")));
    let (status, _) = call("GET", "/api/section?axis=w&offset=600", Value::Null);
    assert_eq!(status, 400);

    let (status, _) = call("POST", "/api/save", Value::Null);
    assert_eq!(status, 200);
    let reopened = reopen(&doc_path);
    assert_eq!(reopened.instances.len(), 2);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn api_needs_the_token_and_a_loopback_host() {
    let session =
        Session::open(ludwig_engine::model::Document::empty(), ludwig_geometry_truck::open().unwrap()).unwrap();
    let mut p = Preview::new(session, OpenedFile::open("unused.json".as_ref()).unwrap(), PORT);
    let good = request(&p, "GET", "/api/state", Value::Null);
    assert_eq!(p.handle(&good).status, 200);
    assert_eq!(p.handle(&Request { token: Some("nope".into()), ..good.clone() }).status, 403);
    assert_eq!(p.handle(&Request { host: Some(format!("evil.example:{PORT}")), ..good.clone() }).status, 403);
    // The page itself carries no data and needs no token.
    assert_eq!(p.handle(&Request { token: None, path: "/".into(), ..good }).status, 200);
}

#[test]
fn competing_first_saves_keep_the_winner_and_the_losers_edit() {
    let dir = std::env::temp_dir().join(format!("ludwig-preview-first-save-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("doc.ludwig.json");
    let new_preview = || {
        let session = Session::open(persist::frame_detail(), ludwig_geometry_truck::open().unwrap()).unwrap();
        Preview::new(session, OpenedFile::open(&path).unwrap(), PORT)
    };
    let resize = |p: &mut Preview, columns| {
        let state = p.handle(&request(p, "GET", "/api/state", Value::Null)).value();
        let body = json!({"base_revision": state["revision"], "command": {
            "op": "set_array", "part": state["document"]["parts"][0]["id"],
            "columns": columns, "rows": 1, "pitch_mm": [1300, 0]
        }});
        assert_eq!(p.handle(&request(p, "POST", "/api/command", body)).status, 200);
    };
    let start = std::sync::Barrier::new(2);
    let attempt = |columns| {
        let mut preview = new_preview();
        resize(&mut preview, columns);
        start.wait();
        let reply = preview.handle(&request(&preview, "POST", "/api/save", Value::Null));
        if reply.status == 200 {
            assert_eq!(preview.handle(&request(&preview, "POST", "/api/save", Value::Null)).status, 200);
        }
        let state = preview.handle(&request(&preview, "GET", "/api/state", Value::Null)).value();
        (reply, state)
    };
    let ((a, first), (b, second)) = std::thread::scope(|scope| {
        let other = scope.spawn(|| attempt(3));
        (attempt(2), other.join().unwrap())
    });
    let (saved, unsaved, conflict, state) = match (a.status, b.status) {
        (200, 409) => (2, 3, b, second),
        (409, 200) => (3, 2, a, first),
        statuses => panic!("expected one success and one conflict, got {statuses:?}"),
    };
    assert_eq!(conflict.value()["error"]["code"], "file_changed");
    assert_eq!(reopen(&path).instances.len(), saved);
    assert_eq!(state["document"]["instances"].as_array().unwrap().len(), unsaved);
    assert_eq!(state["can_undo"], true);
    let _ = std::fs::remove_dir_all(&dir);
}
