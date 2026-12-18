// SPDX-License-Identifier: LGPL-3.0-or-later
pub(crate) mod bodies_a;
pub(crate) mod bodies_b;
pub(crate) mod bodies_c;
pub(crate) mod bodies_d;
pub use bodies_a::if_eq_ins;
pub use bodies_a::if_false_ins;
pub use bodies_a::if_ge_ins;
pub use bodies_a::if_gt_ins;
pub use bodies_b::if_le_ins;
pub use bodies_b::if_lt_ins;
pub use bodies_b::if_ne_ins;
pub use bodies_b::if_nge_ins;
pub use bodies_c::if_ngt_ins;
pub use bodies_c::if_nle_ins;
pub use bodies_c::if_nlt_ins;
pub use bodies_c::if_strict_eq_ins;
pub use bodies_d::if_strict_ne_ins;
pub use bodies_d::if_true_ins;
pub use bodies_d::jump_ins;
pub use bodies_d::lookup_switch_ins;

mod behavior;
pub use behavior::JumpsBehavior;
