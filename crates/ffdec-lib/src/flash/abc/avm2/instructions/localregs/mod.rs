// SPDX-License-Identifier: LGPL-3.0-or-later
pub(crate) mod bodies_a;
pub(crate) mod bodies_b;
pub(crate) mod bodies_c;
pub mod get_local_type_ins;
pub mod set_local_type_ins;
pub use bodies_a::dec_local_i_ins;
pub use bodies_a::dec_local_ins;
pub use bodies_a::get_local0_ins;
pub use bodies_a::get_local1_ins;
pub use bodies_a::get_local2_ins;
pub use bodies_a::get_local3_ins;
pub use bodies_b::get_local_ins;
pub use bodies_b::inc_local_i_ins;
pub use bodies_b::inc_local_ins;
pub use bodies_b::kill_ins;
pub use bodies_b::set_local0_ins;
pub use bodies_b::set_local1_ins;
pub use bodies_c::set_local_ins;
pub use bodies_c::set_local2_ins;
pub use bodies_c::set_local3_ins;

mod behavior;
pub use behavior::LocalregsBehavior;
