// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.abc.avm2.instructions.other.floatsupport`
//! (float/Float4 behaviors; convert_f and unplus win
//! their opcode slots over the decimalsupport twins
//! in the instruction-set preference rules).

pub mod convert_f4_ins;
pub mod convert_f_ins;
pub mod lf32x4_ins;
pub mod push_float4_ins;
pub mod push_float_ins;
pub mod sf32x4_ins;
pub mod un_plus_ins;
