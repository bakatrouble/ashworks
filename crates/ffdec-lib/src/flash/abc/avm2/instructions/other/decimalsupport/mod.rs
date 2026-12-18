// SPDX-License-Identifier: LGPL-3.0-or-later
pub(crate) mod bodies_a;
pub(crate) mod bodies_b;
pub(crate) mod bodies_c;
pub use bodies_a::add_p_ins;
pub use bodies_a::convert_m_ins;
pub use bodies_a::convert_mp_ins;
pub use bodies_a::dec_local_p_ins;
pub use bodies_b::decrement_p_ins;
pub use bodies_b::divide_p_ins;
pub use bodies_b::inc_local_p_ins;
pub use bodies_b::increment_p_ins;
pub use bodies_b::modulo_p_ins;
pub use bodies_c::multiply_p_ins;
pub use bodies_c::negate_p_ins;
pub use bodies_c::push_decimal_ins;
pub use bodies_c::push_dnan_ins;
pub use bodies_c::subtract_p_ins;

mod behavior;
pub use behavior::DecimalsupportBehavior;
