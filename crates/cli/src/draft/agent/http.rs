//! The native loopback transport for one streaming model request, and the reading of its response.

use ludwig_llm::{CHAT_PATH, ChatDecoder, Event, Failure, Message, Request, StopReason, chat_error, encode_chat};
use serde::Deserialize;
use std::fmt;
use std::io::{self, BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream};
use std::time::{Duration, Instant};

const MAX_HEADERS: u64 = 16 * 1024;
const MAX_REPLY: usize = 8 * 1024 * 1024;
const MAX_REFUSAL: u64 = 64 * 1024;
/// How often one reply is asked for.
const TRIES: usize = 3;

/// A status other than 200, with what the server said of it.
#[derive(Debug)]
struct Refused {
    code: String,
    why: String,
}

impl std::error::Error for Refused {}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { code, why } = self;
        write!(f, "the model server returned HTTP {code}{}{why}", if why.is_empty() { "" } else { ": " })
    }
}

/// Whether a server that is there could not read what its model wrote.
fn unread(error: &io::Error) -> bool {
    error.get_ref().and_then(|e| e.downcast_ref::<Refused>()).is_some_and(|refused| refused.code == "500")
}

/// A chat server on this machine.
#[derive(Clone, Debug)]
pub(super) struct Endpoint {
    socket: SocketAddr,
    host: String,
    target: String,
}

impl Endpoint {
    pub(super) fn local(url: &str) -> Result<Self, String> {
        let address = url.strip_prefix("http://").ok_or("the loopback model URL starts with http://")?;
        let (host, base) = address.split_once('/').unwrap_or((address, ""));
        let socket = host.parse::<SocketAddr>().ok().or_else(|| local_default(host));
        let socket = socket
            .filter(|addr| addr.ip().is_loopback() && addr.port() != 0)
            .ok_or("the model URL must name localhost or a loopback address and a usable port")?;
        Ok(Self { socket, host: host.into(), target: target(base)? })
    }

    /// Sends the request and reads the reply to its end marker. Every failure is a reply that says so.
    pub(super) fn request(&self, request: &Request, deadline: Instant) -> Message {
        self.request_held(request, deadline, |_| true)
    }

    /// The same, with the open connection shown to `hold` before anything is sent: closing it ends the reply, and a no
    /// ends it at once. A 500 is asked for again: a local server answers so when its model wrote a call that cannot be read,
    /// which the next try mostly gets right, and it has read the talk already.
    pub(super) fn request_held(
        &self,
        request: &Request,
        deadline: Instant,
        hold: impl Fn(&TcpStream) -> bool,
    ) -> Message {
        let (accept, payload) = ("text/event-stream", encode_chat(request));
        let ask = || {
            let stream = self.send("POST", &self.target, accept, &payload, deadline, &hold)?;
            response(BufReader::new(stream))
        };
        let mut reply = ask();
        for _ in 1..TRIES {
            if !reply.as_ref().is_err_and(unread) {
                break;
            }
            reply = ask();
        }
        settled(reply)
    }

    /// The names of the models the server has, in its order.
    pub(super) fn models(&self, deadline: Instant) -> io::Result<Vec<String>> {
        #[derive(Deserialize)]
        struct List {
            data: Vec<Model>,
        }
        #[derive(Deserialize)]
        struct Model {
            id: String,
        }
        let base = self.target.strip_suffix(CHAT_PATH).unwrap_or_default();
        let stream = self.send("GET", &format!("{base}/models"), "application/json", &[], deadline, |_| true)?;
        let mut reader = BufReader::new(stream);
        let (code, framing) = head(&mut reader)?;
        let mut text = Vec::new();
        Body { reader, framing }.take(MAX_REFUSAL).read_to_end(&mut text)?;
        if code != "200" {
            return Err(io::Error::other(format!("the model server returned HTTP {code}")));
        }
        let list: List = serde_json::from_slice(&text).map_err(|e| invalid(&format!("the list of models: {e}")))?;
        Ok(list.data.into_iter().map(|model| model.id).collect())
    }

    fn send(
        &self,
        method: &str,
        target: &str,
        accept: &str,
        payload: &[u8],
        deadline: Instant,
        hold: impl FnOnce(&TcpStream) -> bool,
    ) -> io::Result<TimedStream> {
        let socket = TcpStream::connect_timeout(&self.socket, remaining(deadline)?).map_err(|error| {
            io::Error::new(error.kind(), format!("connecting to the model server at {}: {error}", self.host))
        })?;
        if !hold(&socket) {
            return Err(io::Error::new(ErrorKind::ConnectionAborted, "stopped"));
        }
        let mut stream = TimedStream { socket, deadline };
        let head = format!(
            "{method} {target} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nAccept: {accept}\r\n\
             Content-Length: {}\r\nConnection: close\r\n\r\n",
            self.host,
            payload.len()
        );
        stream.write_all(head.as_bytes())?;
        stream.write_all(payload)?;
        Ok(stream)
    }
}

/// The chat path under a base URL's own path.
pub(super) fn target(base: &str) -> Result<String, String> {
    if !base.bytes().all(|b| b.is_ascii_graphic() && !matches!(b, b'?' | b'#' | b'\\')) {
        return Err("the model base URL has an invalid path".into());
    }
    let base = format!("/{base}");
    let base = base.trim_end_matches('/');
    Ok(if base.ends_with(CHAT_PATH) { base.into() } else { format!("{base}{CHAT_PATH}") })
}

/// The reply, or a reply that says what went wrong.
pub(super) fn settled(reply: io::Result<Message>) -> Message {
    reply.unwrap_or_else(|error| {
        let failure = match error.kind() {
            ErrorKind::UnexpectedEof => Failure::Incomplete,
            ErrorKind::InvalidData => Failure::Malformed(error.to_string()),
            _ => Failure::Server(error.to_string()),
        };
        Message { parts: Vec::new(), stop: StopReason::Error, usage: Default::default(), failure: Some(failure) }
    })
}

fn local_default(host: &str) -> Option<SocketAddr> {
    if host == "[::1]" {
        return Some((Ipv6Addr::LOCALHOST, 80).into());
    }
    let (name, port) = host.split_once(':').unwrap_or((host, "80"));
    if name.eq_ignore_ascii_case("localhost") && port.bytes().all(|b| b.is_ascii_digit()) {
        return Some((Ipv4Addr::LOCALHOST, port.parse().ok()?).into());
    }
    Some((host.parse::<Ipv4Addr>().ok()?, 80).into())
}

/// A socket whose every read and write ends at one deadline.
struct TimedStream {
    socket: TcpStream,
    deadline: Instant,
}

impl TimedStream {
    /// A wait the system ends early goes on until the deadline itself has passed.
    fn wait(&mut self, mut io: impl FnMut(&mut TcpStream, Duration) -> io::Result<usize>) -> io::Result<usize> {
        loop {
            match io(&mut self.socket, remaining(self.deadline)?) {
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {}
                done => return done,
            }
        }
    }
}

/// Some systems take no time limit for a socket whose other end has hung up. It needs none: a read gives at once what still
/// lies there, or the end, and a write its error.
fn limited(set: io::Result<()>) -> io::Result<()> {
    set.or_else(|e| if e.kind() == ErrorKind::InvalidInput { Ok(()) } else { Err(e) })
}

impl Read for TimedStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.wait(|socket, left| {
            limited(socket.set_read_timeout(Some(left)))?;
            socket.read(buf)
        })
    }
}

impl Write for TimedStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.wait(|socket, left| {
            limited(socket.set_write_timeout(Some(left)))?;
            socket.write(buf)
        })
    }

    fn flush(&mut self) -> io::Result<()> {
        self.socket.flush()
    }
}

pub(super) fn remaining(deadline: Instant) -> io::Result<Duration> {
    let left = deadline.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Err(io::Error::new(ErrorKind::TimedOut, "the model request reached its deadline"));
    }
    Ok(left)
}

/// Reads one response from its status line to the stream's end marker.
pub(super) fn response(mut reader: impl BufRead) -> io::Result<Message> {
    let (code, framing) = head(&mut reader)?;
    let mut body = Body { reader, framing };
    if code != "200" {
        let mut text = Vec::new();
        // A refusal cut short still shows what arrived.
        let _ = body.take(MAX_REFUSAL).read_to_end(&mut text);
        let why = chat_error(&text);
        return Err(io::Error::other(Refused { code: code.to_string(), why }));
    }
    let mut decoder = ChatDecoder::new();
    let mut events = Vec::new();
    let mut buffer = [0; 8192];
    let mut total = 0;
    // The stream's own end marker ends the reply, so a connection left open costs no wait.
    while !decoder.is_done() {
        events.clear();
        match body.read(&mut buffer)? {
            0 => decoder.finish(&mut events),
            n => {
                total += n;
                if total > MAX_REPLY {
                    return Err(invalid("model response is too large"));
                }
                decoder.push(&buffer[..n], &mut events);
            }
        }
    }
    match events.pop() {
        Some(Event::Done(message)) => Ok(message),
        _ => Err(invalid("the chat decoder returned no reply")),
    }
}

fn head(reader: &mut impl BufRead) -> io::Result<(String, Framing)> {
    let mut budget = MAX_HEADERS;
    let status = line(reader, &mut budget)?;
    let mut words = status.split_whitespace();
    let (Some("HTTP/1.1" | "HTTP/1.0"), Some(code)) = (words.next(), words.next()) else {
        return Err(invalid("invalid model response status"));
    };
    if code.len() != 3 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid("invalid model response status"));
    }
    let mut length = None;
    let mut chunked = false;
    loop {
        let field = line(reader, &mut budget)?;
        if field.is_empty() {
            break;
        }
        let (name, value) = field.split_once(':').ok_or_else(|| invalid("invalid model response header"))?;
        let value = value.trim();
        if name.eq_ignore_ascii_case("content-length") {
            let n = value.parse::<usize>().ok().filter(|_| value.bytes().all(|b| b.is_ascii_digit()));
            if n.is_none() || length.is_some_and(|known| Some(known) != n) {
                return Err(invalid("invalid model response length"));
            }
            length = n;
        } else if name.eq_ignore_ascii_case("transfer-encoding") {
            if chunked || !value.eq_ignore_ascii_case("chunked") {
                return Err(invalid("unsupported model response transfer coding"));
            }
            chunked = true;
        }
    }
    let framing = match (chunked, length) {
        (true, Some(_)) => return Err(invalid("model response has two body length declarations")),
        (true, None) => Framing::Chunked { left: 0, first: true },
        (false, Some(left)) => Framing::Length(left),
        (false, None) => Framing::Close,
    };
    Ok((code.to_owned(), framing))
}

/// How a response body ends.
enum Framing {
    /// After this many more bytes.
    Length(usize),
    /// After a chunk of no bytes; `left` counts the current chunk.
    Chunked { left: usize, first: bool },
    /// When the server closes.
    Close,
}

/// A response body without its framing. A body that ends before its framing says so is an error.
struct Body<R> {
    reader: R,
    framing: Framing,
}

impl<R: BufRead> Read for Body<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if let Framing::Chunked { left: 0, first } = self.framing {
            if !first && !line(&mut self.reader, &mut 2)?.is_empty() {
                return Err(invalid("missing model response chunk terminator"));
            }
            self.framing = match chunk_size(&line(&mut self.reader, &mut 1024)?)? {
                0 => {
                    let mut trailers = MAX_HEADERS;
                    while !line(&mut self.reader, &mut trailers)?.is_empty() {}
                    Framing::Length(0)
                }
                left => Framing::Chunked { left, first: false },
            };
        }
        let left = match &mut self.framing {
            Framing::Close => return self.reader.read(buf),
            Framing::Length(left) | Framing::Chunked { left, .. } => left,
        };
        let cap = buf.len().min(*left);
        if cap == 0 {
            return Ok(0);
        }
        let n = self.reader.read(&mut buf[..cap])?;
        if n == 0 {
            return Err(io::Error::new(ErrorKind::UnexpectedEof, "the model response body ended early"));
        }
        *left -= n;
        Ok(n)
    }
}

fn chunk_size(line: &str) -> io::Result<usize> {
    let size = line.split(';').next().unwrap_or_default().trim();
    let digits = size.bytes().all(|b| b.is_ascii_hexdigit());
    usize::from_str_radix(size, 16)
        .ok()
        .filter(|_| digits)
        .ok_or_else(|| invalid("invalid model response chunk length"))
}

fn line(reader: &mut impl BufRead, budget: &mut u64) -> io::Result<String> {
    let mut bytes = Vec::new();
    let n = reader.take(*budget + 1).read_until(b'\n', &mut bytes)? as u64;
    *budget = budget.checked_sub(n).ok_or_else(|| invalid("model framing is too large"))?;
    if n == 0 {
        return Err(io::Error::new(ErrorKind::UnexpectedEof, "the model response ended in its framing"));
    }
    if !bytes.ends_with(b"\r\n") {
        return Err(invalid("invalid model framing line"));
    }
    bytes.truncate(bytes.len() - 2);
    String::from_utf8(bytes).map_err(|_| invalid("invalid model framing text"))
}

fn invalid(why: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, why)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::mpsc;
    use std::thread;

    const TEXT: &str = "data: {\"choices\":[{\"delta\":{\"content\":\"é\"},\"finish_reason\":\"stop\"}]}\n\n";

    #[test]
    fn a_cut_or_conflicting_body_has_no_reply() {
        let chunk = format!("{:x}\r\n{TEXT}", TEXT.len());
        for body in [
            format!("Content-Length: {}\r\n\r\n{TEXT}", TEXT.len() + 1),
            "Content-Length: 0\r\nTransfer-Encoding: chunked\r\n\r\n".into(),
            format!("Transfer-Encoding: chunked\r\n\r\n{chunk}"),
            format!("Transfer-Encoding: chunked\r\n\r\n{chunk}0\r\n\r\n"),
            format!("Transfer-Encoding: chunked\r\n\r\n{chunk}\r\n0\r\n"),
            format!("Transfer-Encoding: chunked\r\n\r\n+{chunk}\r\n0\r\n\r\n"),
        ] {
            assert!(response(format!("HTTP/1.1 200 OK\r\n{body}").as_bytes()).is_err(), "{body}");
        }
    }

    #[test]
    fn a_whole_body_ends_the_reply_under_each_framing() {
        let half = TEXT.len() / 2;
        for body in [
            format!("\r\n{TEXT}"),
            format!("Content-Length: {}\r\n\r\n{TEXT}", TEXT.len()),
            format!(
                "Transfer-Encoding: chunked\r\n\r\n{half:x}\r\n{}\r\n{:X};a=b\r\n{}\r\n0\r\nX: y\r\n\r\n",
                &TEXT[..half],
                TEXT.len() - half,
                &TEXT[half..]
            ),
        ] {
            assert_eq!(response(format!("HTTP/1.1 200 OK\r\n{body}").as_bytes()).unwrap().text(), "é", "{body}");
        }
    }

    #[test]
    fn a_refused_request_shows_the_servers_own_message() {
        let body = r#"{"error":{"message":"model \"x\" not found","type":"api_error"}}"#;
        let reply = format!("HTTP/1.1 404 Not Found\r\nContent-Length: {}\r\n\r\n{body}", body.len());
        let error = response(reply.as_bytes()).unwrap_err().to_string();
        assert_eq!(error, "the model server returned HTTP 404: model \"x\" not found");
        let cut = response(b"HTTP/1.1 500 Oops\r\nContent-Length: 99\r\n\r\nout of memory".as_slice()).unwrap_err();
        assert_eq!(cut.to_string(), "the model server returned HTTP 500: out of memory");
        let bare = response(b"HTTP/1.1 503 Busy\r\nContent-Length: 0\r\n\r\n".as_slice()).unwrap_err();
        assert_eq!(bare.to_string(), "the model server returned HTTP 503");
    }

    /// A server that answers one request with `reply`, then holds the connection open until the client is done.
    fn held(reply: &'static str, wait: Duration) -> Message {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = Endpoint::local(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        let (done, finished) = mpsc::channel::<()>();
        let server = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket.write_all(reply.as_bytes()).unwrap();
            let _ = finished.recv();
        });
        let message = endpoint.request(&Request::default(), Instant::now() + wait);
        drop(done);
        server.join().unwrap();
        message
    }

    #[test]
    fn the_end_marker_ends_the_reply_while_the_connection_stays_open() {
        let reply =
            "HTTP/1.1 200 OK\r\n\r\ndata: {\"choices\":[{\"delta\":{\"content\":\"done\"}}]}\n\ndata: [DONE]\n\n";
        let message = held(reply, Duration::from_secs(60));
        assert_eq!((message.text().as_str(), message.failure), ("done", None));
    }

    /// Answers one request after another with these, and says how the last one was taken.
    fn answers(replies: &'static [&'static str]) -> Message {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = Endpoint::local(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        let server = thread::spawn(move || {
            for reply in replies {
                let (mut socket, _) = listener.accept().unwrap();
                let mut asked = BufReader::new(socket.try_clone().unwrap());
                let mut line = String::new();
                while asked.read_line(&mut line).unwrap() > 2 {
                    line.clear();
                }
                socket.write_all(reply.as_bytes()).unwrap();
            }
        });
        let message = endpoint.request(&Request::default(), Instant::now() + Duration::from_secs(10));
        // A try that never comes would leave the server waiting.
        assert!(message.failure.is_some() || server.join().is_ok());
        message
    }

    /// A small model writes a call its server cannot read, which answers 500 for it (V207); asked again it mostly can.
    #[test]
    fn a_reply_the_server_could_not_read_is_asked_for_again() {
        const BAD: &str =
            "HTTP/1.1 500 Oops\r\nConnection: close\r\n\r\n{\"error\":{\"message\":\"invalid arguments\"}}";
        const GOOD: &str =
            "HTTP/1.1 200 OK\r\n\r\ndata: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\ndata: [DONE]\n\n";
        const NONE: &str = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n";
        assert_eq!(answers(&[BAD, GOOD]).text(), "ok");
        assert_eq!(answers(&[BAD, BAD, GOOD]).text(), "ok");
        let why = |code: &str| Some(Failure::Server(format!("the model server returned HTTP {code}")));
        assert_eq!(answers(&[BAD, BAD, BAD]).failure, why("500: invalid arguments"));
        assert_eq!(answers(&[NONE]).failure, why("404"), "any other refusal stands");
    }

    /// A server may answer and hang up before it has read all of the question: the system then takes no time limit for the
    /// socket any more, and the answer still lies there.
    #[test]
    fn an_answer_is_read_though_the_server_has_hung_up() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut socket = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        socket.write_all(b"a question").unwrap();
        let (mut server, _) = listener.accept().unwrap();
        server.peek(&mut [0; 1]).unwrap();
        server.write_all(b"no").unwrap();
        drop(server);
        thread::sleep(Duration::from_millis(50));
        let mut stream = TimedStream { socket, deadline: Instant::now() + Duration::from_secs(10) };
        let mut said = [0; 2];
        assert_eq!(stream.read(&mut said).map_err(|e| e.to_string()), Ok(2));
        assert_eq!(&said, b"no");
    }

    #[test]
    fn a_silent_server_ends_at_the_deadline() {
        let message = held("HTTP/1.1 200 OK\r\n\r\n", Duration::from_millis(50));
        assert_eq!(message.failure, Some(Failure::Server("the model request reached its deadline".into())));
    }

    #[test]
    fn only_a_loopback_authority_can_be_opened() {
        for url in [
            "https://localhost/v1",
            "http://192.0.2.1/v1",
            "http://other.invalid",
            "http://localhost@other.invalid",
            "http://localhost:0",
            "http://localhost:+80",
            "http://[::2]:80/v1",
            "http://localhost/v1?key=x",
            "http://localhost/v1 HTTP/1.1\r\nX: y",
        ] {
            assert!(Endpoint::local(url).is_err(), "{url}");
        }
        for (url, socket, target) in [
            ("http://[::1]:3000/v1/", "[::1]:3000", "/v1/chat/completions"),
            ("http://LOCALHOST:11434/v1", "127.0.0.1:11434", "/v1/chat/completions"),
            ("http://127.0.0.1", "127.0.0.1:80", "/chat/completions"),
            ("http://localhost:1/v1/chat/completions", "127.0.0.1:1", "/v1/chat/completions"),
        ] {
            let endpoint = Endpoint::local(url).unwrap();
            assert_eq!((endpoint.socket.to_string().as_str(), endpoint.target.as_str()), (socket, target));
        }
    }
}
