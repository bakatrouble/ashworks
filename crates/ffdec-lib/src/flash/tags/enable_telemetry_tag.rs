// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.EnableTelemetryTag`.
//!
//! Documented deferrals: the `PasswordTag`
//! implementation (SHA-256 `passwordHash` in the
//! fresh constructor) waits for a SHA-256/MD5Crypt
//! port; fresh tags port `password_hash` as `None`
//! here. The upstream length warning log is
//! skipped (no logging port).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::tag::Tag;

/// EnableTelemetry tag (Java `EnableTelemetryTag`).
#[derive(Debug, Clone)]
pub struct EnableTelemetryTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Reserved UB[16] (Java `reserved`).
    pub reserved: i32,
    /// Password hash hex (Java `passwordHash`;
    /// `None` when absent).
    pub password_hash: Option<String>,
}

impl EnableTelemetryTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 93;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "EnableTelemetry";

    /// Fresh tag (Java `(SWF)` constructor;
    /// `sha256("")` deferred — see module doc).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            reserved: 0,
            password_hash: None,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        #[allow(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the UB[16] reserved long"
        )]
        let reserved = sis.read_ub(16)? as i32;
        let password_hash = if sis.available() > 0 {
            let bytes = sis.read_bytes_ex(32)?;
            Some(bytes_to_hex(&bytes))
        } else {
            None
        };
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            reserved,
            password_hash,
        })
    }
}

impl Default for EnableTelemetryTag {
    fn default() -> Self {
        Self::new()
    }
}

/// Java `Helper.byteArrayToHex` (two lowercase hex
/// digits per byte).
fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut result = String::new();
    for byte in bytes {
        let _ = core::fmt::Write::write_fmt(&mut result, format_args!("{byte:02x}"));
    }
    result
}
