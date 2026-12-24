//! HTTP/1.1 as far as a server on this computer needs it: one request a connection, read with bounds on a thread of
//! its own, answered from any thread, then closed. A caller that is slow or silent holds up nobody but itself.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::mpsc::Sender;
use std::time::Duration;

use crate::serve::Reply;

/// The longest request line and headers read, in bytes.
const MAX_HEAD: u64 = 32 << 10;
/// How long a caller may say nothing in the middle of its request.
const SILENCE: Duration = Duration::from_secs(10);
/// How much of a refused body is read, so that the caller sees the refusal and not a broken line.
const DRAIN: u64 = 4 << 20;

/// A request's line and headers.
pub struct Head {
    pub method: String,
    pub path: String,
    pub query: String,
    headers: Vec<(String, String)>,
}

impl Head {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
    }
}

/// The line back to a caller. Dropped with no answer, it breaks.
pub struct Line(TcpStream);

impl Line {
    /// Sends the answer from a thread of its own: a caller that is slow to read holds up nobody.
    pub fn answer(self, reply: Reply) {
        std::thread::spawn(move || self.write(&reply));
    }

    fn write(mut self, reply: &Reply) -> io::Result<()> {
        let mut head = format!("HTTP/1.1 {} \r\nConnection: close\r\nCache-Control: no-store\r\n", reply.status);
        for (name, value) in &reply.headers {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        if reply.status != 204 {
            head.push_str(&format!("Content-Length: {}\r\n", reply.body.len()));
        }
        head.push_str("\r\n");
        self.0.write_all(head.as_bytes())?;
        self.0.write_all(&reply.body)?;
        self.0.shutdown(Shutdown::Write)
    }

    pub fn watch(&self) -> io::Result<Watch> {
        self.0.try_clone().map(Watch)
    }

    /// Refuses a request whose body may still be on its way.
    fn refuse(self, reply: &Reply) -> io::Result<()> {
        let rest = self.0.try_clone()?;
        self.write(reply)?;
        io::copy(&mut rest.take(DRAIN), &mut io::sink()).map(drop)
    }
}

/// The other end of a call that waits.
pub struct Watch(TcpStream);

impl Watch {
    /// The caller closed the line, as a browser does when its page is left.
    pub fn gone(&self) -> bool {
        let _ = self.0.set_read_timeout(Some(Duration::from_millis(1)));
        match self.0.peek(&mut [0]) {
            Ok(read) => read == 0,
            Err(e) => !matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut),
        }
    }
}

/// Listens on `127.0.0.1:port` (0 picks a free one) and returns the port. Each request that `rule` lets in, with the
/// most bytes its body may have, goes to `calls` as `make` makes it; any other is answered with the rule's refusal
/// before its body is read.
pub fn listen<T: Send + 'static>(
    port: u16,
    calls: Sender<T>,
    rule: impl Fn(&Head, u16) -> Result<u64, Reply> + Clone + Send + 'static,
    make: fn(Head, Vec<u8>, Line) -> T,
) -> io::Result<u16> {
    let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], port)))?;
    let port = listener.local_addr()?.port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else {
                // Out of file handles, most likely: let some requests end first.
                std::thread::sleep(Duration::from_millis(10));
                continue;
            };
            let (calls, rule) = (calls.clone(), rule.clone());
            std::thread::spawn(move || {
                if let Ok((head, body, line)) = read(stream, |head| rule(head, port)) {
                    let _ = calls.send(make(head, body, line));
                }
            });
        }
    });
    Ok(port)
}

/// Reads one request. An error means that there is nobody left to answer, or that they were answered here.
fn read(stream: TcpStream, rule: impl Fn(&Head) -> Result<u64, Reply>) -> io::Result<(Head, Vec<u8>, Line)> {
    stream.set_read_timeout(Some(SILENCE))?;
    stream.set_write_timeout(Some(SILENCE))?;
    stream.set_nodelay(true)?;
    let mut line = Line(stream.try_clone()?);
    let mut input = BufReader::new(stream);
    let refused = |line: Line, reply: Reply| {
        line.refuse(&reply)?;
        Err(io::ErrorKind::InvalidInput.into())
    };
    let Some(head) = head(&mut input)? else {
        return refused(line, Reply::error(400, "bad_request", "not a request this server reads"));
    };
    let most = match rule(&head) {
        Ok(most) => most,
        Err(reply) => return refused(line, reply),
    };
    if head.header("Transfer-Encoding").is_some() {
        return refused(line, Reply::error(411, "length_required", "send the body with a Content-Length"));
    }
    let length = match head.header("Content-Length").map_or(Ok(0), str::parse::<u64>) {
        Ok(length) if length <= most => length,
        Ok(_) => {
            let detail = format!("request body over {} MiB", most >> 20);
            return refused(line, Reply::error(413, "too_large", &detail));
        }
        Err(_) => return refused(line, Reply::error(400, "bad_request", "`Content-Length` is a number")),
    };
    if head.header("Expect").is_some_and(|e| e.eq_ignore_ascii_case("100-continue")) {
        line.0.write_all(b"HTTP/1.1 100 \r\n\r\n")?;
    }
    let mut body = Vec::new();
    if input.take(length).read_to_end(&mut body)? as u64 != length {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok((head, body, line))
}

/// The request line and the headers; none when they are too long or do not read.
fn head(input: &mut impl BufRead) -> io::Result<Option<Head>> {
    let mut input = input.take(MAX_HEAD);
    let mut text = String::new();
    while !text.ends_with("\r\n\r\n") {
        match input.read_line(&mut text) {
            Ok(0) if text.is_empty() => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(0) => return Ok(None),
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::InvalidData => return Ok(None),
            Err(e) => return Err(e),
        }
    }
    Ok(parse(&text))
}

fn parse(text: &str) -> Option<Head> {
    let mut lines = text.trim_end().split("\r\n");
    let mut first = lines.next()?.split(' ');
    let (method, target, version) = (first.next()?, first.next()?, first.next()?);
    if first.next().is_some() || !version.starts_with("HTTP/1.") || !target.starts_with('/') {
        return None;
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let header = |line: &str| line.split_once(':').map(|(n, v)| (n.to_owned(), v.trim().to_owned()));
    Some(Head {
        method: method.to_owned(),
        path: path.to_owned(),
        query: query.to_owned(),
        headers: lines.map(header).collect::<Option<_>>()?,
    })
}
