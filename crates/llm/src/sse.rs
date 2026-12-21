//! Server-sent events. A host supplies bytes and receives the completed data records.

const MAX_PENDING_BYTES: usize = 8 * 1024 * 1024;

#[derive(Default)]
pub(crate) struct SseDecoder {
    line: Vec<u8>,
    data: Option<String>,
    first_line_read: bool,
    after_cr: bool,
    pub overflowed: bool,
}

impl SseDecoder {
    /// A blank line ends a record. LF, CR and CRLF end lines, even across chunks.
    pub fn push(&mut self, chunk: &[u8]) -> Vec<String> {
        let mut events = Vec::new();
        if self.overflowed {
            return events;
        }
        for part in chunk.split_inclusive(|&byte| matches!(byte, b'\r' | b'\n')) {
            if std::mem::take(&mut self.after_cr) && part == b"\n" {
                continue;
            }
            let terminator = part.last().copied().filter(|byte| matches!(byte, b'\r' | b'\n'));
            let line = &part[..part.len() - usize::from(terminator.is_some())];
            if self.line.len() + line.len() > MAX_PENDING_BYTES {
                self.overflow();
                break;
            }
            self.line.extend_from_slice(line);
            if let Some(byte) = terminator {
                self.after_cr = byte == b'\r';
                self.end_line(&mut events);
                if self.overflowed {
                    break;
                }
            }
        }
        events
    }

    /// Some providers omit the final blank line. Deliver its data record at EOF.
    pub fn finish(&mut self) -> Vec<String> {
        let mut events = Vec::new();
        if !self.line.is_empty() {
            self.end_line(&mut events);
        }
        events.extend(self.data.take());
        events
    }

    fn overflow(&mut self) {
        self.overflowed = true;
        self.line = Vec::new();
        self.data = None;
    }

    fn end_line(&mut self, events: &mut Vec<String>) {
        let line = String::from_utf8_lossy(&self.line);
        let line = if std::mem::replace(&mut self.first_line_read, true) {
            &line
        } else {
            line.strip_prefix('\u{feff}').unwrap_or(&line)
        };
        if line.is_empty() {
            events.extend(self.data.take());
        } else if let Some(value) = line.strip_prefix("data:") {
            let value = value.strip_prefix(' ').unwrap_or(value);
            let pending = self.data.as_ref().map_or(0, |data| data.len() + 1);
            if pending + value.len() > MAX_PENDING_BYTES {
                self.overflow();
                return;
            }
            if let Some(data) = &mut self.data {
                data.push('\n');
                data.push_str(value);
            } else {
                self.data = Some(value.to_owned());
            }
        }
        self.line.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_data_and_delivers_the_final_record_across_every_split() {
        let bytes = "\u{feff}: comment\r\nevent: reply\rdata: one\ndata:  två\r\n\rdata: last".as_bytes();
        for i in 0..=bytes.len() {
            let mut sse = SseDecoder::default();
            let mut events = sse.push(&bytes[..i]);
            events.extend(sse.push(&bytes[i..]));
            events.extend(sse.finish());
            assert_eq!(events, ["one\n två", "last"]);
        }
    }
}
