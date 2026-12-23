// SPDX-License-Identifier: LGPL-3.0-or-later
pub(crate) mod if_eq_ge_gt;
pub(crate) mod if_le_lt_ne;
pub(crate) mod if_negated_strict;
pub(crate) mod if_strict_ne_jump_switch;
pub use if_eq_ge_gt::if_eq_ins;
pub use if_eq_ge_gt::if_false_ins;
pub use if_eq_ge_gt::if_ge_ins;
pub use if_eq_ge_gt::if_gt_ins;
pub use if_le_lt_ne::if_le_ins;
pub use if_le_lt_ne::if_lt_ins;
pub use if_le_lt_ne::if_ne_ins;
pub use if_le_lt_ne::if_nge_ins;
pub use if_negated_strict::if_ngt_ins;
pub use if_negated_strict::if_nle_ins;
pub use if_negated_strict::if_nlt_ins;
pub use if_negated_strict::if_strict_eq_ins;
pub use if_strict_ne_jump_switch::if_strict_ne_ins;
pub use if_strict_ne_jump_switch::if_true_ins;
pub use if_strict_ne_jump_switch::jump_ins;
pub use if_strict_ne_jump_switch::lookup_switch_ins;

mod behavior;
pub use behavior::JumpsBehavior;
