use ludwig_llm::{
    CHAT_PATH, ChatDecoder, Event, Failure, Input, Message, Part, Request, StopReason, ToolSpec, Usage, chat_error,
    encode_chat,
};
use serde_json::{Value, json};

const DRAWING: &[u8] = include_bytes!("../../../../fixtures/llm/chat-drawing.sse");
const CUT: &[u8] = include_bytes!("../../../../fixtures/llm/chat-cut.sse");

fn decode(chunks: &[&[u8]]) -> Vec<Event> {
    let mut decoder = ChatDecoder::new();
    let mut events = Vec::new();
    for chunk in chunks {
        decoder.push(chunk, &mut events);
    }
    decoder.finish(&mut events);
    decoder.push(DRAWING, &mut events);
    decoder.abort(&mut events);
    events
}

fn message(events: &[Event]) -> &Message {
    assert!(matches!(events.first(), Some(Event::Start)));
    assert_eq!(events.iter().filter(|event| matches!(event, Event::Done(_))).count(), 1);
    let Some(Event::Done(message)) = events.last() else { panic!("a single terminal event") };
    message
}

#[test]
fn every_byte_split_preserves_deltas_and_one_terminal_reply() {
    for bytes in [DRAWING, CUT] {
        let whole = decode(&[bytes]);
        for i in 0..=bytes.len() {
            assert_eq!(decode(&[&bytes[..i], &bytes[i..]]), whole, "split at byte {i}");
        }
        assert_eq!(decode(&bytes.chunks(1).collect::<Vec<_>>()), whole);
        message(&whole);
    }
    let events = decode(&[DRAWING]);
    let done = message(&events);
    assert_eq!(done.text(), "Tracé en cours.");
    assert_eq!(done.parts[0], Part::Thinking("Use millimetres.".into()));
    assert_eq!(done.stop, StopReason::ToolUse);
    assert_eq!(done.usage, Usage { input_tokens: Some(20), output_tokens: Some(12), cache_read_tokens: Some(5) });
    assert_eq!(done.failure, None);
    assert_eq!(
        done.parts[2],
        Part::ToolCall {
            id: "call-1".into(),
            name: "propose".into(),
            malformed: None,
            arguments: json!({"id":"line","args":{"refs":[[0,0],[3000,0]]}}),
        }
    );
    assert!(events.contains(&Event::ToolCallStart { index: 2, id: "call-1".into(), name: "propose".into() }));
    assert!(events.contains(&Event::ToolCallEnd { index: 2 }));
    let events = decode(&[CUT]);
    assert_eq!(message(&events).text(), "Drawing paused");
    assert_eq!(message(&events).failure, Some(Failure::Incomplete));
}

#[test]
fn abort_and_malformed_data_never_produce_a_successful_reply() {
    let mut decoder = ChatDecoder::new();
    let mut events = Vec::new();
    decoder.push(b"data: {\"choices\":[{\"delta\":{\"content\":\"Partial\"}}]}\r\n\r\n", &mut events);
    decoder.abort(&mut events);
    decoder.push(DRAWING, &mut events);
    decoder.finish(&mut events);
    assert_eq!(message(&events).text(), "Partial");
    assert_eq!(message(&events).stop, StopReason::Aborted);
    let events = decode(&[b"data: {broken}\n\n", DRAWING]);
    assert!(matches!(message(&events).failure, Some(Failure::Malformed(_))));
    assert!(message(&events).parts.is_empty());
}

#[test]
fn an_oversized_frame_fails_independently_of_chunking() {
    let mut bytes = vec![b'x'; 8 * 1024 * 1024 + 1];
    bytes.extend_from_slice(b"\n\ndata: [DONE]\n\n");
    let whole = decode(&[&bytes]);
    let fragmented = decode(&bytes.chunks(4096).collect::<Vec<_>>());
    assert_eq!(fragmented, whole);
    assert!(matches!(message(&whole).failure, Some(Failure::Malformed(_))));
}

#[test]
fn the_request_carries_provider_input_and_the_shared_tool_schema() {
    let schema = json!({"type":"object","properties":{},"additionalProperties":false});
    let body: Value = serde_json::from_slice(&encode_chat(&Request {
        model: "local".into(),
        system: Some("Draft using model millimetres.".into()),
        messages: vec![
            Input::User("Inspect this sheet".into()),
            Input::Assistant(vec![
                Part::Thinking("Private thoughts".into()),
                Part::ToolCall { id: "call-1".into(), name: "rows".into(), arguments: json!({}), malformed: None },
            ]),
            Input::ToolResult {
                call_id: "call-1".into(),
                name: "rows".into(),
                content: "line".into(),
                is_error: false,
            },
        ],
        tools: vec![ToolSpec { name: "rows".into(), description: "List commands".into(), parameters: schema.clone() }],
        max_tokens: Some(200),
        effort: Some("none"),
    }))
    .unwrap();
    assert_eq!(CHAT_PATH, "/chat/completions");
    assert_eq!(body["stream"], true);
    assert_eq!(body["reasoning_effort"], "none");
    assert_eq!(body["stream_options"]["include_usage"], true);
    assert_eq!(body["max_tokens"], 200);
    assert_eq!(body["tools"][0]["function"]["parameters"], schema);
    assert_eq!(body["messages"].as_array().unwrap().len(), 4);
    assert!(body["messages"][2]["content"].is_null());
    assert_eq!(body["messages"][2]["tool_calls"][0]["function"]["arguments"], "{}");
    assert_eq!(body["messages"][3]["tool_call_id"], "call-1");
    assert!(!body.to_string().contains("Private thoughts"));
}

#[test]
fn a_length_stop_preserves_two_calls_and_usage_for_the_loop_to_review() {
    let mut bytes = Vec::new();
    let mut send = |payload: Value| {
        bytes.extend_from_slice(format!("data: {payload}\r\n\r\n").as_bytes());
    };
    send(json!({"choices":[{"delta":{"tool_calls":[
        {"index":0,"id":"a","function":{"name":"propose","arguments":"{\"a\":"}},
        {"index":1,"id":"b","function":{"name":"inspect","arguments":"{\"b\":"}}
    ]}}]}));
    send(json!({"choices":[{"delta":{"tool_calls":[
        {"index":1,"function":{"arguments":"2}"}}, {"index":0,"function":{"arguments":"1}"}}
    ]},"finish_reason":"length"}]}));
    send(json!({"choices":[],"usage":{"completion_tokens":9}}));
    let events = decode(&[&bytes]);
    let done = message(&events);
    assert_eq!(done.stop, StopReason::Length);
    assert_eq!(done.usage.output_tokens, Some(9));
    assert_eq!(done.failure, None);
    assert_eq!(
        done.parts,
        [
            Part::ToolCall { id: "a".into(), name: "propose".into(), arguments: json!({"a":1}), malformed: None },
            Part::ToolCall { id: "b".into(), name: "inspect".into(), arguments: json!({"b":2}), malformed: None },
        ]
    );
}

#[test]
fn a_servers_message_is_repeated_up_to_a_kibibyte() {
    assert_eq!(chat_error(br#"{"error":{"message":"no such model","code":404}}"#), "no such model");
    assert_eq!(chat_error(br#"{"error":"no such model"}"#), "no such model");
    assert_eq!(chat_error(b" out of memory\n"), "out of memory");
    assert_eq!(chat_error(b""), "");
    let long = "é".repeat(700) + "!";
    let whole = "é".repeat(512);
    assert_eq!(chat_error(json!({ "error": long }).to_string().as_bytes()), whole);
    assert_eq!(chat_error(&long.as_bytes()[..1399]).len(), 1024);
    let events = decode(&[format!("data: {}\n\n", json!({ "error": { "message": long } })).as_bytes()]);
    let Some(Event::Done(done)) = events.last() else { panic!("a single terminal event") };
    assert_eq!(done.failure, Some(Failure::Server(whole)));
}

/// What servers send beside the documented stream, each read as its maker means it.
#[test]
fn the_ways_servers_differ_are_read_alike() {
    let tool = |id: &str, name: &str, arguments: Value| Part::ToolCall {
        id: id.into(),
        name: name.into(),
        arguments,
        malformed: None,
    };
    let calls = |calls: Value, stop: &str| json!({"choices":[{"delta":{"tool_calls":calls},"finish_reason":stop}]});
    let one = |id: &str, name: &str, arguments: &str| json!({"id":id,"function":{"name":name,"arguments":arguments}});
    let at = |index: u64, mut call: Value| {
        call["index"] = json!(index);
        call
    };
    let (a, b) = (one("a", "propose", r#"{"a":1}"#), one("b", "inspect", r#"{"b":2}"#));
    let both = vec![tool("a", "propose", json!({"a":1})), tool("b", "inspect", json!({"b":2}))];
    let said = |text: &str| json!({"error":null,"choices":[{"delta":{"content":text}}]});
    let stop = json!({"choices":[{"delta":{},"finish_reason":"stop"}]});
    let cases = [
        (
            "no [DONE] after a reason",
            vec![said("Hi"), stop.clone()],
            false,
            StopReason::Stop,
            vec![Part::Text("Hi".into())],
        ),
        ("calls without an index", vec![calls(json!([a, b]), "tool_calls")], true, StopReason::ToolUse, both.clone()),
        (
            "calls that share index 0",
            vec![calls(json!([at(0, a.clone()), at(0, b.clone())]), "tool_calls")],
            true,
            StopReason::ToolUse,
            both,
        ),
        ("a null error", vec![said("a"), said("b"), stop], true, StopReason::Stop, vec![Part::Text("ab".into())]),
        (
            "stop after a call",
            vec![calls(json!([a]), "stop")],
            true,
            StopReason::ToolUse,
            vec![tool("a", "propose", json!({"a":1}))],
        ),
        (
            "empty arguments",
            vec![calls(json!([one("a", "inspect", "")]), "tool_calls")],
            true,
            StopReason::ToolUse,
            vec![tool("a", "inspect", json!({}))],
        ),
    ];
    for (what, chunks, done, stop, parts) in cases {
        let mut bytes: String = chunks.iter().map(|chunk| format!("data: {chunk}\n\n")).collect();
        if done {
            bytes.push_str("data: [DONE]\n\n");
        }
        let events = decode(&[bytes.as_bytes()]);
        let read = message(&events);
        assert_eq!((read.stop, &read.failure, &read.parts), (stop, &None, &parts), "{what}");
    }
}
