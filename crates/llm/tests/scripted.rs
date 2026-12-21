use ludwig_llm::{Event, Failure, Message, Part, Request, Script, ScriptedModel, StopReason, Usage};
use serde_json::json;

fn reply(events: &[Event]) -> &Message {
    assert!(matches!(events.first(), Some(Event::Start)));
    assert_eq!(events.iter().filter(|event| matches!(event, Event::Done(_))).count(), 1);
    let Some(Event::Done(message)) = events.last() else { panic!("the reply ends once") };
    message
}

#[test]
fn a_script_emits_the_same_reply_at_every_character_chunk_size() {
    let script = Script {
        parts: vec![
            Part::Thinking("Use the drawing's units".into()),
            Part::Text("Ligne de 3 m →".into()),
            Part::ToolCall {
                id: "call-1".into(),
                name: "propose".into(),
                arguments: json!({"id":"line","args":{"length":3000}}),
                malformed: None,
            },
        ],
        stop: StopReason::ToolUse,
        usage: Usage { input_tokens: Some(50), output_tokens: Some(20), cache_read_tokens: Some(10) },
        cut: false,
    };
    let request = Request { model: "scripted".into(), ..Request::default() };
    for size in 1..=16 {
        let mut model = ScriptedModel::new([script.clone()]).with_chunk_size(size);
        let events = model.respond(&request);
        assert_eq!(model.requests(), std::slice::from_ref(&request));
        assert_eq!(reply(&events).parts, script.parts);
        assert_eq!(reply(&events).stop, script.stop);
        assert_eq!(reply(&events).usage, script.usage);
        assert_eq!(reply(&events).failure, None);
        let text: String = events
            .iter()
            .filter_map(|event| match event {
                Event::Text { index: 1, delta } => Some(delta.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(text, "Ligne de 3 m →");
        let arguments: String = events
            .iter()
            .filter_map(|event| match event {
                Event::ToolCallDelta { index: 2, delta } => Some(delta.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&arguments).unwrap(),
            json!({"id":"line","args":{"length":3000}})
        );
        assert!(events.contains(&Event::ToolCallStart { index: 2, id: "call-1".into(), name: "propose".into() }));
        assert!(events.contains(&Event::ToolCallEnd { index: 2 }));
    }
}

#[test]
fn a_cut_script_ends_with_the_raw_malformed_arguments_and_a_failure() {
    let raw = "{\"proposal\":".to_owned();
    let mut model = ScriptedModel::new([Script {
        parts: vec![Part::ToolCall {
            id: "call-2".into(),
            name: "commit".into(),
            arguments: json!({}),
            malformed: Some(raw.clone()),
        }],
        stop: StopReason::ToolUse,
        usage: Usage::default(),
        cut: true,
    }]);
    let events = model.respond(&Request::default());
    assert_eq!(reply(&events).stop, StopReason::Error);
    assert_eq!(reply(&events).failure, Some(Failure::Incomplete));
    assert!(matches!(reply(&events).parts.as_slice(), [Part::ToolCall { malformed: Some(got), .. }] if got == &raw));
    assert!(events.contains(&Event::ToolCallEnd { index: 0 }));
    let exhausted = model.respond(&Request::default());
    assert!(matches!(reply(&exhausted).failure, Some(Failure::Server(_))));
}
