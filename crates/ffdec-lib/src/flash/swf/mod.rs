// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.SWF`, split for
//! the layout limit: `decompress` (header bytes +
//! decompression, incl. Harman dispatch),
//! `tag_list` (header fields + stub list),
//! `tag_resolve` (parallel tag-resolution seam),
//! `characters` (character-index collection),
//! and `container` (the `Swf` container model).

pub mod assign;
pub mod characters;
pub mod container;
pub mod decompress;
pub mod obfuscated_identifiers;
pub mod save;
pub mod tag_list;
pub mod tag_resolve;

pub use container::Swf;
pub use decompress::{decompress, get_header_bytes};
pub use save::compress;
pub use tag_list::{SwfTagList, parse_tag_list};
