// SPDX-License-Identifier: LGPL-3.0-or-later
pub(crate) mod bodies_a;
pub(crate) mod bodies_b;
pub(crate) mod bodies_c;
pub(crate) mod bodies_d;
pub(crate) mod bodies_e;
pub mod push_integer_type_ins;
pub use bodies_a::dup_ins;
pub use bodies_a::pop_ins;
pub use bodies_a::pop_scope_ins;
pub use bodies_a::push_byte_ins;
pub use bodies_b::push_double_ins;
pub use bodies_b::push_false_ins;
pub use bodies_b::push_int_ins;
pub use bodies_b::push_namespace_ins;
pub use bodies_b::push_nan_ins;
pub use bodies_c::push_null_ins;
pub use bodies_c::push_scope_ins;
pub use bodies_c::push_short_ins;
pub use bodies_c::push_string_ins;
pub use bodies_d::push_true_ins;
pub use bodies_d::push_uint_ins;
pub use bodies_d::push_undefined_ins;
pub use bodies_d::push_with_ins;
pub use bodies_e::swap_ins;

mod behavior;
pub use behavior::StackBehavior;
