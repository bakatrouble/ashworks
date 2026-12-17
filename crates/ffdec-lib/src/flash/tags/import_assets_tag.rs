// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.ImportAssetsTag`
//! (single-asset `imp` name segment landed
//! FLEX-218 tags2 slice 3; SWF `None` printable
//! deviation — see `base::import_tag`).

use std::collections::HashMap;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::base::import_tag::ImportTag;
use super::tag::Tag;

/// ImportAssets tag (Java `ImportAssetsTag`).
#[derive(Debug, Clone)]
pub struct ImportAssetsTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Import URL (Java `url`).
    pub url: String,
    /// Asset character ids (Java `tags`).
    pub tags: Vec<i32>,
    /// Asset names (Java `names`).
    pub names: Vec<String>,
}

impl ImportAssetsTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 57;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "ImportAssets";

    /// Fresh tag (Java `(SWF)` constructor:
    /// `url = ""`, empty lists).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            url: String::new(),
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
        let url = sis.read_string()?;
        let count = sis.read_ui16()?;
        let mut tags: Vec<i32> = Vec::new();
        let mut names: Vec<String> = Vec::new();
        for _ in 0..count {
            let char_id = sis.read_ui16()?;
            let tag_name = sis.read_string()?;
            tags.push(char_id);
            names.push(tag_name);
        }
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            url,
            tags,
            names,
        })
    }

    /// Sets the URL and marks modified (Java
    /// `setUrl`).
    pub fn set_url(&mut self, url: &str) {
        self.url = url.to_string();
        self.tag.set_modified(true);
    }

    /// Name properties (Java `getNameProperties`,
    /// ImportAssetsTag.java:139-152).
    #[must_use]
    pub fn get_name_properties(&self) -> HashMap<String, String> {
        self.import_name_properties(&self.tag.get_name_properties())
    }
}

impl Default for ImportAssetsTag {
    fn default() -> Self {
        Self::new()
    }
}

impl ImportTag for ImportAssetsTag {
    fn get_url(&self) -> &str {
        &self.url
    }

    fn set_url(&mut self, url: &str) {
        ImportAssetsTag::set_url(self, url);
    }

    fn asset_tags(&self) -> &[i32] {
        &self.tags
    }

    fn asset_names(&self) -> &[String] {
        &self.names
    }
}
