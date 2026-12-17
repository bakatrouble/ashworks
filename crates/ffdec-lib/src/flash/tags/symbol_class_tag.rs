// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.SymbolClassTag`
//! (Java `SymbolClassTypeTag`).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::base::symbol_class_type_tag::SymbolClassTypeTag;
use super::tag::Tag;

/// SymbolClass tag (Java `SymbolClassTag`).
#[derive(Debug, Clone)]
pub struct SymbolClassTag {
    /// Base tag state (Java `SymbolClassTypeTag`).
    pub tag: Tag,
    /// Symbol character ids (Java `tags`).
    pub tags: Vec<i32>,
    /// Symbol class names (Java `names`).
    pub names: Vec<String>,
}

impl SymbolClassTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 76;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "SymbolClass";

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
        let num_symbols = sis.read_ui16()?;
        let mut tags: Vec<i32> = Vec::new();
        let mut names: Vec<String> = Vec::new();
        for _ in 0..num_symbols {
            let tag_id = sis.read_ui16()?;
            let class_name = sis.read_string()?;
            tags.push(tag_id);
            names.push(class_name);
        }
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            tags,
            names,
        })
    }
}

impl Default for SymbolClassTag {
    fn default() -> Self {
        Self::new()
    }
}

impl SymbolClassTypeTag for SymbolClassTag {
    fn symbol_tags(&self) -> &[i32] {
        &self.tags
    }

    fn symbol_names(&self) -> &[String] {
        &self.names
    }
}
