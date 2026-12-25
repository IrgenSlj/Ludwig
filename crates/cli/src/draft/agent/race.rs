//! A second native writer finishes a save while the direct host is asking for approval.

use super::*;
use ludwig_book::model::{Body, Book};
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

const DRAW_LINE: &str = include_str!("../../../../../fixtures/agent/draw-line.json");
const RETRY: &str = include_str!("../../../../../fixtures/agent/retry-stale-line.json");

struct SaveAtApproval<'a> {
    path: &'a str,
    lines: Vec<u8>,
    saved: bool,
}

impl Write for SaveAtApproval<'_> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.lines.extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if !self.saved {
            let last = self.lines.rsplit(|&byte| byte == b'\n').nth(1).unwrap();
            let event: Value = serde_json::from_slice(last).unwrap();
            if event["event"] == "approval" {
                let other: Task = serde_json::from_str(DRAW_LINE).unwrap();
                let code = with_book(self.path, |book| drive(book, other, Limits::default(), io::sink()))
                    .map_err(|why| io::Error::other(why.message))?;
                assert_eq!(code, ExitCode::SUCCESS);
                self.saved = true;
            }
        }
        Ok(())
    }
}

#[test]
fn a_stale_approval_reinspects_before_committing_beside_the_other_writer() {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("ludwig-agent-race-{}-{now}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let book = dir.join("book.json");
    fs::write(&book, r#"{"format":"ludwig.sketch/1","project":"p","sheets":[]}"#).unwrap();
    let mut out = SaveAtApproval { path: book.to_str().unwrap(), lines: Vec::new(), saved: false };
    let task: Task = serde_json::from_str(RETRY).unwrap();
    let code = with_book(out.path, |book| drive(book, task, Limits::default(), &mut out)).unwrap();
    let text = fs::read_to_string(&book).unwrap();
    fs::remove_dir_all(dir).unwrap();
    assert!(out.saved);
    assert_eq!(code, ExitCode::SUCCESS);
    let events: Vec<Value> =
        String::from_utf8(out.lines).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    let event = |id| events.iter().find(|event| event["id"] == id).unwrap();
    assert_eq!(event("line")["answer"]["refused"]["code"], "file_changed");
    assert_eq!(event("fresh-scope")["answer"]["record"]["rows"].as_array().unwrap().len(), 1);
    assert_eq!(event("fresh-line")["error"], false);
    let disk: Value = serde_json::from_str(&text).unwrap();
    let receipts = disk["ludwig_saved_commits"].as_array().unwrap();
    assert_eq!(receipts.len(), 2);
    assert_eq!(receipts[1]["revision"], event("fresh-line")["answer"]["revision"]);
    let stale = events.iter().find(|event| event["event"] == "approval").unwrap();
    assert!(receipts.iter().all(|receipt| receipt["proposal"] != stale["proposal"]));
    let reopened = Book::from_json(&text).unwrap();
    let items = &reopened.sheets[0].items;
    assert_eq!(items.len(), 2);
    for (item, y) in items.iter().zip([0.0, 1000.0]) {
        let Body::Path(line) = &item.body else { panic!("expected a line") };
        assert_eq!([line.path.start().x, line.path.start().y], [0.0, y]);
        assert_eq!([line.path.end().x, line.path.end().y], [3000.0, y]);
    }
}
