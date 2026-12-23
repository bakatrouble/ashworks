// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.helpers.collections`:
//! small collection helpers used by the AS1/2
//! execute/deobfuscation machinery.

/// Fixed-item counting stack (Java
/// `FixItemCounterStack`).
/// Fix-item counter stack (defined in
/// `numconv::fix_item_counter_stack`); re-exported here.
pub use crate::numconv::fix_item_counter_stack;

pub use fix_item_counter_stack::FixItemCounterStack;
