// SPDX-License-Identifier: LGPL-3.0-or-later
pub mod dup_ins;
pub(crate) mod dup_pop_push_byte;
pub(crate) mod push_double_int_nan;
pub mod push_integer_type_ins;
pub(crate) mod push_null_scope_string;
pub(crate) mod push_true_uint_with;
pub(crate) mod swap;
pub use dup_pop_push_byte::pop_ins;
pub use dup_pop_push_byte::pop_scope_ins;
pub use dup_pop_push_byte::push_byte_ins;
pub use push_double_int_nan::push_double_ins;
pub use push_double_int_nan::push_false_ins;
pub use push_double_int_nan::push_int_ins;
pub use push_double_int_nan::push_namespace_ins;
pub use push_double_int_nan::push_nan_ins;
pub use push_null_scope_string::push_null_ins;
pub use push_null_scope_string::push_scope_ins;
pub use push_null_scope_string::push_short_ins;
pub use push_null_scope_string::push_string_ins;
pub use push_true_uint_with::push_true_ins;
pub use push_true_uint_with::push_uint_ins;
pub use push_true_uint_with::push_undefined_ins;
pub use push_true_uint_with::push_with_ins;
pub use swap::swap_ins;

mod behavior;
pub use behavior::StackBehavior;
