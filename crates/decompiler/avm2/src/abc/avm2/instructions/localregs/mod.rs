// SPDX-License-Identifier: LGPL-3.0-or-later
pub(crate) mod dec_local_get_indexed;
pub(crate) mod get_inc_kill_set_indexed;
pub mod get_local_type_ins;
pub(crate) mod set_local;
pub mod set_local_type_ins;
pub use dec_local_get_indexed::dec_local_i_ins;
pub use dec_local_get_indexed::dec_local_ins;
pub use dec_local_get_indexed::get_local0_ins;
pub use dec_local_get_indexed::get_local1_ins;
pub use dec_local_get_indexed::get_local2_ins;
pub mod get_local3_ins;
pub use get_inc_kill_set_indexed::get_local_ins;
pub use get_inc_kill_set_indexed::inc_local_i_ins;
pub use get_inc_kill_set_indexed::inc_local_ins;
pub mod kill_ins;
pub use get_inc_kill_set_indexed::set_local0_ins;
pub use get_inc_kill_set_indexed::set_local1_ins;
pub use set_local::set_local_ins;
pub use set_local::set_local2_ins;
pub use set_local::set_local3_ins;

mod behavior;
pub use behavior::LocalregsBehavior;
