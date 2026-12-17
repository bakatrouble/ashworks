// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.ImportAssets2Tag`
//! (single-asset `imp` segment landed FLEX-218
//! tags2 slice 3; see `base::import_tag`).

use std::collections::HashMap;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::base::import_tag::ImportTag;
use super::tag::Tag;

/// ImportAssets2 tag (Java `ImportAssets2Tag`).
#[derive(Debug, Clone)]
pub struct ImportAssets2Tag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Import URL (Java `url`).
    pub url: String,
    /// Download-now flag byte (Java `downloadNow`).
    pub download_now: i32,
    /// Has-digest flag byte (Java `hasDigest`).
    pub has_digest: i32,
    /// SHA1 hex (Java `sha1`, present when
    /// `hasDigest == 1`).
    pub sha1: String,
    /// Asset character ids (Java `tags`).
    pub tags: Vec<i32>,
    /// Asset names (Java `names`).
    pub names: Vec<String>,
}

impl ImportAssets2Tag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 71;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "ImportAssets2";

    /// Fresh tag (Java `(SWF)` constructor:
    /// `url = ""`, `downloadNow = 1`, empty lists).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            url: String::new(),
            download_now: 1,
            has_digest: 0,
            sha1: String::new(),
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
        let download_now = sis.read_ui8()?;
        let has_digest = sis.read_ui8()?;
        let sha1 = if has_digest == 1 {
            bytes_to_hex(&sis.read_bytes_ex(20)?)
        } else {
            String::new()
        };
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
            download_now,
            has_digest,
            sha1,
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
    /// ImportAssets2Tag.java:158-171).
    #[must_use]
    pub fn get_name_properties(&self) -> HashMap<String, String> {
        self.import_name_properties(&self.tag.get_name_properties())
    }
}

impl Default for ImportAssets2Tag {
    fn default() -> Self {
        Self::new()
    }
}

impl ImportTag for ImportAssets2Tag {
    fn get_url(&self) -> &str {
        &self.url
    }

    fn set_url(&mut self, url: &str) {
        ImportAssets2Tag::set_url(self, url);
    }

    fn asset_tags(&self) -> &[i32] {
        &self.tags
    }

    fn asset_names(&self) -> &[String] {
        &self.names
    }
}

/// Java `Helper.bytesToHexString` contiguous form
/// via `byteArrayToHex` cache (two lowercase hex
/// digits per byte, no separators).
fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut result = String::new();
    for byte in bytes {
        let _ = core::fmt::Write::write_fmt(&mut result, format_args!("{byte:02x}"));
    }
    result
}
