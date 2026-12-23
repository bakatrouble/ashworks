// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (growing) of `SWFInputStream.resolveTag`:
//! dispatch on tag id to the ported concrete
//! classes, falling back to `UnknownTag` (the Java
//! default branch). Unported ids resolve as
//! `Unknown` until their slices land — the switch
//! grows id by id, mirroring upstream ordering.
//! The arm-for-arm match lives in
//! `resolve_tag_match` (layout split); this module
//! owns the version-gated id-41 dispatch.
//!
//! Java runs the concrete constructor over the
//! payload stream and then captures any unread
//! remainder into `remainingData`; the port keeps
//! that via `finish_remaining`. Java catches
//! constructor exceptions in `readTagList` and
//! falls back to the stub; the port's `Error`
//! variant carries it (documented).

use super::product_info_tag::ProductInfoTag;
use super::resolve_tag_match::resolve_tag_match;
use super::serial_number_tag::SerialNumberTag;
use super::tag_stub::TagStub;

pub use super::resolved_tag::ResolvedTag;

use super::tag_stub_resolution::{data_range, resolve_with};

/// Resolves one stub without SWF context (Java
/// `resolveTag` with `swf == null`).
#[must_use]
pub fn resolve_tag(stub: &TagStub) -> ResolvedTag {
    resolve_tag_with_version(stub, None)
}

/// Resolves one stub given the SWF version (Java
/// `resolveTag` reads `swf.version`; `None`
/// mirrors the Java `swf == null` branch).
/// Id 41 is version-gated upstream:
/// `swf == null || version >= 7` selects
/// `ProductInfoTag`, otherwise `SerialNumberTag`.
#[must_use]
pub fn resolve_tag_with_version(stub: &TagStub, version: Option<i32>) -> ResolvedTag {
    if stub.tag.id == ProductInfoTag::ID {
        let data = data_range(stub);
        if version.is_none_or(|v| v >= 7) {
            return resolve_with(
                stub,
                data,
                |sis, data| Ok(ProductInfoTag::from_data(sis, data)?),
                ResolvedTag::ProductInfo,
            );
        }
        return resolve_with(
            stub,
            data,
            |sis, data| Ok(SerialNumberTag::from_data(sis, data)?),
            ResolvedTag::SerialNumber,
        );
    }
    resolve_tag_match(stub)
}
