// SPDX-License-Identifier: LGPL-3.0-or-later
//! Multiname required-stack-size helpers (split of
//! `ins_behavior/mod.rs` at the layout seam): Java
//! `getMultinameRequiredStackSize` over the constant pool
//! or directly over the ABC pool.

use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;

/// Required stack size for a multiname (Java
/// `getMultinameRequiredStackSize`).
#[must_use]
pub fn multiname_required_stack_size(constants: &Avm2ConstantPool, multiname_index: i32) -> i32 {
    let mut res = 0;
    if multiname_index > 0 && multiname_index < constants.get_multiname_count() {
        if constants.multiname_needs_name(multiname_index) {
            res += 1;
        }
        if constants.multiname_needs_ns(multiname_index) {
            res += 1;
        }
    }
    res
}

/// [`multiname_required_stack_size`] reading the ABC pool
/// directly (no per-call pool/ABC clone; same
/// kind arms as `multiname_needs_name`/`multiname_needs_ns`).
#[must_use]
pub fn multiname_required_stack_size_abc(abc: &Abc, multiname_index: i32) -> i32 {
    use ash_abc_core::constant_pool::Multiname;
    let mut res = 0;
    let count = i32::try_from(abc.pool.multinames.len()).unwrap_or(i32::MAX);
    if multiname_index > 0
        && multiname_index < count
        && let Some(multiname) = abc
            .pool
            .multinames
            .get(usize::try_from(multiname_index).unwrap_or(usize::MAX))
    {
        if matches!(
            multiname,
            Multiname::RTQNameL
                | Multiname::RTQNameLA
                | Multiname::MultinameL { .. }
                | Multiname::MultinameLA { .. }
        ) {
            res += 1;
        }
        if matches!(
            multiname,
            Multiname::RTQName { .. }
                | Multiname::RTQNameA { .. }
                | Multiname::RTQNameL
                | Multiname::RTQNameLA
        ) {
            res += 1;
        }
    }
    res
}
