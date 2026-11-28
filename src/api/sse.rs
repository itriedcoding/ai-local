//! Incremental Server-Sent Events decoder for streaming chat completions.
//!
//! Works on raw bytes so a multi-byte UTF-8 character split across two network
//! chunks is never corrupted.

#[derive(Debug, PartialEq)]
pub enum SsePayload {
    /// A complete `data:` payload.
    Data(String),
    /// The `[DONE]` sentinel.
    Done,
}

/// Upper bound for one buffered event, guarding against a broken gateway.
const MAX_EVENT_BYTES: usize = 4 * 1024 * 1024;

pub struct SseDecoder {
    buf: Vec<u8>,
    data: String,
    finished: bool,
}

impl Default for SseDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl SseDecoder {
    pub fn new() -> Self {
        Self {
            buf: Vec::new(),
            data: String::new(),
            finished: false,
        }
    }

    /// Feed a network chunk and receive every event it completed.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<SsePayload> {
        self.buf.extend_from_slice(bytes);
        let mut out = Vec::new();
        let mut consumed = 0usize;

        while let Some(rel) = self.buf[consumed..].iter().position(|b| *b == b'\n') {
            let line_end = consumed + rel;
            let mut line = &self.buf[consumed..line_end];
            consumed = line_end + 1;
            if line.last() == Some(&b'\r') {
                line = &line[..line.len() - 1];
            }
            // Copy before mutating self inside dispatch.
            let line_owned = String::from_utf8_lossy(line).into_owned();
            self.dispatch_line(&line_owned, &mut out);
        }

        if consumed > 0 {
            self.buf.drain(..consumed);
        }
        // A gateway that never sends newlines must not grow the buffer forever.
        if self.buf.len() > MAX_EVENT_BYTES {
            self.buf.clear();
        }
        out
    }

    /// Flush a trailing event that was not followed by a blank line.
    pub fn finish(&mut self) -> Vec<SsePayload> {
        let mut out = Vec::new();
        if !self.buf.is_empty() {
            let text = String::from_utf8_lossy(&self.buf).into_owned();
            self.buf.clear();
            self.dispatch_line(&text, &mut out);
        }
        self.flush_event(&mut out);
        out
    }

    fn dispatch_line(&mut self, line: &str, out: &mut Vec<SsePayload>) {
        if line.is_empty() {
            self.flush_event(out);
            return;
        }
        if line.starts_with(':') {
            return; // comment / keep-alive
        }
        if let Some(rest) = line.strip_prefix("data:") {
            let value = rest.strip_prefix(' ').unwrap_or(rest);
            if value.trim() == "[DONE]" {
                self.flush_event(out);
                self.finished = true;
                out.push(SsePayload::Done);
                return;
            }
            if !self.data.is_empty() {
                self.data.push('\n');
            }
            self.data.push_str(value);
        }
        // `event:`, `id:` and `retry:` carry nothing we need.
    }

    fn flush_event(&mut self, out: &mut Vec<SsePayload>) {
        if !self.data.trim().is_empty() {
            let payload = std::mem::take(&mut self.data);
            out.push(SsePayload::Data(payload.trim().to_string()));
        } else {
            self.data.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chunked_events_across_reads() {
        let mut d = SseDecoder::new();
        assert!(d.feed(b"data: {\"a\":1}").is_empty());
        let out = d.feed(b"\n\ndata: {\"b\":2}\n\n");
        assert_eq!(
            out,
            vec![
                SsePayload::Data("{\"a\":1}".into()),
                SsePayload::Data("{\"b\":2}".into())
            ]
        );
    }

    #[test]
    fn handles_crlf_comments_and_done() {
        let mut d = SseDecoder::new();
        let out = d.feed(b": ping\r\n\r\ndata: {\"x\":1}\r\n\r\ndata: [DONE]\r\n\r\n");
        assert_eq!(
            out,
            vec![
                SsePayload::Data("{\"x\":1}".into()),
                SsePayload::Done
            ]
        );    }

    #[test]
    fn multibyte_characters_split_across_chunks_survive() {
        let text = "data: {\"t\":\"héllo wörld ✓\"}\n\n";
        let bytes = text.as_bytes();
        let split = text.find('ö').unwrap() + 1; // inside the two-byte sequence
        let mut d = SseDecoder::new();
        assert!(d.feed(&bytes[..split]).is_empty());
        let out = d.feed(&bytes[split..]);
        assert_eq!(
            out,
            vec![SsePayload::Data("{\"t\":\"héllo wörld ✓\"}".into())]
        );
    }

    #[test]
    fn multiple_data_lines_join_with_newline() {
        let mut d = SseDecoder::new();
        let out = d.feed(b"data: one\ndata: two\n\n");
        assert_eq!(out, vec![SsePayload::Data("one\ntwo".into())]);
    }

    #[test]
    fn finish_flushes_unterminated_event() {
        let mut d = SseDecoder::new();
        assert!(d.feed(b"data: tail").is_empty());
        assert_eq!(d.finish(), vec![SsePayload::Data("tail".into())]);
    }
}
