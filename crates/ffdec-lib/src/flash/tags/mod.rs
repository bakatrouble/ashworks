// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.tags`
//! (tag model). The reflective
//! `readData`/`getData` serialization machinery
//! and the 175 concrete tag classes land in later
//! slices; this module starts with the `Tag` data
//! core and the unresolved-stub representation
//! `SWFInputStream.readTag` produces.

pub mod base;
pub mod end_tag;
pub mod resolve_tag;
pub mod show_frame_tag;
pub mod tag;
pub mod tag_stub;
pub mod unknown_tag;
