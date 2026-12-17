// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.EnableDebugger2Tag`.
//!
//! The `PasswordTag` implementation ports
//! Java `setPassword`/`hasPassword` via
//! `MD5Crypt.crypt(password, 2)`, including the
//! upstream quirk that `hasPassword` compares
//! against a freshly random-salted crypt (so it
//! almost always returns false); Java would NPE
//! on a null hash, the port returns false.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::helpers::md5_crypt::crypt_random_salt_default;
use crate::flash::swf_input_stream::SwfInputStream;

use super::base::password_tag::PasswordTag;
use super::tag::Tag;

/// EnableDebugger2 tag (Java `EnableDebugger2Tag`).
#[derive(Debug, Clone)]
pub struct EnableDebugger2Tag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Reserved UI16 (Java `reserved`).
    pub reserved: i32,
    /// Password hash (Java `passwordHash`; `None`
    /// for Java `null`).
    pub password_hash: Option<String>,
}

impl EnableDebugger2Tag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 64;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "EnableDebugger2";

    /// Fresh tag (Java `(SWF)` constructor;
    /// `setPassword("")`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            reserved: 0,
            password_hash: Some(crypt_random_salt_default("", 2)),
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

impl Default for EnableDebugger2Tag {
    fn default() -> Self {
        Self::new()
    }
}

impl PasswordTag for EnableDebugger2Tag {
    fn set_password(&mut self, password: &str) {
        // Java MD5Crypt.crypt(password, 2) (random 2-char salt).
        self.password_hash = Some(crypt_random_salt_default(password, 2));
    }

    fn has_password(&self, password: &str) -> bool {
        // Upstream compares against a freshly random-salted crypt;
        // preserved faithfully (almost always false). Java NPEs on
        // a null hash; the port returns false.
        let computed = crypt_random_salt_default(password, 2);
        self.password_hash.as_deref() == Some(computed.as_str())
    }
}
