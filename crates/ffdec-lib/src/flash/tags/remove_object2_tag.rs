// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.RemoveObject2Tag`
//! (Java `RemoveTag`; depth only).

use std::collections::HashMap;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::base::depth_tag::DepthTag;
use super::base::remove_tag::RemoveTag;
use super::tag::Tag;

/// RemoveObject2 tag (Java `RemoveObject2Tag`).
#[derive(Debug, Clone)]
pub struct RemoveObject2Tag {
    /// Base tag state (Java `RemoveTag` superclass).
    pub tag: Tag,
    /// Depth (Java `depth`).
    pub depth: i32,
}

impl RemoveObject2Tag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 28;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "RemoveObject2";

    /// Fresh tag (Java `(SWF)` constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            depth: 0,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let depth = sis.read_ui16()?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            depth,
        })
    }

    /// Name properties (Java inherited from
    /// `RemoveTag`).
    #[must_use]
    pub fn get_name_properties(&self) -> HashMap<String, String> {
        self.remove_name_properties(&self.tag.get_name_properties())
    }

    /// Export file name (Java inherited from
    /// `RemoveTag`).
    #[must_use]
    pub fn get_export_file_name(&self) -> String {
        self.remove_export_file_name(self.tag.get_export_file_name())
    }

    /// Name properties with export context (Java
    /// `RemoveTag.getNameProperties`,
    /// RemoveTag.java:44-57; character id is -1
    /// here, so `SWF.getExportName(-1)` is
    /// normally null).
    #[must_use]
    pub fn get_name_properties_with_export(
        &self,
        export_name: Option<&str>,
    ) -> HashMap<String, String> {
        self.remove_name_properties_with_export(&self.tag.get_name_properties(), export_name)
    }

    /// Export file name with export context
    /// (Java `RemoveTag.getExportFileName`,
    /// RemoveTag.java:60-73).
    #[must_use]
    pub fn get_export_file_name_with_export(&self, export_name: Option<&str>) -> String {
        self.remove_export_file_name_with_export(self.tag.get_export_file_name(), export_name)
    }
}

impl Default for RemoveObject2Tag {
    fn default() -> Self {
        Self::new()
    }
}

impl DepthTag for RemoveObject2Tag {
    fn get_depth(&self) -> i32 {
        self.depth
    }

    fn set_depth(&mut self, depth: i32) {
        self.depth = depth;
    }
}

impl RemoveTag for RemoveObject2Tag {}
