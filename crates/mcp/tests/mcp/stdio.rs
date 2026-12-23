//! The stdio framing: an over-long line is skipped to its end, bytes that are not UTF-8 are a parse error, and the
//! connection goes on after both.

use ludwig_agent::pad::PadDocument;
use ludwig_mcp::{Approval, MAX_LINE, Server, serve};
use ludwig_sketchbook::pad::{Command, Config, Pad};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use serde_json::{Value, json};

fn answers(input: &[u8]) -> Vec<Value> {
    let catalogue = Catalogue::with(&ludwig_drafting::ENTRIES);
    let mut pad = Pad::new(Config { project: "test".into(), seed: 7, epoch_ms: 1.0e12, catalogue });
    pad.command(Command::Resize { width: 800.0, height: 600.0, from: None }).unwrap();
    let mut doc = PadDocument::new(&mut pad);
    let mut server = Server::new(&ludwig_drafting::ARGUMENTS, Approval::Checked);
    let mut output = Vec::new();
    serve(&mut server, &mut doc, input, &mut output).unwrap();
    let text = String::from_utf8(output).unwrap();
    assert!(text.ends_with('\n') || text.is_empty());
    text.lines().map(|line| serde_json::from_str(line).unwrap()).collect()
}

#[test]
fn lines_are_framed_with_a_bound() {
    let mut input = Vec::new();
    input.extend_from_slice(
        br#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25"}}"#,
    );
    input.extend_from_slice(b"\r\n\n");
    input.extend_from_slice(b"{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\",\"pad\":\"");
    input.resize(input.len() + MAX_LINE, b' ');
    input.extend_from_slice(b"\"}\n");
    input.extend_from_slice(b"{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"\xff\"}\n");
    input.extend_from_slice(br#"{"jsonrpc":"2.0","id":4,"method":"ping"}"#);
    let answers = answers(&input);
    assert_eq!(answers.len(), 4);
    assert_eq!(answers[0]["result"]["protocolVersion"], "2025-11-25");
    assert_eq!(
        answers[1],
        json!({"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"the message is too long"}})
    );
    assert_eq!(answers[2]["error"]["code"], -32700);
    assert_eq!(answers[3], json!({"jsonrpc":"2.0","id":4,"result":{}}));
}

#[test]
fn a_line_at_the_bound_is_read_whole() {
    let mut line = b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\",\"pad\":\"".to_vec();
    line.resize(MAX_LINE - 2, b' ');
    line.extend_from_slice(b"\"}");
    assert_eq!(line.len(), MAX_LINE);
    line.push(b'\n');
    assert_eq!(answers(&line), [json!({"jsonrpc":"2.0","id":1,"result":{}})]);
    assert!(answers(b"").is_empty());
}
