// SPDX-License-Identifier: LGPL-3.0-or-later
pub(crate) mod bodies_a;
pub(crate) mod bodies_b;
pub(crate) mod bodies_c;
pub(crate) mod bodies_d;
pub use bodies_a::construct_ins;
pub use bodies_b::construct_prop_ins;
pub use bodies_b::construct_super_ins;
pub use bodies_b::new_activation_ins;
pub use bodies_c::new_array_ins;
pub use bodies_c::new_catch_ins;
pub use bodies_c::new_class_ins;
pub use bodies_c::new_function_ins;
pub use bodies_d::new_object_ins;

mod behavior;
pub use behavior::ConstructionBehavior;
