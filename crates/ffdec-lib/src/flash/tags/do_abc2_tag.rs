// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.DoABC2Tag`
//! (flags + name + ABC payload).
//!
//! Documented deviations: same as `DoABCTag`
//! (in-tree decoded ABC; raw payload retained).

use std::collections::HashMap;

use ash_abc_core::structured::Abc;

use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::swf_open_exception::SwfOpenException;

use super::abc_container_tag::AbcContainerTag;
use super::tag::Tag;
use super::tag_stub::remaining_payload_range;

/// DoABC2 tag (Java `DoABC2Tag`).
#[derive(Debug, Clone)]
pub struct DoAbc2Tag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Flags (Java `flags`, UI32).
    pub flags: i64,
    /// ABC name (Java `name`).
    pub name: String,
    /// Raw ABC payload after flags+name.
    pub abc_data: ByteArrayRange,
    /// Decoded ABC (Java `abc`).
    pub abc: Option<Abc>,
}

impl DoAbc2Tag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 82;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DoABC2";

    /// Fresh tag (Java `(SWF)` constructor:
    /// `name = "New DoABC"`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            flags: 0,
            name: "New DoABC".to_string(),
            abc_data: ByteArrayRange::empty(),
            abc: None,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, SwfOpenException> {
        let flags = sis
            .read_ui32()
            .map_err(|end| SwfOpenException::new(&end.message))?;
        let name = sis
            .read_string()
            .map_err(|end| SwfOpenException::new(&end.message))?;
        let consumed = sis.get_pos();
        let available = sis.available();
        let abc_data = remaining_payload_range(&data, consumed, available);
        sis.skip_bytes(available);
        let abc = ash_abc_core::structured::decode_abc(&abc_data.get_range_data())
            .map_err(|err| SwfOpenException::new(&err.to_string()))?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            flags,
            name,
            abc_data,
            abc: Some(abc),
        })
    }

    /// Name properties (Java `getNameProperties`:
    /// `nm` when the name is non-empty).
    #[must_use]
    pub fn get_name_properties(&self) -> HashMap<String, String> {
        let mut ret = self.tag.get_name_properties();
        if !self.name.is_empty() {
            ret.insert("nm".to_string(), self.name.clone());
        }
        ret
    }
}

impl Default for DoAbc2Tag {
    fn default() -> Self {
        Self::new()
    }
}

impl AbcContainerTag for DoAbc2Tag {
    fn get_abc(&self) -> Option<&Abc> {
        self.abc.as_ref()
    }

    fn set_abc(&mut self, abc: Option<Abc>) {
        self.abc = abc;
    }
}
