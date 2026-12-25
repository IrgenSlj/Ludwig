//! A model on this machine or a hosted one, and the person at the terminal who approves what it draws.

use super::hosted::Hosted;
use super::http::Endpoint;
use super::{Decision, Host};
use ludwig_llm::{Message, Request};
use std::io::{self, BufRead, Write};
use std::time::Instant;

pub(super) struct Live {
    model: String,
    task: String,
    server: Server,
}

enum Server {
    Local(Endpoint),
    Hosted(Hosted),
}

impl Live {
    /// Reads `--model NAME --url URL --task TEXT`, each once, in any order.
    pub(super) fn new(options: &[String]) -> Result<Self, String> {
        let usage = || crate::draft::help::usage("agent");
        let mut values = [None; 3];
        let (pairs, rest) = options.as_chunks::<2>();
        for [flag, value] in pairs {
            let slot = ["--model", "--url", "--task"].iter().position(|name| name == flag);
            let slot = slot.ok_or_else(usage)?;
            if value.trim().is_empty() || values[slot].replace(value).is_some() {
                return Err(usage());
            }
        }
        let ([Some(model), Some(url), Some(task)], []) = (values, rest) else {
            return Err(usage());
        };
        let server = if url.starts_with("https://") {
            Server::Hosted(Hosted::from_environment(url)?)
        } else {
            Server::Local(Endpoint::local(url)?)
        };
        Ok(Self { model: model.clone(), task: task.clone(), server })
    }
}

impl Host for Live {
    fn model(&self) -> &str {
        &self.model
    }

    fn task(&self) -> &str {
        &self.task
    }

    fn reply(&mut self, request: &Request, deadline: Instant) -> Message {
        match &self.server {
            Server::Local(endpoint) => endpoint.request(request, deadline),
            Server::Hosted(hosted) => hosted.request(request, deadline),
        }
    }

    fn decide(&mut self, summary: &str) -> Result<Decision, String> {
        ask(summary, &mut io::stdin().lock(), &mut io::stderr().lock()).map_err(|e| format!("asking for approval: {e}"))
    }
}

/// Asks until the answer is one of the three words. The end of the input cancels: nobody is there to say yes.
fn ask(summary: &str, answers: &mut impl BufRead, prompt: &mut impl Write) -> io::Result<Decision> {
    // A sheet's name comes from the file, so it may not move the cursor or recolour the question.
    let summary: String = summary.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    writeln!(prompt, "{summary}")?;
    loop {
        write!(prompt, "Save it? yes, no or cancel: ")?;
        prompt.flush()?;
        let mut answer = String::new();
        if answers.read_line(&mut answer)? == 0 {
            return Ok(Decision::Cancel);
        }
        match answer.trim().to_ascii_lowercase().as_str() {
            "yes" => return Ok(Decision::Yes),
            "no" => return Ok(Decision::No),
            "cancel" => return Ok(Decision::Cancel),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_whole_word_approves_and_the_end_of_the_input_cancels() {
        for (typed, decision, asked) in [
            ("yes\n", Decision::Yes, 1),
            ("\ny\nmaybe\n YES \r\n", Decision::Yes, 4),
            ("no\nyes\n", Decision::No, 1),
            ("cancel\n", Decision::Cancel, 1),
            ("", Decision::Cancel, 1),
            ("yes please\n", Decision::Cancel, 2),
        ] {
            let mut prompt = Vec::new();
            assert_eq!(ask("line on a\u{1b}[2Jb: makes 1 item", &mut typed.as_bytes(), &mut prompt).unwrap(), decision);
            let prompt = String::from_utf8(prompt).unwrap();
            assert!(prompt.starts_with("line on a [2Jb: makes 1 item\n"), "{prompt:?}");
            assert_eq!(prompt.matches("Save it?").count(), asked, "{typed:?}");
        }
    }

    #[test]
    fn a_live_run_needs_each_option_once() {
        let options = |line: &str| line.split(' ').map(str::to_owned).collect::<Vec<_>>();
        let live = Live::new(&options("--task draw --url http://localhost:1/v1 --model m")).ok().unwrap();
        assert_eq!((live.model(), live.task()), ("m", "draw"));
        for line in [
            "",
            "--model m --url http://localhost:1",
            "--model m --url http://localhost:1 --task",
            "--model m --model m --url http://localhost:1 --task t",
            "--model m --url http://localhost:1 --task t --key k",
            "--model m --url http://192.0.2.1 --task t",
        ] {
            assert!(Live::new(&options(line)).is_err(), "{line}");
        }
    }
}
