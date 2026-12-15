//! The stdio transport: one message per line, read with a bound. The host gives its standard input and output;
//! tests give byte buffers.

use crate::{MAX_LINE, PARSE_ERROR, Server, rpc::Fault};
use ludwig_agent::port::Document;
use serde_json::Value;
use std::io::{self, BufRead, Read, Write};

/// Answers each line of `input` on `output` until the input ends. Nothing but answers is written; a line over
/// [`MAX_LINE`] is skipped to its end and answered with an error, so a client cannot make the host hold it.
pub fn serve(
    server: &mut Server,
    doc: &mut dyn Document,
    mut input: impl BufRead,
    mut output: impl Write,
) -> io::Result<()> {
    let mut line = Vec::new();
    loop {
        line.clear();
        let read = Read::take(&mut input, MAX_LINE as u64 + 1).read_until(b'\n', &mut line)?;
        if read == 0 {
            return Ok(());
        }
        let answer = if line.len() > MAX_LINE && line.last() != Some(&b'\n') {
            skip_line(&mut input)?;
            Some(crate::too_long())
        } else {
            match std::str::from_utf8(&line) {
                Ok(text) => server.handle(doc, text),
                Err(_) => Some(Fault::new(&Value::Null, PARSE_ERROR, "parse error: the line is not UTF-8").line()),
            }
        };
        if let Some(answer) = answer {
            output.write_all(answer.as_bytes())?;
            output.write_all(b"\n")?;
            output.flush()?;
        }
    }
}

fn skip_line(input: &mut impl BufRead) -> io::Result<()> {
    loop {
        let buf = input.fill_buf()?;
        if buf.is_empty() {
            return Ok(());
        }
        match buf.iter().position(|&b| b == b'\n') {
            Some(end) => {
                input.consume(end + 1);
                return Ok(());
            }
            None => {
                let len = buf.len();
                input.consume(len);
            }
        }
    }
}
