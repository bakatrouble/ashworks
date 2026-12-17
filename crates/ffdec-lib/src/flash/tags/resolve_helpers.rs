// SPDX-License-Identifier: LGPL-3.0-or-later
//! Resolver helpers (layout split of
//! `resolve_tag`): payload-stream construction,
//! remainder capture and the error-erasure shim.

use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::resolved_tag::ResolvedTag;
use super::tag::Tag;
use super::tag_stub::TagStub;

/// Original range of the stub (empty fallback for
/// manually built stubs without one).
pub(crate) fn data_range(stub: &TagStub) -> ByteArrayRange {
    stub.tag
        .original_range
        .clone()
        .unwrap_or_else(ByteArrayRange::empty)
}

/// Payload stream over the shared array (Java
/// `tag.getDataStream()`).
pub(crate) fn payload_stream(stub: &TagStub) -> SwfInputStream<'_> {
    let array: &[u8] = stub
        .tag
        .original_range
        .as_ref()
        .map_or(&[][..], ByteArrayRange::get_array);
    stub.data_stream(array)
}

/// Java remainder capture after the concrete
/// constructor: unread payload becomes
/// `remainingData`.
pub(crate) fn finish_remaining(stub: &TagStub, tag: &mut Tag, stream: &SwfInputStream<'_>) {
    let remaining = stream.available();
    if remaining > 0
        && let Some(payload) = stub.payload_range()
    {
        let consumed = i64::try_from(stub.data_length).unwrap_or(i64::MAX) - remaining;
        tag.remaining_data = Some(payload.get_sub_range(
            usize::try_from(consumed).unwrap_or(0),
            usize::try_from(remaining).unwrap_or(0),
        ));
    }
}

/// Resolves one stub through a payload-reading
/// constructor (Java `new XTag(sis, data)` +
/// remainder capture; errors fall back to the
/// stub like Java's `readTagList` catch).
pub(crate) fn resolve_with<T>(
    stub: &TagStub,
    data: ByteArrayRange,
    build: impl FnOnce(&mut SwfInputStream<'_>, ByteArrayRange) -> Result<T, swf_error::AnyError>,
    wrap: impl FnOnce(T) -> ResolvedTag,
) -> ResolvedTag {
    let mut stream = payload_stream(stub);
    match build(&mut stream, data) {
        Ok(concrete) => {
            let mut resolved = wrap(concrete);
            finish_remaining(stub, resolved.tag_mut(), &stream);
            resolved
        }
        Err(_) => ResolvedTag::Error(stub.clone()),
    }
}

/// Error-erasure shim for `resolve_with` (both
/// port error types convert here).
pub(crate) mod swf_error {
    use crate::flash::end_of_stream_exception::EndOfStreamException;
    use crate::flash::swf_open_exception::SwfOpenException;

    /// Any constructor error (payload discarded:
    /// the resolver falls back to the stub like
    /// Java's catch, losing the detail).
    #[derive(Debug)]
    pub enum AnyError {
        /// End of stream.
        End,
        /// SWF open failure.
        Open,
    }

    impl From<EndOfStreamException> for AnyError {
        fn from(_error: EndOfStreamException) -> Self {
            Self::End
        }
    }

    impl From<SwfOpenException> for AnyError {
        fn from(_error: SwfOpenException) -> Self {
            Self::Open
        }
    }
}

/// Resolves a tag whose constructor reads nothing
/// (Java empty `readData`): builds from the range
/// and captures the whole payload as remainder.
pub(crate) fn resolve_empty(
    stub: &TagStub,
    data: ByteArrayRange,
    build: impl FnOnce(ByteArrayRange) -> ResolvedTag,
) -> ResolvedTag {
    let stream = payload_stream(stub);
    let mut resolved = build(data);
    finish_remaining(stub, resolved.tag_mut(), &stream);
    resolved
}
