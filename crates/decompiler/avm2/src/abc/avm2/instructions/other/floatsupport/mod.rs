// SPDX-License-Identifier: LGPL-3.0-or-later
pub(crate) mod float_convert_push;
pub(crate) mod float_push_unary_plus;
pub use float_convert_push::convert_f_ins;
pub use float_convert_push::convert_f4_ins;
pub use float_convert_push::lf32x4_ins;
pub use float_convert_push::push_float4_ins;
pub use float_push_unary_plus::push_float_ins;
pub use float_push_unary_plus::sf32x4_ins;
pub use float_push_unary_plus::un_plus_ins;

mod behavior;
pub use behavior::FloatsupportBehavior;
