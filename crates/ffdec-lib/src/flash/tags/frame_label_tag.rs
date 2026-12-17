// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.FrameLabelTag`.

use std::collections::HashMap;

use crate::flash::abc::avm2::instructions::asm_render::escape_pcode_string;
use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::tag::Tag;

/// FrameLabel tag (Java `FrameLabelTag`).
#[derive(Debug, Clone)]
pub struct FrameLabelTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Frame label name (Java `name`).
    pub name: String,
    /// Named anchor flag (Java `namedAnchor`).
    pub named_anchor: bool,
}

impl FrameLabelTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 43;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "FrameLabel";

    /// Fresh tag (Java `(SWF)` constructor:
    /// `name = "New frame label"`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            name: "New frame label".to_string(),
            named_anchor: false,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let name = sis.read_string()?;
        let mut named_anchor = false;
        if sis.available() > 0 && sis.read_ui8()? == 1 {
            named_anchor = true;
        }
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            name,
            named_anchor,
        })
    }

    /// Label name (Java `getLabelName`).
    #[must_use]
    pub fn get_label_name(&self) -> &str {
        &self.name
    }

    /// Named anchor flag (Java `isNamedAnchor`).
    #[must_use]
    pub const fn is_named_anchor(&self) -> bool {
        self.named_anchor
    }

    /// Name properties (Java `getNameProperties`:
    /// quoted `name` when non-empty).
    #[must_use]
    pub fn get_name_properties(&self) -> HashMap<String, String> {
        let mut ret = self.tag.get_name_properties();
        if !self.name.is_empty() {
            ret.insert(
                "name".to_string(),
                format!("\"{}\"", escape_pcode_string(&self.name)),
            );
        }
        ret
    }
}

impl Default for FrameLabelTag {
    fn default() -> Self {
        Self::new()
    }
}
