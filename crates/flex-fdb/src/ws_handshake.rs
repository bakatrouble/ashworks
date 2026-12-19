//! HTTP upgrade handshake parsing for `flex debug --ws`
//! (FLEX-312): header-block reading, request-head parsing
//! (query token / lastSeq, upgrade headers), and the
//! constant-time token comparison.

use std::io::{self, Read as _};
use std::net::TcpStream;

/// Handshake read deadline (headers must arrive promptly).
const HANDSHAKE_READS: usize = 50;
/// Maximum handshake header block size.
const MAX_HANDSHAKE_BYTES: usize = 16 * 1024;

/// Parsed upgrade request head.
#[derive(Debug, Default)]
pub(crate) struct HandshakeRequest {
    pub(crate) headers: std::collections::BTreeMap<String, String>,
    pub(crate) query: std::collections::BTreeMap<String, String>,
    pub(crate) key: String,
    pub(crate) last_seq: Option<u64>,
    pub(crate) upgrade_ok: bool,
}

/// Read until the header terminator `\r\n\r\n` (bounded).
pub(crate) fn read_handshake_head(stream: &mut TcpStream) -> Option<Vec<u8>> {
    let mut buf = Vec::new();
    let mut scratch = [0u8; 2048];
    for _ in 0..HANDSHAKE_READS {
        if find_header_end(&buf).is_some() {
            return Some(buf);
        }
        match stream.read(&mut scratch) {
            Ok(0) => return None,
            Ok(read) => {
                buf.extend_from_slice(&scratch[..read]);
                if buf.len() > MAX_HANDSHAKE_BYTES {
                    return None;
                }
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                // retry until the read budget is spent
            }
            Err(_) => return None,
        }
    }
    find_header_end(&buf).map(|end| buf[..end].to_vec())
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|pos| pos + 4)
}

pub(crate) fn parse_handshake(head: &[u8]) -> Option<HandshakeRequest> {
    let text = String::from_utf8_lossy(head);
    let mut lines = text.lines();
    let request_line = lines.next()?;
    let mut parts = request_line.split_whitespace();
    if parts.next()? != "GET" {
        return None;
    }
    let target = parts.next()?;
    let mut request = HandshakeRequest::default();
    for pair in target.split('?').nth(1).unwrap_or("").split('&') {
        if pair.is_empty() {
            continue;
        }
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        request.query.insert(key.to_string(), percent_decode(value));
    }
    request.last_seq = request
        .query
        .get("lastSeq")
        .and_then(|value| value.parse::<u64>().ok());
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            request
                .headers
                .insert(name.trim().to_lowercase(), value.trim().to_string());
        }
    }
    request.key = request.headers.get("sec-websocket-key")?.clone();
    let upgrade = request
        .headers
        .get("upgrade")
        .is_some_and(|v| v.eq_ignore_ascii_case("websocket"));
    let connection = request
        .headers
        .get("connection")
        .is_some_and(|v| v.to_lowercase().contains("upgrade"));
    let version_ok = request
        .headers
        .get("sec-websocket-version")
        .is_some_and(|v| v.trim() == "13");
    request.upgrade_ok = upgrade && connection && version_ok;
    Some(request)
}

/// Minimal percent-decoding for query values (token/lastSeq
/// need no full URL semantics).
fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let Ok(byte) = u8::from_str_radix(&value[index + 1..index + 3], 16)
        {
            out.push(byte);
            index += 3;
        } else if bytes[index] == b'+' {
            out.push(b' ');
            index += 1;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
