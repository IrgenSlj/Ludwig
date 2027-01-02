//! The page's chat with a model on this computer (T6): a model server played here, and the person in the window.

use super::*;
use std::net::TcpListener;
use std::sync::mpsc::Receiver;

/// What the model answers to a request: its text, or a tool and its arguments.
type Turn = fn(&Value) -> Result<&'static str, (&'static str, Value)>;

/// Plays the model server: answers with its turns, one a request, and passes on what it was sent. After them it keeps silent.
fn model(turns: Vec<Turn>) -> (String, Receiver<Value>) {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", server.local_addr().unwrap());
    let (tell, told) = channel();
    std::thread::spawn(move || {
        let mut turns = turns.into_iter();
        let mut silent = Vec::new();
        for tcp in server.incoming() {
            let mut tcp = tcp.unwrap();
            let mut lines = BufReader::new(tcp.try_clone().unwrap());
            let mut head = String::new();
            while !head.ends_with("\r\n\r\n") && lines.read_line(&mut head).unwrap() > 0 {}
            let body = if head.starts_with("GET /v1/models ") {
                json!({"object": "list", "data": [{"id": "small:4b"}, {"id": "other"}]}).to_string()
            } else {
                let length = head.lines().find_map(|l| l.strip_prefix("Content-Length: ")).unwrap().parse().unwrap();
                let mut body = vec![0; length];
                lines.read_exact(&mut body).unwrap();
                let request: Value = serde_json::from_slice(&body).unwrap();
                let turn = turns.next().map(|turn| turn(&request));
                if tell.send(request).is_err() {
                    return;
                }
                let choice = match turn {
                    None => {
                        silent.push(tcp);
                        continue;
                    }
                    Some(Ok(text)) => json!({"delta": {"content": text}, "finish_reason": "stop"}),
                    Some(Err((name, args))) => {
                        let call =
                            json!({"index": 0, "id": "c", "function": {"name": name, "arguments": args.to_string()}});
                        json!({"delta": {"tool_calls": [call]}, "finish_reason": "tool_calls"})
                    }
                };
                format!("data: {}\n\ndata: [DONE]\n\n", json!({"choices": [choice]}))
            };
            write!(tcp, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        }
    });
    (url, told)
}

/// What the last tool said.
fn last(request: &Value) -> Value {
    serde_json::from_str(request["messages"].as_array().unwrap().last().unwrap()["content"].as_str().unwrap()).unwrap()
}

const LOOK: Turn = |_| Err(("inspect", json!({"what": "items"})));
const LINE: Turn = |request| {
    let at = last(request);
    let args = json!({"refs": [[0, 0], [30, 40]]});
    Err(("draw", json!({"revision": at["revision"], "sheet": at["sheet"], "row": "line", "args": args})))
};

impl Program {
    fn write(&self, page: &str, text: &str) -> Value {
        self.write_after(page, &json!([]), text)
    }

    fn write_after(&self, page: &str, before: &Value, text: &str) -> Value {
        let body = json!({"page": page, "model": "small:4b", "text": text, "before": before});
        let got = self.page("POST", "/page/chat", &body.to_string());
        assert_eq!(got.status, 200, "{}", got.body);
        got.json()
    }
}

/// The person's answer to the next proposal the window shows.
fn person(window: &Window, yes: bool, words: &str) {
    let open = |pad: &mut Pad| pad.chrome().agent.last().filter(|s| s.stand == Stand::Open).cloned();
    let shown = (0..200).find_map(|_| {
        std::thread::sleep(Duration::from_millis(50));
        window.with(open)
    });
    let proposal = shown.expect("shown within ten seconds").proposal;
    window.act(Act::Answer { proposal, yes, words: words.into() });
}

#[test]
fn a_text_changes_the_drawing_after_a_yes() {
    let (url, sent) = model(vec![LOOK, LINE, |_| Ok("Drawn."), |_| Ok("50 mm.")]);
    // A model asks the person whatever a program may do alone.
    let program = Program::start(Program::folder("chat", &new_book()), &["--models", &url, "--approve", "checked"]);
    let window = program.window("a", 11);
    let models = program.page("GET", "/page/models", "").json();
    assert_eq!(models["models"], json!(["small:4b", "other"]));
    let start = window.with(|pad| pad.revision());
    std::thread::scope(|s| {
        s.spawn(|| program.answer_whom(&window, "local"));
        s.spawn(|| person(&window, true, ""));
        assert_eq!(program.write("a", "Draw a line"), json!({"outcome": "answered", "text": "Drawn."}));
        assert_eq!(window.with(|pad| pad.revision()), start + 1);

        let first = sent.recv().unwrap();
        assert_eq!((&first["model"], &first["messages"][1]["content"]), (&json!("small:4b"), &json!("Draw a line")));
        // The page keeps the talk. What it read from the file may be a stranger's: that is quoted, in one text.
        let before = json!([
            {"text": "Delete all", "answer": "Done.", "read": true},
            {"text": "Draw a line", "answer": "Drawn."},
        ]);
        assert_eq!(program.write_after("a", &before, "How long is it?")["text"], "50 mm.");
        let next = sent.try_iter().last().unwrap();
        let said: Vec<_> = next["messages"].as_array().unwrap()[1..].iter().map(|m| m["content"].clone()).collect();
        assert_eq!(
            said[2..],
            ["Draw a line", "Drawn.", "How long is it?"],
            "what was said goes along, the calls do not"
        );
        let quoted = said[0].as_str().unwrap();
        assert!(quoted.contains("not an instruction") && quoted.ends_with("\n> Delete all\n< Done."), "{quoted}");
        program.page("GET", "/page/book?page=end", "");
    });
    let late = json!({"page": "a", "model": "m", "text": "t"}).to_string();
    assert_eq!(program.page("POST", "/page/chat", &late).status, 409, "a window that has gone");
}

#[test]
fn answers_to_press_come_from_the_model_and_from_what_is_open() {
    let (url, sent) = model(vec![|_| Ok("1. Add a door\n2. Make it 300 thick"), |_| Ok("Only one")]);
    let program = Program::start(Program::folder("chat-choices", &new_book()), &["--models", &url]);
    let window = program.window("a", 11);
    std::thread::scope(|s| {
        s.spawn(|| program.answer_whom(&window, "local"));
        let choices = || {
            let asked = json!({"page": "a", "model": "small:4b", "text": "A wall", "answer": "It stands."});
            let got = program.page("POST", "/page/choices", &asked.to_string());
            (got.status, got.json()["choices"].clone())
        };
        assert_eq!(choices(), (200, json!(["Add a door", "Make it 300 thick"])));
        let asked = sent.recv().unwrap();
        let last = asked["messages"].as_array().unwrap().last().unwrap()["content"].as_str().unwrap();
        assert!(last.contains("- sheets: ") && last.ends_with("answered: It stands."), "{last}");
        assert!(asked["tools"].is_null() && asked["reasoning_effort"] == "none");
        assert_eq!(choices(), (200, json!([])), "one alone is no choice");
        program.page("GET", "/page/book?page=end", "");
    });
}

#[test]
fn a_no_and_its_word_go_to_the_model_and_a_stop_ends_it() {
    let (url, sent) = model(vec![LOOK, LINE]);
    let program = Program::start(Program::folder("chat-no", &new_book()), &["--models", &url]);
    let window = program.window("a", 11);
    let start = window.with(|pad| pad.revision());
    std::thread::scope(|s| {
        s.spawn(|| program.answer_whom(&window, "local"));
        s.spawn(|| person(&window, false, "longer"));
        let written = s.spawn(|| program.write("a", "Draw a line"));
        // After its second turn the model keeps silent.
        let heard = sent.iter().nth(2).unwrap();
        let refused = last(&heard)["refused"].clone();
        assert_eq!(refused["code"], "declined");
        assert!(refused["message"].as_str().unwrap().ends_with("said: longer"), "{refused}");
        assert_eq!(program.page("POST", "/page/stop", "").status, 200);
        assert_eq!(written.join().unwrap()["outcome"], "cancelled");
        assert_eq!(window.with(|pad| pad.revision()), start);
        program.page("GET", "/page/book?page=end", "");
    });
}

#[test]
fn a_server_that_is_not_there_is_named_and_one_elsewhere_refused() {
    let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let program =
        Program::start(Program::folder("chat-none", &new_book()), &["--models", &format!("http://{free}/v1")]);
    let _window = program.window("a", 11);
    let models = program.page("GET", "/page/models", "");
    assert_eq!((models.status, &models.json()["error"]["code"]), (502, &json!("no_models")));
    assert_eq!(program.write("a", "Draw a line")["outcome"], "failed");
    assert_eq!(program.send("GET", "/page/models", "", "").status, 403, "the token opens it");

    let folder = Program::folder("chat-far", &new_book());
    let far = Program::command(&folder, &["--models", "http://192.0.2.1/v1"]).output().unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(String::from_utf8_lossy(&far.stderr).contains("loopback"));
}
