//! The way from an agent to the open page (docs/AGENT.md "The hosts"). The page keeps one request waiting here; a
//! question goes out as its answer, and what the pad said comes in with the page's next request. One window has the
//! drawing: the last one that opened it.

use ludwig_agent::page::Page;
use ludwig_agent::port::Refusal;
use ludwig_local::Reply;
use serde::Deserialize;
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How long a page's request may wait before it is told to ask again. A browser gives up after minutes.
const HOLD: Duration = Duration::from_secs(25);
/// How long an agent's call waits for the page.
pub const PATIENCE: Duration = Duration::from_secs(15);

/// How often the page is asked whether the person has answered a proposal, and how many times for one call: 40 s in all,
/// before a client gives the call up.
pub const REST: Duration = Duration::from_millis(400);
const RESTS: u32 = 100;

/// Answers a waiting request.
pub type Out = Box<dyn FnOnce(Reply) + Send>;

pub struct Relay {
    desk: Mutex<Desk>,
    said: Condvar,
    patience: Duration,
    /// How many calls of the program came and are not taken up yet.
    calls: AtomicUsize,
}

/// Whom the page lets ask: its AI window has a tab for each, and one is on at a time.
#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Who {
    /// Another program.
    #[default]
    Mcp,
    /// The model the person talks to in the page.
    Local,
}

#[derive(Default)]
struct Desk {
    /// The window that has the drawing.
    page: Option<String>,
    waiting: Option<(Out, Instant, Who)>,
    /// The open one of each.
    questions: [Option<Question>; 2],
    asked: u64,
    /// The window was told to save, as another opens the drawing: it is asked nothing more.
    leaving: bool,
}

struct Question {
    id: u64,
    text: String,
    /// It went out to a page, which may have met it.
    out: bool,
    answer: Option<String>,
}

/// A page's request: which page, whose questions it takes, and what the pad said to question `id`, if it had one.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Next {
    page: String,
    #[serde(default)]
    who: Who,
    id: Option<u64>,
    answer: Option<String>,
}

impl Relay {
    pub fn new(patience: Duration) -> Self {
        Self { desk: Mutex::default(), said: Condvar::new(), patience, calls: AtomicUsize::new(0) }
    }

    fn desk(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().expect("no thread stops while it holds the desk")
    }

    /// A call of the program came. They are taken up one at a time.
    pub fn call_came(&self) {
        self.calls.fetch_add(1, Ordering::Relaxed);
    }

    /// The oldest of them is taken up.
    pub fn call_taken(&self) {
        self.calls.fetch_sub(1, Ordering::Relaxed);
    }

    /// This window has the drawing from now on, and is given any question still open.
    pub fn claim(&self, page: &str) {
        let mut desk = self.desk();
        desk.leaving = false;
        if desk.page.as_deref() != Some(page) {
            desk.page = Some(page.to_owned());
            if let Some((out, ..)) = desk.waiting.take() {
                out(taken());
            }
        }
    }

    /// Has the window that has the drawing save it before `page` is given it. False when no other window listens now.
    pub fn save_first(&self, page: &str) -> bool {
        let mut desk = self.desk();
        if desk.page.as_deref() == Some(page) {
            return false;
        }
        let Some((out, ..)) = desk.waiting.take() else { return false };
        desk.leaving = true;
        out(Reply::json(200, &json!({"save": true})));
        true
    }

    pub fn holds(&self, page: &str) -> bool {
        self.desk().page.as_deref() == Some(page)
    }

    /// The page's request: takes its answer, then gives the open question at once or keeps the request waiting. True when it is of
    /// the window that has the drawing.
    pub fn next(&self, body: &[u8], out: Out) -> bool {
        let next: Next = match serde_json::from_slice(body) {
            Ok(next) => next,
            Err(e) => {
                out(Reply::error(400, "bad_request", &e.to_string()));
                return false;
            }
        };
        let mut desk = self.desk();
        if desk.page.as_ref() != Some(&next.page) {
            out(taken());
            return false;
        }
        if let (Some(id), Some(answer)) = (next.id, next.answer)
            && let Some(open) = desk.questions.iter_mut().flatten().find(|q| q.id == id && q.answer.is_none())
        {
            open.answer = Some(answer);
            self.said.notify_all();
        }
        // The page keeps one request here: an older one lost its line.
        if let Some((old, ..)) = desk.waiting.replace((out, Instant::now(), next.who)) {
            old(again());
        }
        desk.hand_out();
        true
    }

    /// Tells a page whose request has waited long to ask again.
    pub fn tidy(&self) {
        let waiting = self.desk().waiting.take_if(|(_, since, _)| since.elapsed() >= HOLD);
        if let Some((out, ..)) = waiting {
            out(again());
        }
    }
}

impl Desk {
    /// Gives the open question to the waiting page. One it had before goes out again: it may never have arrived.
    fn hand_out(&mut self) {
        if let Some((_, _, who)) = self.waiting
            && !self.leaving
            && let Some(open) = self.questions[who as usize].as_mut().filter(|q| q.answer.is_none())
            && let Some((out, ..)) = self.waiting.take()
        {
            open.out = true;
            out(Reply::json(200, &json!({"id": open.id, "question": open.text})));
        }
    }
}

impl Relay {
    /// Carries one question of `who` to the page. Each has one open at a time.
    pub fn ask_for(&self, who: Who, question: &str) -> Result<String, Refusal> {
        let mut desk = self.desk();
        desk.asked += 1;
        let id = desk.asked;
        desk.questions[who as usize] = Some(Question { id, text: question.to_owned(), out: false, answer: None });
        desk.hand_out();
        let open = |desk: &mut Desk| desk.questions[who as usize].as_ref().is_some_and(|q| q.answer.is_none());
        let (mut desk, _) = self.said.wait_timeout_while(desk, self.patience, open).expect("as in `desk`");
        match desk.questions[who as usize].take() {
            Some(Question { answer: Some(answer), .. }) => Ok(answer),
            Some(Question { out: true, .. }) => Err(Refusal {
                code: "no_answer",
                message: "the window with the drawing did not answer in time and may be asleep. The call may still \
                          have been met: commit the same proposal again to find out, or inspect"
                    .into(),
                step: None,
            }),
            _ => Err(Refusal {
                code: "no_page",
                message: "no window with the drawing answers, so nothing was done: ask the person to open it, with the tab MCP in \
                          its AI window, then inspect"
                    .into(),
                step: None,
            }),
        }
    }
}

impl Page for &Relay {
    fn ask(&mut self, question: &str) -> Result<String, Refusal> {
        self.ask_for(Who::Mcp, question)
    }

    fn rest(&mut self, asked: u32) -> bool {
        std::thread::sleep(REST);
        asked < RESTS
    }

    fn wanted(&self) -> bool {
        self.calls.load(Ordering::Relaxed) > 0
    }
}

pub fn taken() -> Reply {
    Reply::error(409, "taken", "another window has this drawing")
}

fn again() -> Reply {
    Reply { status: 204, headers: Vec::new(), body: Vec::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{Receiver, channel};

    /// A page's request with this body; its answer comes on the line returned.
    fn next(relay: &Relay, body: serde_json::Value) -> Receiver<Reply> {
        let (tell, told) = channel();
        relay.next(body.to_string().as_bytes(), Box::new(move |reply| tell.send(reply).unwrap()));
        told
    }

    fn got(line: &Receiver<Reply>) -> (u16, serde_json::Value) {
        let reply = line.recv_timeout(Duration::from_secs(10)).expect("an answer");
        (reply.status, serde_json::from_slice(&reply.body).unwrap_or_default())
    }

    #[test]
    fn a_question_goes_to_the_waiting_page_and_its_answer_comes_back() {
        let relay = Relay::new(PATIENCE);
        relay.claim("a");
        let first = next(&relay, json!({"page": "a"}));
        std::thread::scope(|s| {
            let asked = s.spawn(|| (&relay).ask("one"));
            assert_eq!(got(&first), (200, json!({"id": 1, "question": "one"})));
            // The page's line broke before it could answer: it asks again and gets the question again.
            let second = next(&relay, json!({"page": "a"}));
            assert_eq!(got(&second), (200, json!({"id": 1, "question": "one"})));
            let old = next(&relay, json!({"page": "a", "id": 0, "answer": "late"}));
            assert_eq!(got(&old).0, 200, "an answer to an older question answers nothing");
            let third = next(&relay, json!({"page": "a", "id": 1, "answer": "said"}));
            assert_eq!(asked.join().unwrap().unwrap(), "said");
            assert!(third.try_recv().is_err(), "this request waits for the next question");
            // Sent twice, because its answer was lost: the request before it lets go, and nothing else happens.
            let fourth = next(&relay, json!({"page": "a", "id": 1, "answer": "said"}));
            assert_eq!(got(&third).0, 204);
            let asked = s.spawn(|| (&relay).ask("two"));
            assert_eq!(got(&fourth), (200, json!({"id": 2, "question": "two"})));
            next(&relay, json!({"page": "a", "id": 2, "answer": "2"}));
            assert_eq!(asked.join().unwrap().unwrap(), "2");
        });
    }

    #[test]
    fn a_question_waits_for_a_page_and_says_whether_one_had_it() {
        let relay = Relay::new(Duration::from_millis(60));
        assert_eq!((&relay).ask("x").unwrap_err().code, "no_page");
        relay.claim("a");
        let line = next(&relay, json!({"page": "a"}));
        assert_eq!((&relay).ask("x").unwrap_err().code, "no_answer");
        assert_eq!(got(&line).1["id"], 2);
        assert_eq!((&relay).ask("x").unwrap_err().code, "no_page", "the page has not come back");

        let relay = Relay::new(PATIENCE);
        relay.claim("a");
        std::thread::scope(|s| {
            let asked = s.spawn(|| (&relay).ask("early"));
            while relay.desk().questions[0].is_none() {
                std::thread::yield_now();
            }
            assert_eq!(got(&next(&relay, json!({"page": "a"}))).1["question"], "early");
            next(&relay, json!({"page": "a", "id": 1, "answer": "ok"}));
            assert_eq!(asked.join().unwrap().unwrap(), "ok");
        });
    }

    #[test]
    fn the_page_answers_only_whom_its_tab_is_for() {
        let relay = Relay::new(Duration::from_millis(60));
        relay.claim("a");
        let line = next(&relay, json!({"page": "a", "who": "local"}));
        assert_eq!((&relay).ask("a program's").unwrap_err().code, "no_page");
        assert!(line.try_recv().is_err());
        std::thread::scope(|s| {
            let asked = s.spawn(|| relay.ask_for(Who::Local, "the model's"));
            let question = got(&line).1;
            assert_eq!(question["question"], "the model's");
            next(&relay, json!({"page": "a", "who": "local", "id": question["id"], "answer": "said"}));
            assert_eq!(asked.join().unwrap().unwrap(), "said");
        });
    }

    #[test]
    fn the_last_window_opened_has_the_drawing() {
        let relay = Relay::new(PATIENCE);
        assert_eq!(got(&next(&relay, json!({"page": "a"}))).0, 409, "it opened nothing yet");
        relay.claim("a");
        let waiting = next(&relay, json!({"page": "a"}));
        relay.claim("a");
        assert!(waiting.try_recv().is_err(), "the same window again changes nothing");
        relay.claim("b");
        assert_eq!(got(&waiting).0, 409);
        assert!(relay.holds("b") && !relay.holds("a"));
        assert_eq!(got(&next(&relay, json!({"page": "a", "id": 1, "answer": "x"}))).0, 409);
        assert_eq!(got(&next(&relay, json!({"pages": "b"}))).0, 400);
    }

    #[test]
    fn a_long_wait_ends_with_ask_again() {
        let relay = Relay::new(PATIENCE);
        relay.claim("a");
        let line = next(&relay, json!({"page": "a"}));
        relay.tidy();
        assert!(line.try_recv().is_err());
        relay.desk().waiting.as_mut().unwrap().1 -= HOLD;
        relay.tidy();
        assert_eq!(got(&line).0, 204);
    }
}
