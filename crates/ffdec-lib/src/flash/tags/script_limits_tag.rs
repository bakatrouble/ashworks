// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.ScriptLimitsTag`.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::tag::Tag;

/// ScriptLimits tag (Java `ScriptLimitsTag`).
#[derive(Debug, Clone)]
pub struct ScriptLimitsTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Max recursion depth (Java
    /// `maxRecursionDepth`).
    pub max_recursion_depth: i32,
    /// Script timeout seconds (Java
    /// `scriptTimeoutSeconds`).
    pub script_timeout_seconds: i32,
}

impl ScriptLimitsTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 65;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "ScriptLimits";

    /// Fresh tag (Java `(SWF)` constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            max_recursion_depth: 0,
            script_timeout_seconds: 0,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let max_recursion_depth = sis.read_ui16()?;
        let script_timeout_seconds = sis.read_ui16()?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            max_recursion_depth,
            script_timeout_seconds,
        })
    }
}

impl Default for ScriptLimitsTag {
    fn default() -> Self {
        Self::new()
    }
}
