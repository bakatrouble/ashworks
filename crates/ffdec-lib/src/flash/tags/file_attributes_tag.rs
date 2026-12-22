// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.FileAttributesTag`.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::tag::Tag;

/// FileAttributes tag (Java `FileAttributesTag`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "FileAttributes header byte: useDirectBlit/useGPU/hasMetadata/useNetwork plus reserved bits are independent SWF flags preserved individually"
)]
#[derive(Debug, Clone)]
pub struct FileAttributesTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Reserved bit (Java `reservedA`).
    pub reserved_a: bool,
    /// Use direct blit (Java `useDirectBlit`).
    pub use_direct_blit: bool,
    /// Use GPU (Java `useGPU`).
    pub use_gpu: bool,
    /// Has metadata (Java `hasMetadata`).
    pub has_metadata: bool,
    /// ActionScript 3 (Java `actionScript3`).
    pub action_script3: bool,
    /// No cross-domain cache (Java
    /// `noCrossDomainCache`).
    pub no_cross_domain_cache: bool,
    /// SWF-relative URLs (Java `swfRelativeUrls`).
    pub swf_relative_urls: bool,
    /// Use network (Java `useNetwork`).
    pub use_network: bool,
    /// Broker product manager (Java
    /// `brokerProductManager`).
    pub broker_product_manager: bool,
    /// Broker local connection (Java
    /// `brokerLocalConnection`).
    pub broker_local_connection: bool,
    /// Reserved bits (Java `reservedC`, UB[22]).
    pub reserved_c: i32,
}

impl FileAttributesTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 69;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "FileAttributes";

    /// Fresh tag (Java `(SWF)` constructor; field
    /// defaults are all false/0).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            reserved_a: false,
            use_direct_blit: false,
            use_gpu: false,
            has_metadata: false,
            action_script3: false,
            no_cross_domain_cache: false,
            swf_relative_urls: false,
            use_network: false,
            broker_product_manager: false,
            broker_local_connection: false,
            reserved_c: 0,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor; the available-bits clamp for
    /// the trailing reserved field is preserved).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let reserved_a = sis.read_ub(1)? == 1;
        let use_direct_blit = sis.read_ub(1)? == 1;
        let use_gpu = sis.read_ub(1)? == 1;
        let has_metadata = sis.read_ub(1)? == 1;
        let action_script3 = sis.read_ub(1)? == 1;
        let no_cross_domain_cache = sis.read_ub(1)? == 1;
        let swf_relative_urls = sis.read_ub(1)? == 1;
        let use_network = sis.read_ub(1)? == 1;
        let (broker_product_manager, broker_local_connection, reserved_c) = if sis.available() > 0 {
            let available_bits = sis.available() * 8 - 2;
            let broker_product_manager = sis.read_ub(1)? == 1;
            let broker_local_connection = sis.read_ub(1)? == 1;
            // UB[22] reserved, clamped to what fits.
            let mut bit_count: i64 = 22;
            if bit_count > available_bits {
                bit_count = available_bits;
            }
            #[expect(
                clippy::cast_possible_truncation,
                reason = "(int) cast of the UB long reserved field"
            )]
            let reserved_c = sis.read_ub(i32::try_from(bit_count).unwrap_or(0))? as i32;
            (broker_product_manager, broker_local_connection, reserved_c)
        } else {
            (false, false, 0)
        };
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            reserved_a,
            use_direct_blit,
            use_gpu,
            has_metadata,
            action_script3,
            no_cross_domain_cache,
            swf_relative_urls,
            use_network,
            broker_product_manager,
            broker_local_connection,
            reserved_c,
        })
    }
}

impl Default for FileAttributesTag {
    fn default() -> Self {
        Self::new()
    }
}
