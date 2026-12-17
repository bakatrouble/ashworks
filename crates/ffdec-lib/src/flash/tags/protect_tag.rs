// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.ProtectTag`.
//!
//! The `PasswordTag` implementation ports
//! Java `setPassword`/`hasPassword` via
//! `MD5Crypt.crypt(password, 2)`, including the
//! upstream quirk that `hasPassword` compares
//! against a freshly random-salted crypt (so it
//! almost always returns false).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::helpers::md5_crypt::crypt_random_salt_default;
use crate::flash::swf_input_stream::SwfInputStream;

use super::base::password_tag::PasswordTag;
use super::tag::Tag;

/// Protect tag (Java `ProtectTag`).
#[derive(Debug, Clone)]
pub struct ProtectTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Reserved UI16 (Java `reserved`).
    pub reserved: i32,
    /// Password hash (Java `passwordHash`).
    pub password_hash: String,
}

impl ProtectTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 24;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "Protect";

    /// Fresh tag (Java `(SWF)` constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            reserved: 0,
            password_hash: String::new(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor; available-guarded reads
    /// preserved).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let mut reserved: i32 = 0;
        if sis.available() > 0 {
            reserved = sis.read_ui16()?;
        }
        let password_hash = if sis.available() > 0 {
            sis.read_string()?
        } else {
            String::new()
        };
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            reserved,
            password_hash,
        })
    }
}

impl Default for ProtectTag {
    fn default() -> Self {
        Self::new()
    }
}

impl PasswordTag for ProtectTag {
    fn set_password(&mut self, password: &str) {
        // Java MD5Crypt.crypt(password, 2) (random 2-char salt).
        self.password_hash = crypt_random_salt_default(password, 2);
    }

    fn has_password(&self, password: &str) -> bool {
        // Upstream compares against a freshly random-salted crypt;
        // preserved faithfully (almost always false).
        self.password_hash == crypt_random_salt_default(password, 2)
    }
}
