// SPDX-License-Identifier: LGPL-3.0-or-later
pub(crate) mod bodies_a;
pub use bodies_a::coerce_b_ins;
pub use bodies_a::coerce_d_ins;
pub use bodies_a::coerce_i_ins;
pub use bodies_a::coerce_u_ins;

mod behavior;
pub use behavior::DeprecatedBehavior;
