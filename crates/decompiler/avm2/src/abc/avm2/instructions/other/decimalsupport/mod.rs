// SPDX-License-Identifier: LGPL-3.0-or-later
pub(crate) mod decimal_add_convert;
pub(crate) mod decimal_divide_modulo;
pub(crate) mod decimal_multiply_push;
pub use decimal_add_convert::add_p_ins;
pub use decimal_add_convert::convert_m_ins;
pub use decimal_add_convert::convert_mp_ins;
pub use decimal_add_convert::dec_local_p_ins;
pub use decimal_divide_modulo::decrement_p_ins;
pub use decimal_divide_modulo::divide_p_ins;
pub use decimal_divide_modulo::inc_local_p_ins;
pub use decimal_divide_modulo::increment_p_ins;
pub use decimal_divide_modulo::modulo_p_ins;
pub use decimal_multiply_push::multiply_p_ins;
pub use decimal_multiply_push::negate_p_ins;
pub use decimal_multiply_push::push_decimal_ins;
pub use decimal_multiply_push::push_dnan_ins;
pub use decimal_multiply_push::subtract_p_ins;

mod behavior;
pub use behavior::DecimalsupportBehavior;
