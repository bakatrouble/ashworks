// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.EnableDebuggerTag`.
//!
//! Documented deferrals: the `PasswordTag`
//! implementation (needs `MD5Crypt`); the fresh
//! constructor's `setPassword("")` hash therefore
//! ports as `None` here (from-data absence is also
//! `None`, matching Java `null`).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::tag::Tag;

/// EnableDebugger tag (Java `EnableDebuggerTag`).
#[derive(Debug, Clone)]
pub struct EnableDebuggerTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Reserved UI16 (Java `reserved`).
    pub reserved: i32,
    /// Password hash (Java `passwordHash`; `None`
    /// for Java `null`).
    pub password_hash: Option<String>,
}

impl EnableDebuggerTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 58;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "EnableDebugger";

    /// Fresh tag (Java `(SWF)` constructor; the
    /// `setPassword("")` MD5Crypt step is deferred
    /// — see module doc).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            reserved: 0,
            password_hash: None,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor; available-guarded reads
    /// preserved).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let reserved = if sis.available() > 0 {
            sis.read_ui16()?
        } else {
            0
        };
        let password_hash = if sis.available() > 0 {
            Some(sis.read_string()?)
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

impl Default for EnableDebuggerTag {
    fn default() -> Self {
        Self::new()
    }
}
