// SPDX-License-Identifier: LGPL-3.0-or-later
pub(crate) mod apply_as_type_coerce;
pub(crate) mod coerce_object_string;
pub mod coerce_or_convert_type_ins;
pub(crate) mod convert_bool_number_object;
pub(crate) mod convert_string_instance_type;
pub(crate) mod type_of;
pub use apply_as_type_coerce::apply_type_ins;
pub use apply_as_type_coerce::as_type_ins;
pub use apply_as_type_coerce::as_type_late_ins;
pub use apply_as_type_coerce::coerce_a_ins;
pub use coerce_object_string::coerce_ins;
pub use coerce_object_string::coerce_o_ins;
pub use coerce_object_string::coerce_s_ins;
pub use convert_bool_number_object::convert_b_ins;
pub use convert_bool_number_object::convert_d_ins;
pub use convert_bool_number_object::convert_i_ins;
pub use convert_bool_number_object::convert_o_ins;
pub use convert_string_instance_type::convert_s_ins;
pub use convert_string_instance_type::convert_u_ins;
pub use convert_string_instance_type::instance_of_ins;
pub use convert_string_instance_type::is_type_ins;
pub mod is_type_late_ins;
pub use type_of::type_of_ins;

mod behavior;
pub use behavior::TypesBehavior;
