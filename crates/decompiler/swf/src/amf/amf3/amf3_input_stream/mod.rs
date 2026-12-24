// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.amf.amf3.Amf3InputStream`:
//! byte-slice cursor with AMF3 primitive readers. The
//! `readValue` dispatch lives in `value_reads`.
//!
//! Documented deviations:
//! - DumpInfo trees and `java.util.logging` output are
//!   dropped (same stance as `SwfInputStream`); the Java
//!   `name` parameters go with them.
//! - The stream wraps an in-memory slice (Java
//!   `MemoryInputStream`); `readFully` short-read looping
//!   collapses to one slice copy.
//! - Out-of-range table references surface as
//!   `EndOfStream` read errors instead of Java's
//!   `IndexOutOfBoundsException` panic.

pub mod container_reads;
pub mod value_reads;

use std::fmt;

use crate::amf::amf3::Amf3Value;
use crate::amf::amf3::no_serializer_exists_exception::NoSerializerExistsException;
use crate::amf::amf3::object_type_serialize_handler::Serializers;
use crate::amf::amf3::traits::Traits;
use crate::amf::amf3::unsupported_value_type_exception::UnsupportedValueTypeException;
use crate::end_of_stream_exception::EndOfStreamException;

/// AMF3 read failure (Java `IOException` /
/// `EndOfStreamException`, `UnsupportedValueTypeException`,
/// `NoSerializerExistsException`).
#[derive(Debug, Clone, PartialEq)]
pub enum Amf3ReadError {
    /// Premature end of stream (Java `EndOfStreamException`).
    EndOfStream(EndOfStreamException),
    /// Unknown marker (Java `UnsupportedValueTypeException`).
    Unsupported(UnsupportedValueTypeException),
    /// No serializer for an externalized class (Java
    /// `NoSerializerExistsException`).
    NoSerializer(Box<NoSerializerExistsException>),
    /// Handler I/O failure message (Java `IOException` text
    /// from a serializer handler).
    Message(String),
}

impl Amf3ReadError {
    /// Wraps the no-serializer exception (Java rethrow sites).
    #[must_use]
    pub fn no_serializer(exception: NoSerializerExistsException) -> Self {
        Self::NoSerializer(Box::new(exception))
    }

    /// The no-serializer exception, if this is one.
    #[must_use]
    pub fn as_no_serializer(&self) -> Option<&NoSerializerExistsException> {
        match self {
            Self::NoSerializer(exception) => Some(exception),
            _ => None,
        }
    }
}

impl fmt::Display for Amf3ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EndOfStream(error) => write!(f, "{error}"),
            Self::Unsupported(error) => write!(f, "{error}"),
            Self::NoSerializer(error) => write!(f, "{error}"),
            Self::Message(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for Amf3ReadError {}

impl From<EndOfStreamException> for Amf3ReadError {
    fn from(error: EndOfStreamException) -> Self {
        Self::EndOfStream(error)
    }
}

impl From<UnsupportedValueTypeException> for Amf3ReadError {
    fn from(error: UnsupportedValueTypeException) -> Self {
        Self::Unsupported(error)
    }
}

impl From<NoSerializerExistsException> for Amf3ReadError {
    fn from(error: NoSerializerExistsException) -> Self {
        Self::no_serializer(error)
    }
}

/// Result of an AMF3 read operation.
pub type Amf3ReadResult<T> = Result<T, Amf3ReadError>;

/// AMF3 input stream (Java `Amf3InputStream` over a byte
/// slice).
#[derive(Debug, Clone)]
pub struct Amf3InputStream<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Amf3InputStream<'a> {
    /// Constructs over a byte slice (Java
    /// `(MemoryInputStream)` constructor).
    #[must_use]
    pub const fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    /// Constructs over a byte slice at an offset (second half
    /// of the Java `SWFInputStream` sharing: the AMF reader
    /// continues where the SWF reader stopped).
    #[must_use]
    pub const fn with_pos(data: &'a [u8], pos: usize) -> Self {
        Self { data, pos }
    }

    /// Current position (Java `MemoryInputStream.getPos`).
    #[must_use]
    pub const fn get_pos(&self) -> usize {
        self.pos
    }

    /// Remaining bytes (Java `available`).
    #[must_use]
    pub fn available(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    /// One raw byte (Java `read()`); `None` at end of stream.
    pub fn read(&mut self) -> Option<u8> {
        let byte = self.data.get(self.pos).copied();
        if byte.is_some() {
            self.pos += 1;
        }
        byte
    }

    fn read_internal(&mut self) -> Amf3ReadResult<u8> {
        self.read()
            .ok_or_else(|| Amf3ReadError::from(EndOfStreamException::new()))
    }

    /// Reads U8 (Java `readU8`).
    pub fn read_u8(&mut self) -> Amf3ReadResult<u8> {
        self.read_internal()
    }

    /// Reads U16 big-endian (Java `readU16`).
    pub fn read_u16(&mut self) -> Amf3ReadResult<i32> {
        let b1 = i32::from(self.read_internal()?);
        let b2 = i32::from(self.read_internal()?);
        Ok((b1 << 8) + b2)
    }

    /// Reads U32 big-endian (Java `readU32`).
    pub fn read_u32(&mut self) -> Amf3ReadResult<i64> {
        self.read_u32_internal()
    }

    fn read_u32_internal(&mut self) -> Amf3ReadResult<i64> {
        let b1 = i64::from(self.read_internal()?);
        let b2 = i64::from(self.read_internal()?);
        let b3 = i64::from(self.read_internal()?);
        let b4 = i64::from(self.read_internal()?);
        Ok((b1 << 24) | (b2 << 16) | (b3 << 8) | b4)
    }

    /// Reads S32 big-endian (Java `readS32`).
    pub fn read_s32(&mut self) -> Amf3ReadResult<i64> {
        Ok(sign_extend(self.read_u32_internal()?, 32))
    }

    fn read_long(&mut self) -> Amf3ReadResult<i64> {
        let mut buffer = [0u8; 8];
        for slot in &mut buffer {
            *slot = self.read_internal()?;
        }
        Ok((i64::from(buffer[0]) << 56)
            + (i64::from(buffer[1]) << 48)
            + (i64::from(buffer[2]) << 40)
            + (i64::from(buffer[3]) << 32)
            + (i64::from(buffer[4]) << 24)
            + (i64::from(buffer[5]) << 16)
            + (i64::from(buffer[6]) << 8)
            + i64::from(buffer[7]))
    }

    /// Reads an IEEE-754 double (Java `readDouble`).
    pub fn read_double(&mut self) -> Amf3ReadResult<f64> {
        Ok(f64::from_be_bytes(self.read_long()?.to_be_bytes()))
    }

    /// Reads U29 (Java `readU29`).
    pub fn read_u29(&mut self) -> Amf3ReadResult<i64> {
        self.read_u29_internal()
    }

    /// Reads S29 (Java `readS29`).
    pub fn read_s29(&mut self) -> Amf3ReadResult<i64> {
        Ok(sign_extend(self.read_u29_internal()?, 29))
    }

    fn read_u29_internal(&mut self) -> Amf3ReadResult<i64> {
        let mut val: i64 = 0;
        for i in 1..=4 {
            let byte = self.read_internal()?;
            if i == 4 {
                val = (val << 8) + i64::from(byte);
            } else {
                val = (val << 7) + i64::from(byte & 0x7F);
                if (byte & 0x80) != 0x80 {
                    break;
                }
            }
        }
        Ok(val)
    }

    /// Reads `byte_length` UTF-8 bytes (Java
    /// `readUtf8Char`; lossy decode — slice bytes are
    /// expected to be valid UTF-8 as in Java `new String`).
    pub fn read_utf8_char(&mut self, byte_length: i64) -> Amf3ReadResult<String> {
        if byte_length == 0 {
            return Ok(String::new());
        }
        let length = usize::try_from(byte_length).unwrap_or(usize::MAX);
        let bytes = self.read_fully(length)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    fn read_fully(&mut self, length: usize) -> Amf3ReadResult<Vec<u8>> {
        let end = self.pos.checked_add(length);
        match end {
            Some(end) if end <= self.data.len() => {
                let bytes = self.data[self.pos..end].to_vec();
                self.pos = end;
                Ok(bytes)
            }
            _ => Err(Amf3ReadError::from(EndOfStreamException::new())),
        }
    }

    /// Byte-range read (Java `readFully` into a fresh buffer;
    /// used for byte arrays).
    pub fn read_bytes(&mut self, length: usize) -> Amf3ReadResult<Vec<u8>> {
        self.read_fully(length)
    }

    /// Bytes already consumed between two positions (Java
    /// `MonitoredInputStream.getReadData` capture for
    /// externalized payloads).
    #[must_use]
    pub fn read_bytes_range(&self, start: usize, end: usize) -> Vec<u8> {
        self.data.get(start..end).unwrap_or(&[]).to_vec()
    }

    /// Reads a UTF-8 variable-length string with string-table
    /// reference support (Java `readUtf8Vr`). Empty strings
    /// are never tabled (Java `Amf3InputStream.java:371-375`).
    pub fn read_utf8_vr(&mut self, string_table: &mut Vec<String>) -> Amf3ReadResult<String> {
        let u = self.read_u29()?;
        if (u & 1) == 1 {
            let byte_length = u >> 1;
            let ret_string = self.read_utf8_char(byte_length)?;
            if byte_length > 0 {
                string_table.push(ret_string.clone());
            }
            Ok(ret_string)
        } else {
            let index = usize::try_from(u >> 1).unwrap_or(usize::MAX);
            string_table
                .get(index)
                .cloned()
                .ok_or_else(|| Amf3ReadError::from(EndOfStreamException::new()))
        }
    }

    /// Reads one AMF3 value with fresh reference tables
    /// (Java `readValue(String)`).
    pub fn read_value(&mut self) -> Amf3ReadResult<Amf3Value> {
        self.read_value_with_serializers(&Serializers::new())
    }

    /// Reads one AMF3 value with externalized-class
    /// serializers and fresh reference tables (Java
    /// `readValue(String, Map)`).
    pub fn read_value_with_serializers(
        &mut self,
        serializers: &Serializers,
    ) -> Amf3ReadResult<Amf3Value> {
        let mut object_table: Vec<Amf3Value> = Vec::new();
        let mut traits_table: Vec<Traits> = Vec::new();
        let mut string_table: Vec<String> = Vec::new();
        self.read_value_full(
            serializers,
            &mut object_table,
            &mut traits_table,
            &mut string_table,
        )
    }

    /// Reads one AMF3 value into caller-supplied reference
    /// tables (Java `readValue(String, Map, List, List, List)`).
    pub fn read_value_full(
        &mut self,
        serializers: &Serializers,
        object_table: &mut Vec<Amf3Value>,
        traits_table: &mut Vec<Traits>,
        string_table: &mut Vec<String>,
    ) -> Amf3ReadResult<Amf3Value> {
        value_reads::read_value(self, serializers, object_table, traits_table, string_table)
    }
}

/// Sign extension (Java `signExtend`).
pub(crate) fn sign_extend(val: i64, size: u32) -> i64 {
    if ((val >> (size - 1)) & 1) == 1 {
        let mask: i64 = if size == 32 {
            0xFFFF_FFFF
        } else {
            (1i64 << size) - 1
        };
        let positive_val = (!(val - 1)) & mask;
        -positive_val
    } else {
        val
    }
}
