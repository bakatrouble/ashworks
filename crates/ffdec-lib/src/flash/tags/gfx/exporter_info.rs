// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.gfx.ExporterInfo`
//! (serialization deferred).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::super::tag::Tag;

/// ExporterInfo GFX tag (Java `ExporterInfo`).
#[derive(Debug, Clone)]
pub struct ExporterInfo {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Exporter version (Java `version`).
    pub version: i32,
    /// Flags (Java `flags`; present for
    /// version >= 0x10a upstream).
    pub flags: i64,
    /// Bitmap format (Java `bitmapFormat`).
    pub bitmap_format: i32,
    /// Prefix (Java `prefix`, netstring).
    pub prefix: String,
    /// SWF name (Java `swfName`, netstring).
    pub swf_name: String,
    /// Code offsets (Java `codeOffsets`; tail
    /// when bytes remain).
    pub code_offsets: Vec<i64>,
}

impl ExporterInfo {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 1000;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "ExporterInfo";

    /// Fresh tag (Java `(SWF)` constructor defaults).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            version: 0,
            flags: 0,
            bitmap_format: 0,
            prefix: String::new(),
            swf_name: String::new(),
            code_offsets: Vec::new(),
        }
    }

    /// From parsed bytes (Java `(sis, data)` ctor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let version = sis.read_ui16()?;
        let flags = if version >= 0x10a {
            sis.read_ui32()?
        } else {
            0
        };
        let bitmap_format = sis.read_ui16()?;
        let prefix = sis.read_net_string()?;
        let swf_name = sis.read_net_string()?;
        let mut code_offsets: Vec<i64> = Vec::new();
        if sis.available() > 0 {
            let num_code_offsets = sis.read_ui16()?;
            for _ in 0..num_code_offsets.max(0) {
                code_offsets.push(sis.read_ui32()?);
            }
        }
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            version,
            flags,
            bitmap_format,
            prefix,
            swf_name,
            code_offsets,
        })
    }
}

impl Default for ExporterInfo {
    fn default() -> Self {
        Self::new()
    }
}
