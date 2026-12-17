// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.ExportAssetsTag`
//! (Java `SymbolClassTypeTag`).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::base::symbol_class_type_tag::SymbolClassTypeTag;
use super::tag::Tag;

/// ExportAssets tag (Java `ExportAssetsTag`).
#[derive(Debug, Clone)]
pub struct ExportAssetsTag {
    /// Base tag state (Java `SymbolClassTypeTag`).
    pub tag: Tag,
    /// Asset character ids (Java `tags`).
    pub tags: Vec<i32>,
    /// Asset names (Java `names`).
    pub names: Vec<String>,
}

impl ExportAssetsTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 56;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "ExportAssets";

    /// Fresh tag (Java `(SWF)` constructor: empty
    /// lists).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            tags: Vec::new(),
            names: Vec::new(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let count = sis.read_ui16()?;
        let mut tags: Vec<i32> = Vec::new();
        let mut names: Vec<String> = Vec::new();
        for _ in 0..count {
            let character_id = sis.read_ui16()?;
            let name = sis.read_string()?;
            tags.push(character_id);
            names.push(name);
        }
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            tags,
            names,
        })
    }
}

impl Default for ExportAssetsTag {
    fn default() -> Self {
        Self::new()
    }
}

impl SymbolClassTypeTag for ExportAssetsTag {
    fn symbol_tags(&self) -> &[i32] {
        &self.tags
    }

    fn symbol_names(&self) -> &[String] {
        &self.names
    }
}
