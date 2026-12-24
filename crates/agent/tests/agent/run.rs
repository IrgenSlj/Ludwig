use ludwig_agent::pad::PadDocument;
use ludwig_agent::run::{Budget, Effect, Input, Limits, Meter, Outcome, Run};
use ludwig_agent::tools::Table;
use ludwig_llm::{Event, Failure, Message, Part, Request, Script, ScriptedModel, StopReason, Usage};
use ludwig_sketchbook::pad::{Config, Pad};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use serde_json::json;

fn calls(stop: StopReason) -> Script {
    Script {
        parts: vec![Part::ToolCall {
            id: "call-1".into(),
            name: "commit".into(),
            arguments: json!({"proposal":"p-1"}),
            malformed: None,
        }],
        stop,
        usage: Usage { input_tokens: Some(12), output_tokens: Some(4), ..Usage::default() },
        cut: false,
    }
}

fn step(run: &mut Run, input: Input) -> Vec<Effect> {
    run.step(input, Meter::default())
}

fn reply(effects: &[Effect], model: &mut ScriptedModel) -> Input {
    let [Effect::Request { turn, request }] = effects else { panic!("expected a model request, got {effects:?}") };
    let Some(Event::Done(message)) = model.respond(request).pop() else { panic!("the script must end") };
    Input::ModelDone { turn: *turn, message }
}

#[test]
fn a_reply_cut_at_the_output_limit_cannot_emit_a_commit() {
    let mut run = Run::new(Request::default(), Limits::default());
    let mut model = ScriptedModel::new([calls(StopReason::Length), Script::text("The drawing was not changed.")]);
    let request = step(&mut run, Input::Start("Draw a line".into()));
    let next = step(&mut run, reply(&request, &mut model));
    let answer = reply(&next, &mut model);
    assert!(
        matches!(model.requests()[1].messages.last(), Some(ludwig_llm::Input::ToolResult { is_error: true, content, .. }) if content.contains("truncated_reply"))
    );
    assert!(matches!(step(&mut run, answer).as_slice(), [Effect::Done(Outcome::Answered(_))]));
}

/// A model that ends its turn with nothing is asked to go on, twice; then it has not answered: a person would read
/// "answered" as done.
#[test]
fn a_reply_with_no_text_and_no_call_is_a_failure() {
    let empty = |parts| Script { parts, stop: StopReason::Stop, usage: Usage::default(), cut: false };
    for parts in [vec![], vec![Part::Text(" \n".into())], vec![Part::Thinking("A circle, then.".into())]] {
        let mut run = Run::new(Request::default(), Limits::default());
        let request = step(&mut run, Input::Start("Draw a circle".into()));
        let mut model = ScriptedModel::new([empty(parts.clone()), empty(parts.clone()), empty(parts)]);
        let again = step(&mut run, reply(&request, &mut model));
        let last = step(&mut run, reply(&again, &mut model));
        let asked = [&again, &last].map(|effects| match effects.as_slice() {
            [Effect::Request { request, .. }] => match request.messages.last() {
                Some(ludwig_llm::Input::User(text)) => text.contains("empty"),
                _ => false,
            },
            _ => false,
        });
        assert_eq!(asked, [true; 2]);
        let done = step(&mut run, reply(&last, &mut model));
        assert!(matches!(done.as_slice(), [Effect::Done(Outcome::Failed(Failure::Malformed(_)))]), "{done:?}");
    }
}

#[test]
fn cancellation_stops_a_model_and_ignores_its_late_tool_call() {
    let mut run = Run::new(Request::default(), Limits::default());
    let request = step(&mut run, Input::Start("Draw".into()));
    assert_eq!(step(&mut run, Input::Cancel), [Effect::CancelModel { turn: 1 }, Effect::Done(Outcome::Cancelled)]);
    assert!(step(&mut run, reply(&request, &mut ScriptedModel::new([calls(StopReason::ToolUse)]))).is_empty());
    assert!(step(&mut run, Input::Cancel).is_empty());
}

#[test]
fn caps_on_tokens_and_tool_calls_stop_before_dispatch() {
    for (limits, budget) in [
        (Limits { tokens: 16, ..Limits::default() }, Budget::Tokens),
        (Limits { tool_calls: 0, ..Limits::default() }, Budget::ToolCalls),
    ] {
        let mut run = Run::new(Request::default(), limits);
        let request = step(&mut run, Input::Start("Draw".into()));
        let mut model = ScriptedModel::new([calls(StopReason::ToolUse)]);
        assert_eq!(step(&mut run, reply(&request, &mut model)), [Effect::Done(Outcome::Budget(budget))]);
    }
}

#[test]
fn elapsed_and_cost_caps_cancel_work_in_progress() {
    for (meter, budget) in [
        (Meter { elapsed_ms: 10, cost_micros: 0 }, Budget::Time),
        (Meter { elapsed_ms: 0, cost_micros: 20 }, Budget::Cost),
    ] {
        let mut run =
            Run::new(Request::default(), Limits { elapsed_ms: 10, cost_micros: Some(20), ..Limits::default() });
        step(&mut run, Input::Start("Draw".into()));
        assert_eq!(
            run.step(Input::Tick, meter),
            [Effect::CancelModel { turn: 1 }, Effect::Done(Outcome::Budget(budget))]
        );
    }
}

#[test]
fn a_stale_model_reply_and_a_stale_tool_answer_are_ignored() {
    let mut run = Run::new(Request::default(), Limits { rounds: 1, ..Limits::default() });
    step(&mut run, Input::Start("Draw".into()));
    let Some(Event::Done(message)) =
        ScriptedModel::new([calls(StopReason::ToolUse)]).respond(&Request::default()).pop()
    else {
        panic!()
    };
    assert!(step(&mut run, Input::ModelDone { turn: 0, message: message.clone() }).is_empty());
    let effects = step(&mut run, Input::ModelDone { turn: 1, message });
    let [Effect::Call { sequence, call }] = effects.as_slice() else { panic!("expected a tool call") };
    assert_eq!(call.name, "commit");
    assert!(step(&mut run, Input::ToolDone { sequence: sequence + 1, result: Ok(json!({})) }).is_empty());
    assert_eq!(
        step(&mut run, Input::ToolDone { sequence: *sequence, result: Ok(json!({})) }),
        [Effect::Done(Outcome::Budget(Budget::Rounds))]
    );
}

#[test]
fn a_transport_error_finishes_without_forwarding_a_partial_call() {
    let mut run = Run::new(Request::default(), Limits::default());
    step(&mut run, Input::Start("Draw".into()));
    let message = Message {
        parts: calls(StopReason::ToolUse).parts,
        stop: StopReason::Error,
        usage: Usage::default(),
        failure: Some(Failure::Incomplete),
    };
    assert_eq!(
        step(&mut run, Input::ModelDone { turn: 1, message }),
        [Effect::Done(Outcome::Failed(Failure::Incomplete))]
    );
}

/// A run at its approval of a checked line, `spent` ms after its start, with the table and drawing it asks for.
fn at_approval(limits: Limits, spent: u64, then: impl FnOnce(Run, Table, PadDocument<'_>, u32, String)) {
    let mut pad = Pad::new(Config {
        project: "test".into(),
        seed: 7,
        epoch_ms: 0.0,
        catalogue: Catalogue::with(&ludwig_drafting::ENTRIES),
    });
    let mut doc = PadDocument::new(&mut pad);
    let mut table = Table::new(&ludwig_drafting::ARGUMENTS).asking();
    let scope = table.call(&mut doc, "inspect", &json!({"what":"items"})).unwrap();
    let proposal = table
        .call(
            &mut doc,
            "propose",
            &json!({
                "revision":scope["revision"], "sheet":scope["sheet"], "row":"line",
                "args":{"refs":[[0,0],[3000,0]]}, "checks":[{"item":0,"length":3000}]
            }),
        )
        .unwrap();
    let id = proposal["proposal"].as_str().unwrap().to_owned();
    let mut script = calls(StopReason::ToolUse);
    let Part::ToolCall { arguments, .. } = &mut script.parts[0] else { panic!() };
    *arguments = json!({"proposal":id});
    let mut run = Run::new(Request::default(), limits);
    let request = step(&mut run, Input::Start("Approve the line".into()));
    let meter = Meter { elapsed_ms: spent, cost_micros: 0 };
    let effects = run.step(reply(&request, &mut ScriptedModel::new([script])), meter);
    let [Effect::Call { sequence, call }] = effects.as_slice() else { panic!() };
    let result = table.call(&mut doc, &call.name, &call.arguments);
    let ask = run.step(Input::ToolDone { sequence: *sequence, result }, meter);
    assert!(
        matches!(ask.as_slice(), [Effect::Ask { sequence: active, pending }] if active == sequence && pending.id == id)
    );
    assert_eq!(doc.pad().revision(), 0);
    then(run, table, doc, *sequence, id);
}

#[test]
fn a_completed_approval_keeps_its_receipt_when_the_clock_expires() {
    at_approval(Limits { elapsed_ms: 10, ..Limits::default() }, 0, |mut run, mut table, mut doc, sequence, id| {
        assert!(step(&mut run, Input::Decision { sequence, proposal: "another".into(), yes: true }).is_empty());
        let apply = step(&mut run, Input::Decision { sequence, proposal: id.clone(), yes: true });
        assert_eq!(apply, [Effect::Apply { sequence, proposal: id.clone() }]);
        let result = table.approved(&mut doc, &id);
        assert_eq!(doc.pad().revision(), 1);
        let ended = run.step(Input::Applied { sequence, result }, Meter { elapsed_ms: 10, cost_micros: 0 });
        assert_eq!(ended, [Effect::Done(Outcome::Budget(Budget::Time))]);
        assert!(
            matches!(run.messages().last(), Some(ludwig_llm::Input::ToolResult { is_error:false, content, .. }) if content.contains("\"revision\":1"))
        );
    });
}

#[test]
fn the_time_the_person_takes_to_answer_is_not_the_runs() {
    const HOUR: u64 = 3_600_000;
    for (then_ms, ends) in [(5, false), (6, true)] {
        at_approval(Limits { elapsed_ms: 10, ..Limits::default() }, 4, |mut run, _, _, sequence, proposal| {
            let mut at = |input, elapsed_ms| run.step(input, Meter { elapsed_ms, cost_micros: 0 });
            assert!(at(Input::Tick, HOUR).is_empty());
            let decision = Input::Decision { sequence, proposal: proposal.clone(), yes: false };
            assert!(matches!(at(decision, 2 * HOUR).as_slice(), [Effect::Request { turn: 2, .. }]));
            let ended = at(Input::Tick, 2 * HOUR + then_ms);
            assert_eq!(ended.last() == Some(&Effect::Done(Outcome::Budget(Budget::Time))), ends, "{ended:?}");
            assert_eq!(run.time_left_ms(), 6 - then_ms);
        });
    }
}
