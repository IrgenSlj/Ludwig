//! A program that connects is named to the person, and hears what they write, in both kinds of version.

use ludwig_agent::port::{Document, Inspection, Measured, Proposed, Query, Refusal, Row, Scope};
use ludwig_mcp::{Approval, Server};
use serde_json::{Value, json};

/// A document in a window, where the person has written one thing.
#[derive(Default)]
struct Window {
    program: Option<String>,
    words: Vec<String>,
    said: Vec<String>,
}

fn none() -> Refusal {
    Refusal { code: "no_sheet", message: "none".into(), step: None }
}

impl Document for Window {
    fn rows(&self) -> Vec<Row> {
        Vec::new()
    }
    fn sheet(&self) -> String {
        String::new()
    }
    fn open(&mut self, _: &str) -> Result<(), Refusal> {
        Err(none())
    }
    fn inspect(&mut self, _: Query<'_>) -> Result<Inspection, Refusal> {
        Err(none())
    }
    fn measure(&mut self, _: &Scope, _: &str, _: &Value) -> Result<Measured, Refusal> {
        Err(none())
    }
    fn propose(&mut self, _: &Scope, _: &Value) -> Result<Proposed, Refusal> {
        Err(none())
    }
    fn commit(&mut self, _: &Scope, _: &str) -> Result<u64, Refusal> {
        Err(none())
    }
    fn called_by(&mut self, program: &str) {
        self.program = Some(program.to_owned());
    }
    fn person_says(&mut self) -> Vec<String> {
        std::mem::take(&mut self.words)
    }
    fn talk(&mut self, say: Option<&str>, _: &[String], _: &[String], _: bool) -> Result<bool, Refusal> {
        self.said.extend(say.map(str::to_owned));
        Ok(false)
    }
}

fn send(server: &mut Server, doc: &mut Window, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    serde_json::from_str(&server.handle(doc, &line).expect("a request is answered")).unwrap()
}

#[test]
fn a_program_is_named_and_hears_the_person() {
    let call = json!({"name": "talk", "arguments": {"say": "Done."}});
    let mut newer = call.clone();
    newer["_meta"] = json!({"io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientInfo": {"name": "draughty", "title": "Draughty"},
        "io.modelcontextprotocol/clientCapabilities": {}});
    for (params, name, begins) in [(call, "draughty", true), (newer, "Draughty", false)] {
        let mut server = Server::new(&ludwig_drafting::ARGUMENTS, Approval::Checked).beside_window().in_one();
        let mut doc = Window { words: vec!["wider".into()], ..Window::default() };
        if begins {
            let hello =
                json!({"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "draughty"}});
            let said = send(&mut server, &mut doc, "initialize", hello);
            assert!(said["result"]["instructions"].as_str().unwrap().contains("person_says"), "{said}");
        }
        let said = send(&mut server, &mut doc, "tools/call", params);
        assert_eq!(said["result"]["structuredContent"], json!({"person_says": ["wider"]}), "{said}");
        assert_eq!((doc.program.as_deref(), doc.said), (Some(name), vec!["Done.".to_owned()]));
    }
}
