// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.ProductInfoTag`
//! (serialization deferred with the reflective tag
//! machinery).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::tag::Tag;

/// ProductInfo tag (Java `ProductInfoTag`;
/// SWF v7+ variant of id 41).
#[derive(Debug, Clone)]
pub struct ProductInfoTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Product id (Java `productID`).
    pub product_id: i64,
    /// Edition (Java `edition`).
    pub edition: i64,
    /// Major version (Java `majorVersion`).
    pub major_version: i32,
    /// Minor version (Java `minorVersion`).
    pub minor_version: i32,
    /// Build low word (Java `buildLow`).
    pub build_low: i64,
    /// Build high word (Java `buildHigh`).
    pub build_high: i64,
    /// Compilation date low word (Java
    /// `compilationDateLow`).
    pub compilation_date_low: i64,
    /// Compilation date high word (Java
    /// `compilationDateHigh`).
    pub compilation_date_high: i64,
}

impl ProductInfoTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 41;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "ProductInfo";

    /// Fresh tag (Java `(SWF)` constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            product_id: 0,
            edition: 0,
            major_version: 0,
            minor_version: 0,
            build_low: 0,
            build_high: 0,
            compilation_date_low: 0,
            compilation_date_high: 0,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let product_id = sis.read_ui32()?;
        let edition = sis.read_ui32()?;
        let major_version = sis.read_ui8()?;
        let minor_version = sis.read_ui8()?;
        let build_low = sis.read_ui32()?;
        let build_high = sis.read_ui32()?;
        let compilation_date_low = sis.read_ui32()?;
        let compilation_date_high = sis.read_ui32()?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            product_id,
            edition,
            major_version,
            minor_version,
            build_low,
            build_high,
            compilation_date_low,
            compilation_date_high,
        })
    }
}

impl Default for ProductInfoTag {
    fn default() -> Self {
        Self::new()
    }
}
