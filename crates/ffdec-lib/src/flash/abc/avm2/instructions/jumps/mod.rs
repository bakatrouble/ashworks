// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.abc.avm2.instructions.jumps`
//! (Jump/If*/LookupSwitch instruction behaviors).

pub mod if_eq_ins;
pub mod if_false_ins;
pub mod if_ge_ins;
pub mod if_gt_ins;
pub mod if_le_ins;
pub mod if_lt_ins;
pub mod if_ne_ins;
pub mod if_nge_ins;
pub mod if_ngt_ins;
pub mod if_nle_ins;
pub mod if_nlt_ins;
pub mod if_strict_eq_ins;
pub mod if_strict_ne_ins;
pub mod if_true_ins;
pub mod jump_ins;
pub mod lookup_switch_ins;
