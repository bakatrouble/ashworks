// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (skeleton) of `SWFInputStream.resolveTag`:
//! dispatch on tag id to the ported concrete
//! classes, falling back to `UnknownTag` (the Java
//! default branch). Unported ids resolve as
//! `Unknown` until their slices land — the switch
//! grows id by id, mirroring upstream ordering.
//!
//! Documented deviations: Java runs the concrete
//! constructor over the payload stream and then
//! captures any unread remainder into
//! `remainingData`; ported constructors here read
//! nothing, so a non-empty payload becomes
//! `remainingData` exactly as upstream (payload
//! window over the shared array). Java's
//! error fallback to a `TagStub("Error")` happens
//! in `readTagList` on exceptions; ported
//! constructors are infallible in this slice.

use crate::flash::helpers::byte_array_range::ByteArrayRange;

use super::end_tag::EndTag;
use super::show_frame_tag::ShowFrameTag;
use super::tag::Tag;
use super::tag_stub::TagStub;
use super::unknown_tag::UnknownTag;

/// Resolved tag (Java `resolveTag` return).
#[derive(Debug, Clone)]
pub enum ResolvedTag {
    /// End tag (id 0).
    End(EndTag),
    /// ShowFrame tag (id 1).
    ShowFrame(ShowFrameTag),
    /// Fallback for unported ids.
    Unknown(UnknownTag),
}

impl ResolvedTag {
    /// Base tag state.
    #[must_use]
    pub const fn tag(&self) -> &Tag {
        match self {
            Self::End(tag) => &tag.tag,
            Self::ShowFrame(tag) => &tag.tag,
            Self::Unknown(tag) => &tag.tag,
        }
    }

    /// Mutable base tag state.
    pub const fn tag_mut(&mut self) -> &mut Tag {
        match self {
            Self::End(tag) => &mut tag.tag,
            Self::ShowFrame(tag) => &mut tag.tag,
            Self::Unknown(tag) => &mut tag.tag,
        }
    }
}

/// Java remainder capture after a concrete
/// constructor that read nothing: unread payload
/// becomes `remainingData`.
fn apply_remaining_data(stub: &TagStub, tag: &mut Tag) {
    if stub.data_length > 0 {
        tag.remaining_data = stub.payload_range();
    }
}

/// Resolves one stub (Java `resolveTag` switch,
/// ported prefix).
#[must_use]
pub fn resolve_tag(stub: &TagStub) -> ResolvedTag {
    let data = stub
        .tag
        .original_range
        .clone()
        .unwrap_or_else(ByteArrayRange::empty);
    match stub.tag.id {
        EndTag::ID => {
            let mut resolved = ResolvedTag::End(EndTag::from_data(data));
            apply_remaining_data(stub, resolved.tag_mut());
            resolved
        }
        ShowFrameTag::ID => {
            let mut resolved = ResolvedTag::ShowFrame(ShowFrameTag::from_data(data));
            apply_remaining_data(stub, resolved.tag_mut());
            resolved
        }
        _ => ResolvedTag::Unknown(UnknownTag::from_stub(stub)),
    }
}
