//! Flash Player debug wire protocol (DJAPI lower layer).
//!
//! Port of `DProtocol.java` + `DMessage.java` (SDK 4.16.1
//! `modules/debugger`): TCP framing `u32le size | u32le command |
//! payload[size]`, little-endian payload primitives
//! (byte/word/dword/long/ptr, NUL-terminated UTF-8 strings), and the
//! In/Out message-id tables (id spaces overlap by direction).
//!
//! Id tables live in [`crate::fdb::ids`]; the session layer re-exports
//! them as `protocol::ids` for callers.

use std::fmt::Write as _;
use std::io::{self, Read, Write};

/// Re-export so wire code reads `protocol::ids::IN_TRACE`.
pub use crate::fdb::ids;

/// Player→fdb message ids (`DMessage.InXXX`), and fdb→player ids
/// (`DMessage.OutXXX`).
pub use crate::fdb::ids::{in_type_name, out_type_name};
/// One framed wire message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub command: u32,
    pub payload: Vec<u8>,
}

impl Message {
    #[must_use]
    pub fn new(command: u32) -> Self {
        Self {
            command,
            payload: Vec::new(),
        }
    }

    /// `Type[size] hex…` one-liner (reference `inToString`/`outToString`
    /// with the default 16-byte content cap).
    #[must_use]
    pub fn describe(&self, incoming: bool) -> String {
        let name = if incoming {
            in_type_name(self.command)
        } else {
            out_type_name(self.command)
        };
        let mut text = format!("{}[{}] ", name, self.payload.len());
        for byte in self.payload.iter().take(16) {
            let _ = write!(text, " 0x{byte:02x}");
        }
        if self.payload.len() > 16 {
            text.push_str(" ...");
        }
        text
    }
}

/// Sequential payload reader (`DMessage.get*`): LE integers and
/// NUL-terminated UTF-8 strings. Reads past the end yield the
/// reference `ArrayIndexOutOfBoundsException` analogue: `Err`.
#[derive(Debug)]
pub struct PayloadReader<'a> {
    data: &'a [u8],
    index: usize,
    ptr_size: usize,
}

impl<'a> PayloadReader<'a> {
    #[must_use]
    pub fn new(data: &'a [u8], ptr_size: usize) -> Self {
        Self {
            data,
            index: 0,
            ptr_size,
        }
    }

    #[must_use]
    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.index)
    }

    #[must_use]
    pub fn position(&self) -> usize {
        self.index
    }

    fn take(&mut self, bytes: usize) -> io::Result<&'a [u8]> {
        if self.index + bytes > self.data.len() {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "payload underflow",
            ));
        }
        let slice = &self.data[self.index..self.index + bytes];
        self.index += bytes;
        Ok(slice)
    }

    pub fn byte(&mut self) -> io::Result<u8> {
        Ok(self.take(1)?[0])
    }

    pub fn word(&mut self) -> io::Result<u16> {
        let bytes = self.take(2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    pub fn dword(&mut self) -> io::Result<u32> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    pub fn long(&mut self) -> io::Result<u64> {
        let bytes = self.take(8)?;
        Ok(u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]))
    }

    /// Player pointer: 4 or 8 bytes per negotiated bitness.
    pub fn ptr(&mut self) -> io::Result<u64> {
        match self.ptr_size {
            8 => self.long(),
            _ => Ok(u64::from(self.dword()?)),
        }
    }

    /// NUL-terminated UTF-8 string (`getString` scans for the
    /// terminator; a missing terminator is an error).
    pub fn string(&mut self) -> io::Result<String> {
        let start = self.index;
        while self.index < self.data.len() {
            let byte = self.data[self.index];
            self.index += 1;
            if byte == 0 {
                let raw = &self.data[start..self.index - 1];
                return Ok(String::from_utf8_lossy(raw).into_owned());
            }
        }
        Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "no string terminator",
        ))
    }
}

/// Sequential payload writer (`DMessage.put*`).
#[derive(Debug, Default)]
pub struct PayloadWriter {
    data: Vec<u8>,
    ptr_size: usize,
}

impl PayloadWriter {
    #[must_use]
    pub fn new(ptr_size: usize) -> Self {
        Self {
            data: Vec::new(),
            ptr_size,
        }
    }

    pub fn byte(&mut self, value: u8) {
        self.data.push(value);
    }

    pub fn word(&mut self, value: u16) {
        self.data.extend_from_slice(&value.to_le_bytes());
    }

    pub fn dword(&mut self, value: u32) {
        self.data.extend_from_slice(&value.to_le_bytes());
    }

    pub fn long(&mut self, value: u64) {
        self.data.extend_from_slice(&value.to_le_bytes());
    }

    pub fn ptr(&mut self, value: u64) {
        if self.ptr_size == 8 {
            self.long(value);
        } else {
            // 32-bit player pointers carry the low dword only.
            self.data.extend_from_slice(&value.to_le_bytes()[..4]);
        }
    }

    pub fn string(&mut self, value: &str) {
        self.data.extend_from_slice(value.as_bytes());
        self.data.push(0);
    }

    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> {
        self.data
    }
}

/// Write one framed message: `u32le size | u32le command | payload`,
/// then flush (reference `txMessage`).
pub fn write_message(writer: &mut dyn Write, message: &Message) -> io::Result<()> {
    let size = u32::try_from(message.payload.len()).unwrap_or(u32::MAX);
    writer.write_all(&size.to_le_bytes())?;
    writer.write_all(&message.command.to_le_bytes())?;
    writer.write_all(&message.payload)?;
    writer.flush()
}

/// Read one framed message (`rxMessage`). A clean EOF before the
/// size word surfaces as an ` UnexpectedEof` error, matching the
/// reference's "socket closed" disconnect path.
pub fn read_message(reader: &mut dyn Read) -> io::Result<Message> {
    let mut header = [0u8; 8];
    reader.read_exact(&mut header)?;
    let size = u32::from_le_bytes([header[0], header[1], header[2], header[3]]) as usize;
    let command = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
    let mut payload = vec![0u8; size];
    reader.read_exact(&mut payload)?;
    Ok(Message { command, payload })
}

/// Decode a packed breakpoint location (`DLocation`): file in the low
/// 16 bits, line in bits 16..32.
#[must_use]
pub fn decode_file(bp: u32) -> u32 {
    bp & 0xffff
}

/// Decode a packed breakpoint location's line (`DLocation.decodeLine`).
#[must_use]
pub fn decode_line(bp: u32) -> u32 {
    (bp >> 16) & 0xffff
}

/// Encode a packed breakpoint location (inverse of decode).
#[must_use]
pub const fn encode_location(file: u32, line: u32) -> u32 {
    (file & 0xffff) | ((line & 0xffff) << 16)
}
