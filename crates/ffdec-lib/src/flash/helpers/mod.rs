// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.helpers` — only the writer
//! types the graph decompiler prints through.

/// Byte-array range (defined in `numconv::byte_array_range`);
/// re-exported here for the existing path.
pub use crate::numconv::byte_array_range;
pub mod code_formatting;
pub mod collections;
/// Highlight types (defined in `graph::hilight` beside
/// `TargetBase`, their graph consumer); re-exported here
/// for the existing `helpers::hilight` path.
pub use crate::graph::hilight;
pub mod jpeg_fixer;
/// MD5-crypt helpers (defined in `ffdec_swf::helpers::md5_crypt`,
/// the leaf container crate); re-exported here for the
/// existing path.
pub use ffdec_swf::helpers::md5_crypt;
pub mod swf_decompiler_plugin;
/// UTF-8 codec (defined in `numconv::utf8_codec`, the
/// numeric leaf); re-exported here for the existing
/// `helpers::utf8_codec` path.
pub use crate::numconv::utf8_codec;

use std::collections::HashMap;

/// Byte-to-hex formatting (defined in
/// `numconv::byte_hex`); re-exported here for the existing
/// `helpers::byte_to_hex` path.
pub use crate::numconv::byte_hex::byte_to_hex;

/// Counter-backed generated identifier (Java
/// `Helper.getNextId`, `Helper.java:1790-1804`):
/// first call for a prefix puts 1 and returns the
/// prefix (suffixed `_1` when `add_first`),
/// later calls increment.
pub fn get_next_id<S: std::hash::BuildHasher>(
    str: &str,
    last_ids: &mut HashMap<String, i32, S>,
    add_first: bool,
) -> String {
    match last_ids.get_mut(str) {
        None => {
            last_ids.insert(str.to_string(), 1);
            if add_first {
                format!("{str}_1")
            } else {
                str.to_string()
            }
        }
        Some(count) => {
            *count += 1;
            format!("{str}_{count}")
        }
    }
}
