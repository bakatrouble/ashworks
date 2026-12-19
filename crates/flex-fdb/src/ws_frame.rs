//! RFC 6455 subset codec for `flex debug --ws` (FLEX-312):
//! the upgrade accept key, client-frame decoding (masking
//! required, 16/64-bit lengths, fragmentation reassembly in
//! [`MessageAssembler`]), and unmasked server-frame encoding.
//!
//! Scope is deliberately the text-frame channel the debug
//! protocol needs: inbound binary completes as
//! [`WsMessage::Binary`] for the server to reject, control
//! frames (ping/pong/close) pass through immediately, and
//! payloads are capped at 1 MiB.

use std::io::{self, Read as _, Write as _};
use std::net::TcpStream;

use sha1::{Digest, Sha1};

/// Maximum reassembled message size (1 MiB).
pub const MAX_MESSAGE_SIZE: usize = 1 << 20;
const GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

pub const OP_CONTINUATION: u8 = 0x0;
pub const OP_TEXT: u8 = 0x1;
pub const OP_BINARY: u8 = 0x2;
pub const OP_CLOSE: u8 = 0x8;
pub const OP_PING: u8 = 0x9;
pub const OP_PONG: u8 = 0xA;

/// `Sec-WebSocket-Accept` value for a client key:
/// `base64(sha1(key + GUID))` (RFC 6455 §1.3).
#[must_use]
pub fn accept_key(client_key: &str) -> String {
    let mut hasher = Sha1::new();
    hasher.update(client_key.as_bytes());
    hasher.update(GUID.as_bytes());
    base64_encode(&hasher.finalize())
}

/// Standard-alphabet base64 with padding.
#[must_use]
pub fn base64_encode(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let triple = (b0 << 16) | (b1 << 8) | b2;
        // 6-bit groups; the mask bounds each value below 64.
        let group = |shift: u32| usize::try_from((triple >> shift) & 0x3f).unwrap_or(0);
        let (c0, c1, c2, c3) = (group(18), group(12), group(6), group(0));
        out.push(char::from(ALPHABET[c0]));
        out.push(char::from(ALPHABET[c1]));
        out.push(if chunk.len() > 1 {
            char::from(ALPHABET[c2])
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            char::from(ALPHABET[c3])
        } else {
            '='
        });
    }
    out
}

/// One decoded wire frame (payload already unmasked).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedFrame {
    pub fin: bool,
    pub opcode: u8,
    pub payload: Vec<u8>,
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_string())
}

/// Decode one client frame from the head of `data`; `Ok(None)`
/// when more bytes are needed. Client frames must be masked
/// (RFC 6455 §5.3); control payloads are capped at 125 bytes
/// and any length above [`MAX_MESSAGE_SIZE`] is rejected.
pub fn decode_client_frame(data: &[u8]) -> io::Result<Option<(DecodedFrame, usize)>> {
    if data.len() < 2 {
        return Ok(None);
    }
    let fin = data[0] & 0x80 != 0;
    let opcode = data[0] & 0x0f;
    let masked = data[1] & 0x80 != 0;
    if !masked {
        return Err(invalid("client frame is not masked"));
    }
    let mut index = 2usize;
    let len7 = data[1] & 0x7f;
    let payload_len: usize = match len7 {
        126 => {
            if data.len() < index + 2 {
                return Ok(None);
            }
            let len = usize::from(u16::from_be_bytes([data[index], data[index + 1]]));
            index += 2;
            len
        }
        127 => {
            if data.len() < index + 8 {
                return Ok(None);
            }
            let mut bytes = [0u8; 8];
            bytes.copy_from_slice(&data[index..index + 8]);
            index += 8;
            usize::try_from(u64::from_be_bytes(bytes))
                .map_err(|_| invalid("frame length overflows usize"))?
        }
        other => usize::from(other),
    };
    if opcode >= OP_CLOSE && payload_len > 125 {
        return Err(invalid("control frame payload exceeds 125 bytes"));
    }
    if payload_len > MAX_MESSAGE_SIZE {
        return Err(invalid("frame payload exceeds maximum message size"));
    }
    if data.len() < index + 4 + payload_len {
        return Ok(None);
    }
    let mask = [
        data[index],
        data[index + 1],
        data[index + 2],
        data[index + 3],
    ];
    index += 4;
    let mut payload = data[index..index + payload_len].to_vec();
    for (position, byte) in payload.iter_mut().enumerate() {
        *byte ^= mask[position % 4];
    }
    Ok(Some((
        DecodedFrame {
            fin,
            opcode,
            payload,
        },
        index + payload_len,
    )))
}

/// Length bytes after the first header byte (mask bit
/// applied when `masked`).
fn length_bytes(len: usize, masked: bool) -> Vec<u8> {
    let mask_bit = if masked { 0x80u8 } else { 0 };
    if len < 126 {
        vec![mask_bit | u8::try_from(len).unwrap_or(u8::MAX)]
    } else if let Ok(len16) = u16::try_from(len) {
        let mut out = vec![mask_bit | 0x7e];
        out.extend_from_slice(&len16.to_be_bytes());
        out
    } else {
        let mut out = vec![mask_bit | 127];
        out.extend_from_slice(&u64::try_from(len).unwrap_or(u64::MAX).to_be_bytes());
        out
    }
}

/// Encode one server frame (unmasked, FIN set).
#[must_use]
pub fn encode_server_frame(opcode: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = vec![0x80 | (opcode & 0x0f)];
    out.extend(length_bytes(payload.len(), false));
    out.extend_from_slice(payload);
    out
}

/// Encode one masked client frame (FIN per `fin`). Test and
/// embedder utility; the server never sends masked frames.
#[must_use]
pub fn encode_client_frame(opcode: u8, payload: &[u8], mask: [u8; 4], fin: bool) -> Vec<u8> {
    let mut out = vec![(opcode & 0x0f) | if fin { 0x80 } else { 0 }];
    out.extend(length_bytes(payload.len(), true));
    out.extend_from_slice(&mask);
    out.extend(
        payload
            .iter()
            .enumerate()
            .map(|(index, byte)| byte ^ mask[index % 4]),
    );
    out
}

/// A complete inbound message assembled from one or more
/// frames.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WsMessage {
    Text(String),
    Binary(Vec<u8>),
    Ping(Vec<u8>),
    Pong(Vec<u8>),
    Close(CloseInfo),
}

/// Close frame details (`code` is the u16 status, when sent).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloseInfo {
    pub code: Option<u16>,
    pub reason: String,
}

/// Fragmentation reassembly state. Control frames complete
/// immediately and may interleave a fragmented message.
#[derive(Debug, Default)]
pub struct MessageAssembler {
    fragments: Vec<u8>,
    opcode: Option<u8>,
}

impl MessageAssembler {
    /// Push one decoded frame; `Ok(Some(message))` on
    /// completion, `Ok(None)` while a fragmented message is
    /// still incomplete.
    pub fn push(&mut self, frame: DecodedFrame) -> io::Result<Option<WsMessage>> {
        match frame.opcode {
            OP_PING => Ok(Some(WsMessage::Ping(frame.payload))),
            OP_PONG => Ok(Some(WsMessage::Pong(frame.payload))),
            OP_CLOSE => Ok(Some(WsMessage::Close(parse_close(&frame.payload)))),
            OP_TEXT | OP_BINARY => {
                if self.opcode.is_some() {
                    return Err(invalid("new data frame during fragmented message"));
                }
                if frame.fin {
                    Ok(Some(complete_message(frame.opcode, frame.payload)?))
                } else {
                    self.opcode = Some(frame.opcode);
                    self.fragments = frame.payload;
                    Ok(None)
                }
            }
            OP_CONTINUATION => {
                let Some(opcode) = self.opcode else {
                    return Err(invalid("continuation frame without a start frame"));
                };
                if self.fragments.len() + frame.payload.len() > MAX_MESSAGE_SIZE {
                    return Err(invalid("message exceeds maximum size"));
                }
                self.fragments.extend_from_slice(&frame.payload);
                if frame.fin {
                    let payload = std::mem::take(&mut self.fragments);
                    self.opcode = None;
                    Ok(Some(complete_message(opcode, payload)?))
                } else {
                    Ok(None)
                }
            }
            other => Err(invalid(&format!("unknown opcode {other}"))),
        }
    }
}

fn parse_close(payload: &[u8]) -> CloseInfo {
    if payload.len() < 2 {
        return CloseInfo {
            code: None,
            reason: String::new(),
        };
    }
    CloseInfo {
        code: Some(u16::from_be_bytes([payload[0], payload[1]])),
        reason: String::from_utf8_lossy(&payload[2..]).into_owned(),
    }
}

fn complete_message(opcode: u8, payload: Vec<u8>) -> io::Result<WsMessage> {
    match opcode {
        OP_TEXT => String::from_utf8(payload)
            .map(WsMessage::Text)
            .map_err(|_| invalid("text message is not valid UTF-8")),
        OP_BINARY => Ok(WsMessage::Binary(payload)),
        _ => Err(invalid("internal: completing a non-data message")),
    }
}

/// Buffered socket-side WebSocket stream: partial frames stay
/// in `read_buf` across calls, so a read timeout
/// (`Ok(None)`) never desyncs the stream (same discipline as
/// the DJAPI `PartialFrame` reader).
pub struct WsStream {
    stream: TcpStream,
    read_buf: Vec<u8>,
    assembler: MessageAssembler,
}

impl WsStream {
    #[must_use]
    pub fn new(stream: TcpStream) -> Self {
        Self {
            stream,
            read_buf: Vec::new(),
            assembler: MessageAssembler::default(),
        }
    }

    /// Read one complete message, or `Ok(None)` when the
    /// socket timeout fires first (partial bytes retained).
    pub fn read_message(&mut self) -> io::Result<Option<WsMessage>> {
        let mut scratch = [0u8; 8192];
        loop {
            match decode_client_frame(&self.read_buf)? {
                Some((frame, consumed)) => {
                    self.read_buf.drain(..consumed);
                    if let Some(message) = self.assembler.push(frame)? {
                        return Ok(Some(message));
                    }
                }
                None => match self.stream.read(&mut scratch) {
                    Ok(0) => {
                        return Err(io::Error::new(
                            io::ErrorKind::UnexpectedEof,
                            "websocket socket closed",
                        ));
                    }
                    Ok(read) => self.read_buf.extend_from_slice(&scratch[..read]),
                    Err(error)
                        if matches!(
                            error.kind(),
                            io::ErrorKind::WouldBlock
                                | io::ErrorKind::TimedOut
                                | io::ErrorKind::Interrupted
                        ) =>
                    {
                        return Ok(None);
                    }
                    Err(error) => return Err(error),
                },
            }
        }
    }

    /// Send one text frame.
    pub fn send_text(&mut self, text: &str) -> io::Result<()> {
        self.stream
            .write_all(&encode_server_frame(OP_TEXT, text.as_bytes()))?;
        self.stream.flush()
    }

    /// Send a pong control frame echoing `payload`.
    pub fn send_pong(&mut self, payload: &[u8]) -> io::Result<()> {
        self.stream
            .write_all(&encode_server_frame(OP_PONG, payload))?;
        self.stream.flush()
    }

    /// Send a close frame (`code` + UTF-8 reason).
    pub fn send_close(&mut self, code: u16, reason: &str) -> io::Result<()> {
        let mut payload = code.to_be_bytes().to_vec();
        payload.extend_from_slice(reason.as_bytes());
        self.stream
            .write_all(&encode_server_frame(OP_CLOSE, &payload))?;
        self.stream.flush()
    }

    /// Peer address of the underlying socket.
    pub fn peer_addr(&self) -> io::Result<std::net::SocketAddr> {
        self.stream.peer_addr()
    }
}
