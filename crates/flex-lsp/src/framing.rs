//! LSP base-protocol framing over a byte stream.
//!
//! Messages are JSON-RPC 2.0 objects framed as
//! `Content-Length: <bytes>\r\n\r\n<payload>` (RFC 8259 via the
//! LSP base protocol). Headers are read line by line, so a header
//! split across arbitrarily small reads parses the same as one
//! arriving in a single chunk; extra headers (e.g. `Content-Type`)
//! are ignored and header names match case-insensitively.

use std::io::{BufRead, Write};

/// Largest accepted message body (64 MiB). A larger declared
/// length is a transport error, never an allocation attempt.
pub const MAX_MESSAGE_LEN: usize = 64 * 1024 * 1024;

/// Framing failure: the stream cannot be resynchronized, so the
/// server loop ends after reporting it.
#[derive(Debug, thiserror::Error)]
pub enum TransportError {
    /// Reading or writing the underlying stream failed.
    #[error("transport io error: {0}")]
    Io(#[from] std::io::Error),
    /// A header line without a `:` separator.
    #[error("malformed header line: {0:?}")]
    MalformedHeader(String),
    /// `Content-Length` missing, unparsable, or over the cap.
    #[error("invalid Content-Length: {0:?}")]
    InvalidContentLength(String),
    /// The stream ended inside a message body.
    #[error("stream ended inside a message body")]
    TruncatedBody,
    /// The message body is not valid UTF-8.
    #[error("message body is not UTF-8: {0}")]
    InvalidUtf8(#[from] std::string::FromUtf8Error),
}

/// Read one framed message. `Ok(None)` means clean end-of-stream
/// (possibly after a partial header, which the peer cannot resume
/// anyway). Header lines may end `\r\n` or bare `\n`.
pub fn read_message<R: BufRead + ?Sized>(reader: &mut R) -> Result<Option<String>, TransportError> {
    let mut content_length: Option<usize> = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        let Some((name, value)) = trimmed.split_once(':') else {
            return Err(TransportError::MalformedHeader(trimmed.to_string()));
        };
        if name.trim().eq_ignore_ascii_case("Content-Length") {
            let text = value.trim();
            let parsed: usize = text
                .parse()
                .map_err(|_| TransportError::InvalidContentLength(text.to_string()))?;
            if parsed > MAX_MESSAGE_LEN {
                return Err(TransportError::InvalidContentLength(text.to_string()));
            }
            content_length = Some(parsed);
        }
    }
    let Some(len) = content_length else {
        return Err(TransportError::InvalidContentLength(String::new()));
    };
    let mut body = vec![0u8; len];
    reader
        .read_exact(&mut body)
        .map_err(|_| TransportError::TruncatedBody)?;
    Ok(Some(String::from_utf8(body)?))
}

/// Write one framed message and flush.
pub fn write_message<W: Write + ?Sized>(
    writer: &mut W,
    payload: &str,
) -> Result<(), TransportError> {
    writer.write_all(format!("Content-Length: {}\r\n\r\n", payload.len()).as_bytes())?;
    writer.write_all(payload.as_bytes())?;
    writer.flush()?;
    Ok(())
}
