//! Minimal independent WebSocket client for the FLEX-312
//! integration tests: hand-rolled handshake and server-frame
//! parsing (the library's client-frame encoder is reused for
//! sending, its decoder is not — the point is an independent
//! wire implementation on the receiving side).

use std::fmt::Write as _;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use flex_fdb::ws_frame::encode_client_frame;

const MASK: [u8; 4] = [0x11, 0x22, 0x33, 0x44];

pub struct RawWsClient {
    stream: TcpStream,
    buf: Vec<u8>,
    stashed_events: Vec<serde_json::Value>,
    stashed_responses: Vec<serde_json::Value>,
}

impl RawWsClient {
    /// Run the HTTP upgrade handshake; returns (status,
    /// Some(client) on 101). Leftover bytes past the response
    /// head stay buffered for frame parsing.
    pub fn handshake(
        addr: SocketAddr,
        target: &str,
        extra_headers: &[(&str, &str)],
    ) -> (u16, Option<Self>) {
        let mut stream = TcpStream::connect(addr).expect("connect ws server");
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("timeout");
        stream.set_nodelay(true).expect("nodelay");
        let mut request = format!(
            "GET {target} HTTP/1.1\r\nHost: {addr}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n"
        );
        for (name, value) in extra_headers {
            let _ = write!(request, "{name}: {value}\r\n");
        }
        request.push_str("\r\n");
        stream
            .write_all(request.as_bytes())
            .expect("send handshake");
        let mut buf = Vec::new();
        let mut scratch = [0u8; 4096];
        let head_end = loop {
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break pos + 4;
            }
            let read = stream.read(&mut scratch).expect("read handshake head");
            assert!(read > 0, "server closed during handshake");
            buf.extend_from_slice(&scratch[..read]);
        };
        let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
        let status: u16 = head
            .split_whitespace()
            .nth(1)
            .and_then(|code| code.parse().ok())
            .unwrap_or(0);
        let leftover = buf[head_end..].to_vec();
        if status != 101 {
            return (status, None);
        }
        (
            status,
            Some(Self {
                stream,
                buf: leftover,
                stashed_events: Vec::new(),
                stashed_responses: Vec::new(),
            }),
        )
    }

    pub fn send_json(&mut self, value: &serde_json::Value) {
        let text = serde_json::to_string(value).expect("encode client frame");
        let wire = encode_client_frame(0x1, text.as_bytes(), MASK, true);
        self.stream.write_all(&wire).expect("send frame");
        self.stream.flush().expect("flush frame");
    }

    /// Send a request and return its response frame value,
    /// stashing any interleaved events.
    pub fn request(
        &mut self,
        id: u64,
        method: &str,
        params: &serde_json::Value,
    ) -> serde_json::Value {
        self.send_json(&serde_json::json!({
            "type": "request",
            "id": id,
            "method": method,
            "params": params,
        }));
        loop {
            if let Some(pos) = self
                .stashed_responses
                .iter()
                .position(|frame| frame.get("id").and_then(serde_json::Value::as_u64) == Some(id))
            {
                return self.stashed_responses.remove(pos);
            }
            self.fill_one();
        }
    }

    /// Return the next event with `name`, stashing others.
    pub fn wait_event(&mut self, name: &str) -> serde_json::Value {
        loop {
            if let Some(pos) = self.stashed_events.iter().position(|frame| {
                frame.get("name").and_then(serde_json::Value::as_str) == Some(name)
            }) {
                return self.stashed_events.remove(pos);
            }
            self.fill_one();
        }
    }

    pub fn close(mut self) {
        let mut payload = 1000u16.to_be_bytes().to_vec();
        payload.extend_from_slice(b"done");
        let wire = encode_client_frame(0x8, &payload, MASK, true);
        let _ = self.stream.write_all(&wire);
        let _ = self.stream.flush();
    }

    /// Read one text frame and stash it by envelope type.
    fn fill_one(&mut self) {
        let text = self.read_text_frame();
        let value: serde_json::Value = serde_json::from_str(&text).expect("server frame is JSON");
        match value.get("type").and_then(serde_json::Value::as_str) {
            Some("event") => self.stashed_events.push(value),
            Some("response") => self.stashed_responses.push(value),
            other => panic!("unexpected frame type {other:?}: {text}"),
        }
    }

    fn read_text_frame(&mut self) -> String {
        let mut scratch = [0u8; 8192];
        loop {
            if let Some((opcode, payload, consumed)) = parse_server_frame(&self.buf) {
                self.buf.drain(..consumed);
                match opcode {
                    0x1 => return String::from_utf8(payload).expect("utf8 text frame"),
                    0x8 => panic!("server closed the connection unexpectedly"),
                    0x9 | 0xA => continue,
                    other => panic!("unexpected opcode {other}"),
                }
            }
            let read = self.stream.read(&mut scratch).expect("read frame");
            assert!(read > 0, "server closed socket mid-frame");
            self.buf.extend_from_slice(&scratch[..read]);
        }
    }
}

/// Parse one unmasked server frame from `buf` head.
fn parse_server_frame(buf: &[u8]) -> Option<(u8, Vec<u8>, usize)> {
    if buf.len() < 2 {
        return None;
    }
    let opcode = buf[0] & 0x0f;
    assert_eq!(buf[1] & 0x80, 0, "server frames must be unmasked");
    let mut index = 2usize;
    let len: usize = match buf[1] & 0x7f {
        126 => {
            if buf.len() < 4 {
                return None;
            }
            let len = usize::from(u16::from_be_bytes([buf[2], buf[3]]));
            index = 4;
            len
        }
        127 => {
            if buf.len() < 10 {
                return None;
            }
            let mut bytes = [0u8; 8];
            bytes.copy_from_slice(&buf[2..10]);
            index = 10;
            usize::try_from(u64::from_be_bytes(bytes)).expect("frame length fits usize")
        }
        other => usize::from(other),
    };
    if buf.len() < index + len {
        return None;
    }
    Some((opcode, buf[index..index + len].to_vec(), index + len))
}
