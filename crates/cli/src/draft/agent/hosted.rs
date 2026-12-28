//! The transport for a hosted model: HTTPS through the system's own HTTP client, run as a process.
//!
//! The command line holds fixed flags only. The address, the key and the request go through the client's standard
//! input, so no list of processes shows them; the key is taken out of the client's environment and of every error.

use super::http::{remaining, response, settled, target};
use ludwig_llm::{Failure, Message, Request, encode_chat};
use std::fmt;
use std::io::{self, BufReader, ErrorKind, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Where the key comes from.
const KEY: &str = "LUDWIG_MODEL_KEY";
const CLIENT: &str = "curl";
/// No settings file, and the reply with its head and framing as sent: [`response`] reads it as it does a socket.
const FLAGS: [&str; 11] = [
    "--disable", // read only as the first flag
    "--silent",
    "--show-error",
    "--no-buffer",
    "--include",
    "--raw",
    "--http1.1",
    "--suppress-connect-headers",
    "--globoff",
    "--config",
    "-",
];
/// The client's exit code for a request that ran out of time.
const TIMED_OUT: i32 = 28;

/// A chat server reached over HTTPS.
pub(super) struct Hosted {
    url: String,
    key: Key,
    scheme: &'static str,
}

/// A key prints as its name only.
struct Key(String);

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(KEY)
    }
}

impl Hosted {
    pub(super) fn from_environment(url: &str) -> Result<Self, String> {
        let key = std::env::var(KEY).map_err(|_| format!("a hosted model needs its key in {KEY}"))?;
        Self::new(url, key)
    }

    fn new(url: &str, key: String) -> Result<Self, String> {
        let address = url.strip_prefix("https://").ok_or("the hosted model URL starts with https://")?;
        let (host, base) = address.split_once('/').unwrap_or((address, ""));
        let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':' | b'[' | b']');
        if host.is_empty() || !host.bytes().all(plain) {
            return Err("the hosted model URL names a server, and no user or password".into());
        }
        // A line end in the key would start a header of its own.
        if key.is_empty() || !key.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(format!("{KEY} is not a key: it is empty or has a space or a line end"));
        }
        Ok(Self { url: format!("https://{host}{}", target(base)?), key: Key(key), scheme: "=https" })
    }

    /// Sends the request and reads the reply to its end marker. Every failure is a reply that says so.
    pub(super) fn request(&self, request: &Request, deadline: Instant) -> Message {
        let mut message = settled(self.exchange(request, deadline));
        if let Some(Failure::Server(why) | Failure::Malformed(why)) = &mut message.failure {
            *why = self.key.hidden(why);
        }
        message
    }

    fn exchange(&self, request: &Request, deadline: Instant) -> io::Result<Message> {
        // No time at all would mean no limit to the client.
        let left = remaining(deadline)?.max(Duration::from_millis(1));
        let mut client = Command::new(CLIENT)
            .args(FLAGS)
            .args(["--proto", self.scheme, "--max-time", &format!("{:.3}", left.as_secs_f64())])
            .env_remove(KEY)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| io::Error::new(e.kind(), format!("starting the system's HTTP client, {CLIENT}: {e}")))?;
        let (Some(mut input), Some(output)) = (client.stdin.take(), client.stdout.take()) else {
            return Err(io::Error::other("the HTTP client has no pipes"));
        };
        // A client that ends before it has read everything says why on its own error output.
        let _ = input.write_all(&self.config(request));
        drop(input);
        let reply = response(BufReader::new(output));
        if !matches!(&reply, Err(e) if e.kind() == ErrorKind::UnexpectedEof) {
            // The end marker ends the reply; the client may still be waiting for the server to close.
            let _ = client.kill();
            let _ = client.wait();
            return reply;
        }
        let ended = client.wait_with_output()?;
        if ended.status.code() == Some(TIMED_OUT) {
            remaining(Instant::now())?;
        }
        match String::from_utf8_lossy(&ended.stderr).trim() {
            "" => reply,
            why => Err(io::Error::other(why.to_owned())),
        }
    }

    /// What the client reads from its standard input: one option a line, each value quoted.
    fn config(&self, request: &Request) -> Vec<u8> {
        let mut config = Vec::new();
        let mut option = |name: &str, value: &[u8]| {
            config.extend_from_slice(name.as_bytes());
            config.extend_from_slice(b" = \"");
            for &b in value {
                if matches!(b, b'"' | b'\\') {
                    config.push(b'\\');
                }
                config.push(b);
            }
            config.extend_from_slice(b"\"\n");
        };
        option("url", self.url.as_bytes());
        option("header", format!("Authorization: Bearer {}", self.key.0).as_bytes());
        option("header", b"Content-Type: application/json");
        option("header", b"Accept: text/event-stream");
        // No wait for a go-ahead before a long request.
        option("header", b"Expect:");
        option("data-raw", &encode_chat(request));
        config
    }
}

impl Key {
    /// The text without the key, whole or cut off at the text's end.
    fn hidden(&self, text: &str) -> String {
        let mut text = text.replace(&self.0, "[key]");
        if let Some(cut) =
            (4..self.0.len()).rev().find(|&n| self.0.get(..n).is_some_and(|prefix| text.ends_with(prefix)))
        {
            text.truncate(text.len() - cut);
            text.push_str("[key]");
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ludwig_llm::Input;
    use std::io::{BufRead, Read};
    use std::net::{TcpListener, TcpStream};
    use std::thread;

    const SECRET: &str = "sk-\"quoted\\0123456789";

    fn refused(url: &str, key: &str) -> String {
        Hosted::new(url, key.into()).err().unwrap_or_else(|| panic!("{url} was taken"))
    }

    #[test]
    fn only_https_without_a_user_or_a_query_is_taken() {
        for url in [
            "http://models.invalid/v1",
            "https://",
            "https:///v1",
            "https://user:secret@models.invalid/v1",
            "https://models.invalid/v1?key=x",
            "https://models.invalid/v1#x",
            "https://models.invalid/v1\nheader = x",
            "https://models.invalid\\@other.invalid/v1",
        ] {
            refused(url, "k");
        }
        for key in ["", "a b", "a\r\nX: y", "é"] {
            assert!(refused("https://models.invalid", key).starts_with(KEY));
        }
        for (url, whole) in [
            ("https://models.invalid", "https://models.invalid/chat/completions"),
            ("https://models.invalid:8443/v1/", "https://models.invalid:8443/v1/chat/completions"),
            ("https://[2001:db8::1]/v1/chat/completions", "https://[2001:db8::1]/v1/chat/completions"),
        ] {
            assert_eq!(Hosted::new(url, "k".into()).ok().unwrap().url, whole);
        }
    }

    #[test]
    fn the_key_is_hidden_in_an_error_whole_or_cut() {
        let key = Key("sk-0123456789".into());
        assert_eq!(key.hidden("bad key sk-0123456789, or sk-0123456789."), "bad key [key], or [key].");
        assert_eq!(key.hidden("bad key sk-01234"), "bad key [key]");
        assert_eq!(key.hidden("a task"), "a task");
        assert_eq!(format!("{key:?}"), KEY);
    }

    /// One request through the system's own client to a server on this machine: what the server read, and the reply.
    fn through_the_client(answer: &str, request: &Request, wait: Duration) -> (Vec<String>, Vec<u8>, Message) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let url = format!("http://{address}/v1/chat/completions");
        let hosted = Hosted { url, key: Key(SECRET.into()), scheme: "=http" };
        let answer = answer.to_owned();
        let server = thread::spawn(move || {
            let mut socket = BufReader::new(listener.accept().unwrap().0);
            let mut head = Vec::new();
            loop {
                let mut line = String::new();
                socket.read_line(&mut line).unwrap();
                match line.trim_end() {
                    "" => break,
                    line => head.push(line.to_owned()),
                }
            }
            let length = head.iter().find_map(|line| line.strip_prefix("Content-Length: ")).unwrap();
            let mut body = vec![0; length.parse().unwrap()];
            socket.read_exact(&mut body).unwrap();
            socket.get_mut().write_all(answer.as_bytes()).unwrap();
            // Holds the connection open until the client leaves.
            let _ = socket.read(&mut [0]);
            (head, body)
        });
        let message = hosted.request(request, Instant::now() + wait);
        // A client that never came must not leave the server waiting.
        drop(TcpStream::connect(address));
        let (head, body) = server.join().unwrap_or_else(|_| panic!("no request came: {:?}", message.failure));
        (head, body, message)
    }

    #[test]
    fn the_systems_client_carries_a_long_request_and_the_key_to_the_byte() {
        let text = format!("\"quoted\" \\ back\nline é {}", "x".repeat(300_000));
        let request = Request { model: "m".into(), messages: vec![Input::User(text)], ..Request::default() };
        let blocks = ["data: {\"choices\":[{\"delta\":{\"content\":\"done\"}}]}\n\ndat", "a: [DONE]\n\n"];
        let [a, b] = blocks.map(|block| format!("{:x}\r\n{block}\r\n", block.len()));
        let answer = format!("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{a}{b}");
        let (head, body, message) = through_the_client(&answer, &request, Duration::from_secs(60));
        assert_eq!((message.text().as_str(), message.failure), ("done", None));
        assert_eq!(body, encode_chat(&request));
        assert_eq!(head[0], "POST /v1/chat/completions HTTP/1.1");
        assert!(head.contains(&format!("Authorization: Bearer {SECRET}")), "{head:?}");
        assert!(!head.iter().any(|line| line.starts_with("Expect")), "{head:?}");
    }

    #[test]
    fn a_refusal_shows_the_servers_words_without_the_key() {
        let body = r#"{"error":{"message":"no such key: sk-\"quoted\\0123456789 (x)"}}"#;
        let answer = format!("HTTP/1.1 401 No\r\nContent-Length: {}\r\n\r\n{body}", body.len());
        let (.., message) = through_the_client(&answer, &Request::default(), Duration::from_secs(60));
        let why = "the model server returned HTTP 401: no such key: [key] (x)";
        assert_eq!(message.failure, Some(Failure::Server(why.into())));
    }

    #[test]
    fn a_silent_server_and_no_server_are_named() {
        let (.., message) = through_the_client("", &Request::default(), Duration::from_millis(300));
        assert_eq!(message.failure, Some(Failure::Server("the model request reached its deadline".into())));
        // Nothing on this machine answers on port 1.
        let hosted = Hosted::new("https://127.0.0.1:1", SECRET.into()).ok().unwrap();
        let message = hosted.request(&Request::default(), Instant::now() + Duration::from_secs(60));
        let Some(Failure::Server(why)) = message.failure else { panic!("expected the client's own words") };
        assert!(why.starts_with("curl: (7)"), "{why}");
    }
}
