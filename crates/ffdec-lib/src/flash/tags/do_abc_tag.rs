// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.DoABCTag`.
//! Unlike `DoABC2Tag`, the tag-72 payload is the
//! raw ABC stream directly (no flags/name —
//! upstream `readData` feeds the payload to the
//! ABC reader as-is).
//!
//! Documented deviations: the decoded ABC uses
//! the in-tree `ash_abc_core::structured::Abc` (Java
//! `ABC` object model deferred); the raw payload
//! range is retained as `abc_data` (Java discards
//! it after parsing into `ABC`).

use ash_abc_core::structured::Abc;

use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::swf_open_exception::SwfOpenException;

use super::abc_container_tag::AbcContainerTag;
use super::tag::Tag;
use super::tag_stub::remaining_payload_range;

/// DoABC tag (Java `DoABCTag`).
#[derive(Debug, Clone)]
pub struct DoAbcTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Raw ABC payload (Java parses it into `ABC`
    /// and discards the bytes).
    pub abc_data: ByteArrayRange,
    /// Decoded ABC (Java `abc`).
    pub abc: Option<Abc>,
}

impl DoAbcTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 72;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DoABC";

    /// Fresh tag (Java `(SWF)` constructor:
    /// `abc = new ABC(this)` — empty; ports as
    /// `None` decoded ABC).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            abc_data: ByteArrayRange::empty(),
            abc: None,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor: remaining payload decoded as
    /// ABC).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, SwfOpenException> {
        let available = sis.available();
        let abc_data = remaining_payload_range(&data, 0, available);
        sis.skip_bytes(available);
        let abc = ash_abc_core::structured::decode_abc(&abc_data.get_range_data())
            .map_err(|err| SwfOpenException::new(&err.to_string()))?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            abc_data,
            abc: Some(abc),
        })
    }
}

impl Default for DoAbcTag {
    fn default() -> Self {
        Self::new()
    }
}

impl AbcContainerTag for DoAbcTag {
    fn get_abc(&self) -> Option<&Abc> {
        self.abc.as_ref()
    }

    fn set_abc(&mut self, abc: Option<Abc>) {
        self.abc = abc;
    }
}
