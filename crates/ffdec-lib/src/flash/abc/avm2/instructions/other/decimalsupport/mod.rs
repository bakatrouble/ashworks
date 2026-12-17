// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.abc.avm2.instructions.other.decimalsupport`
//! (decimal *_p / pushdecimal behaviors; convert_m /
//! convert_m_p are ported but lose their opcode slots
//! to ConvertF/UnPlus in the preference rules).

pub mod add_p_ins;
pub mod convert_m_ins;
pub mod convert_mp_ins;
pub mod dec_local_p_ins;
pub mod decrement_p_ins;
pub mod divide_p_ins;
pub mod inc_local_p_ins;
pub mod increment_p_ins;
pub mod modulo_p_ins;
pub mod multiply_p_ins;
pub mod negate_p_ins;
pub mod push_decimal_ins;
pub mod push_dnan_ins;
pub mod subtract_p_ins;
