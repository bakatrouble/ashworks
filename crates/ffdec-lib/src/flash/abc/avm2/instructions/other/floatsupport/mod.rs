// SPDX-License-Identifier: LGPL-3.0-or-later
pub(crate) mod bodies_a;
pub(crate) mod bodies_b;
pub use bodies_a::convert_f_ins;
pub use bodies_a::convert_f4_ins;
pub use bodies_a::lf32x4_ins;
pub use bodies_a::push_float4_ins;
pub use bodies_b::push_float_ins;
pub use bodies_b::sf32x4_ins;
pub use bodies_b::un_plus_ins;

mod behavior;
pub use behavior::FloatsupportBehavior;
