// SPDX-License-Identifier: LGPL-3.0-or-later
pub(crate) mod bodies_a;
pub(crate) mod bodies_b;
pub(crate) mod bodies_c;
pub(crate) mod bodies_d;
pub(crate) mod bodies_e;
pub mod coerce_or_convert_type_ins;
pub use bodies_a::apply_type_ins;
pub use bodies_a::as_type_ins;
pub use bodies_a::as_type_late_ins;
pub use bodies_a::coerce_a_ins;
pub use bodies_b::coerce_ins;
pub use bodies_b::coerce_o_ins;
pub use bodies_b::coerce_s_ins;
pub use bodies_c::convert_b_ins;
pub use bodies_c::convert_d_ins;
pub use bodies_c::convert_i_ins;
pub use bodies_c::convert_o_ins;
pub use bodies_d::convert_s_ins;
pub use bodies_d::convert_u_ins;
pub use bodies_d::instance_of_ins;
pub use bodies_d::is_type_ins;
pub use bodies_d::is_type_late_ins;
pub use bodies_e::type_of_ins;

mod behavior;
pub use behavior::TypesBehavior;
