// SPDX-License-Identifier: LGPL-3.0-or-later
//! Support types used by the FFDec decompiler port
//! (`com.jpexs.helpers`), ported only where the decompiler part needs
//! them.

pub mod file_name;
pub mod md5_crypt;
pub mod reference;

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
