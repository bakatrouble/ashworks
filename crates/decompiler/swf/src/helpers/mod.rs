// SPDX-License-Identifier: LGPL-3.0-or-later
//! Support types used by the FFDec decompiler port
//! (`com.jpexs.helpers`), ported only where the decompiler part needs
//! them.

pub mod code_formatting;
pub mod file_name;
pub mod jpeg_fixer;
pub mod md5_crypt;
pub mod reference;

use std::collections::HashMap;

/// Counter-backed generated identifier (Java
/// `Helper.getNextId`, `Helper.java:1790-1804`):
/// first call for a prefix puts 1 and returns the
/// prefix (suffixed `_1` when `add_first`),
/// later calls increment.
#[must_use]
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

/// Last element of a slice the caller has already
/// checked non-empty. Invariant: the guarded length
/// checks at the call sites (short-circuit emptiness
/// tests and explicit `is_empty` returns) make the
/// `None` case unreachable.
#[must_use]
pub fn expect_last<T>(slice: &[T]) -> &T {
    slice.last().unwrap_or_else(|| panic!("{}", "checked"))
}

/// A value the caller has already checked present
/// (guarded `is_some` tests and short-circuit flags at
/// the call sites make the `None` case unreachable).
#[must_use]
pub fn expect_some<T>(value: Option<T>, invariant: &str) -> T {
    value.unwrap_or_else(|| panic!("{}", invariant))
}
