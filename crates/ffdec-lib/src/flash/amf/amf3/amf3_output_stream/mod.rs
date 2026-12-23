// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.amf.amf3.Amf3OutputStream`:
//! byte sink with AMF3 primitive writers. The `writeValue`
//! dispatch lives in `value_writes`.
//!
//! Documented deviations:
//! - The Java `OutputStream` wraps form the sink; the port
//!   accumulates into a `Vec<u8>` (same stance as
//!   `SwfOutputStream`).
//! - DumpInfo/logging dropped (same stance as the input side).

pub mod value_writes;
pub mod value_writes_dispatch;

use std::fmt;

use crate::flash::amf::amf3::Amf3Value;
use crate::flash::amf::amf3::no_serializer_exists_exception::NoSerializerExistsException;
use crate::flash::amf::amf3::object_type_serialize_handler::Serializers;
use crate::flash::amf::amf3::traits::Traits;
use crate::flash::amf::amf3::unsupported_value_type_exception::UnsupportedValueTypeException;

/// AMF3 write failure (Java `IOException`,
/// `UnsupportedValueTypeException`,
/// `NoSerializerExistsException`).
#[derive(Debug, Clone, PartialEq)]
pub enum Amf3WriteError {
    /// Unsupported value class (Java
    /// `UnsupportedValueTypeException`).
    Unsupported(UnsupportedValueTypeException),
    /// No serializer for an externalized class (Java
    /// `NoSerializerExistsException`).
    NoSerializer(Box<NoSerializerExistsException>),
    /// Handler I/O failure message (Java `IOException` text
    /// from a serializer handler).
    Message(String),
}

impl Amf3WriteError {
    /// Wraps the no-serializer exception.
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

impl fmt::Display for Amf3WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(error) => write!(f, "{error}"),
            Self::NoSerializer(error) => write!(f, "{error}"),
            Self::Message(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for Amf3WriteError {}

impl From<UnsupportedValueTypeException> for Amf3WriteError {
    fn from(error: UnsupportedValueTypeException) -> Self {
        Self::Unsupported(error)
    }
}

impl From<NoSerializerExistsException> for Amf3WriteError {
    fn from(error: NoSerializerExistsException) -> Self {
        Self::no_serializer(error)
    }
}

/// Result of an AMF3 write operation.
pub type Amf3WriteResult<T> = Result<T, Amf3WriteError>;

const NO_REFERENCE_FLAG: i64 = 1;

/// Low byte of a value (Java `(byte)` narrowing casts).
pub(crate) fn low_byte(value: i64) -> u8 {
    u8::try_from(value & 0xff).unwrap_or(0)
}

/// Count as `i64` for U29 headers (saturating; lengths in
/// practice never approach `i64::MAX`).
pub(crate) fn count_i64(count: usize) -> i64 {
    i64::try_from(count).unwrap_or(i64::MAX)
}

/// AMF3 output stream (Java `Amf3OutputStream`).
#[derive(Debug, Clone, Default)]
pub struct Amf3OutputStream {
    out: Vec<u8>,
}

impl Amf3OutputStream {
    /// Constructs an empty stream (Java
    /// `(OutputStream)` constructor over a memory sink).
    #[must_use]
    pub fn new() -> Self {
        Self { out: Vec::new() }
    }

    /// Constructs over an existing buffer (Java
    /// `(OutputStream)` constructor).
    #[must_use]
    pub fn with_buffer(out: Vec<u8>) -> Self {
        Self { out }
    }

    /// Written bytes so far.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.out
    }

    /// Consumes the stream, yielding the written bytes.
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> {
        self.out
    }

    /// Mutable sink (handler raw writes append here).
    pub fn out_mut(&mut self) -> &mut Vec<u8> {
        &mut self.out
    }

    /// Appends one byte (Java `write(int)`).
    pub fn write(&mut self, byte: u8) {
        self.out.push(byte);
    }

    /// Appends bytes (Java `write(byte[])`).
    pub fn write_bytes(&mut self, data: &[u8]) {
        self.out.extend_from_slice(data);
    }

    /// Writes U8 (Java `writeU8`).
    pub fn write_u8(&mut self, value: u8) {
        self.write(value);
    }

    /// Writes U16 big-endian (Java `writeU16`).
    pub fn write_u16(&mut self, value: i32) {
        self.write(low_byte(i64::from(value >> 8)));
        self.write(low_byte(i64::from(value)));
    }

    /// Writes U32 big-endian (Java `writeU32`).
    pub fn write_u32(&mut self, value: i64) {
        self.write(low_byte(value >> 24));
        self.write(low_byte(value >> 16));
        self.write(low_byte(value >> 8));
        self.write(low_byte(value));
    }

    fn write_long(&mut self, value: i64) {
        for shift in [56, 48, 40, 32, 24, 16, 8, 0] {
            self.write(low_byte(value >> shift));
        }
    }

    /// Writes an IEEE-754 double (Java `writeDouble`).
    pub fn write_double(&mut self, value: f64) {
        self.write_long(value.to_bits().cast_signed());
    }

    /// Writes U29 (Java `writeU29`): the value is masked to
    /// 29 bits first (`Amf3OutputStream.java:160`), so
    /// negative `Long`s encode two's-complement low bits.
    pub fn write_u29(&mut self, value: i64) {
        const USE_NEXT_BYTE_FLAG: i64 = 0x80;
        const SEVEN_BITS_MASK: i64 = 0x7f;
        const EIGHT_BITS_MASK: i64 = 0xff;
        let value = value & 0x3FFF_FFFF;
        if value <= 0x7F {
            self.write(low_byte(value));
        } else if value <= 0x3FFF {
            self.write(low_byte(
                ((value >> 7) & SEVEN_BITS_MASK) | USE_NEXT_BYTE_FLAG,
            ));
            self.write(low_byte(value & SEVEN_BITS_MASK));
        } else if value <= 0x1F_FFFF {
            self.write(low_byte(
                ((value >> 14) & SEVEN_BITS_MASK) | USE_NEXT_BYTE_FLAG,
            ));
            self.write(low_byte(
                ((value >> 7) & SEVEN_BITS_MASK) | USE_NEXT_BYTE_FLAG,
            ));
            self.write(low_byte(value & SEVEN_BITS_MASK));
        } else {
            self.write(low_byte(
                ((value >> 21) & SEVEN_BITS_MASK) | USE_NEXT_BYTE_FLAG,
            ));
            self.write(low_byte(
                ((value >> 14) & SEVEN_BITS_MASK) | USE_NEXT_BYTE_FLAG,
            ));
            self.write(low_byte(
                ((value >> 7) & SEVEN_BITS_MASK) | USE_NEXT_BYTE_FLAG,
            ));
            self.write(low_byte(value & EIGHT_BITS_MASK));
        }
    }

    /// Writes a UTF-8 variable-length string (Java
    /// `writeUtf8Vr`): tabled strings encode as references;
    /// the empty string is never tabled.
    pub fn write_utf8_vr(&mut self, value: &str, string_table: &mut Vec<String>) {
        if let Some(index) = string_table.iter().position(|entry| entry == value) {
            self.write_u29(count_i64(index) << 1);
        } else {
            if !value.is_empty() {
                string_table.push(value.to_string());
            }
            self.write_u29((count_i64(value.len()) << 1) | NO_REFERENCE_FLAG);
            self.write_bytes(value.as_bytes());
        }
    }

    /// Writes one AMF3 value with fresh reference tables
    /// (Java `writeValue(Object)`).
    pub fn write_value(&mut self, value: &Amf3Value) -> Amf3WriteResult<()> {
        self.write_value_with_serializers(value, &Serializers::new())
    }

    /// Writes one AMF3 value with serializers and fresh
    /// reference tables (Java `writeValue(Object, Map)`).
    pub fn write_value_with_serializers(
        &mut self,
        value: &Amf3Value,
        serializers: &Serializers,
    ) -> Amf3WriteResult<()> {
        let mut string_table: Vec<String> = Vec::new();
        let mut traits_table: Vec<Traits> = Vec::new();
        let mut object_table: Vec<Amf3Value> = Vec::new();
        self.write_value_full(
            value,
            serializers,
            &mut string_table,
            &mut traits_table,
            &mut object_table,
        )
    }

    /// Writes one AMF3 value into caller-supplied reference
    /// tables (Java `writeValue(Object, Map, List, List, List)`).
    pub fn write_value_full(
        &mut self,
        value: &Amf3Value,
        serializers: &Serializers,
        string_table: &mut Vec<String>,
        traits_table: &mut Vec<Traits>,
        object_table: &mut Vec<Amf3Value>,
    ) -> Amf3WriteResult<()> {
        value_writes::write_value(
            self,
            value,
            serializers,
            string_table,
            traits_table,
            object_table,
        )
    }
}
