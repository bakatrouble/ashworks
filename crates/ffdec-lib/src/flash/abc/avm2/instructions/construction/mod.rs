// SPDX-License-Identifier: LGPL-3.0-or-later
pub(crate) mod construct;
pub(crate) mod construct_super_activation;
pub(crate) mod new_array_catch_class_function;
pub(crate) mod new_object;
pub use construct::construct_ins;
pub use construct_super_activation::construct_prop_ins;
pub use construct_super_activation::construct_super_ins;
pub use construct_super_activation::new_activation_ins;
pub use new_array_catch_class_function::new_array_ins;
pub use new_array_catch_class_function::new_catch_ins;
pub use new_array_catch_class_function::new_class_ins;
pub use new_array_catch_class_function::new_function_ins;
pub use new_object::new_object_ins;

mod behavior;
pub use behavior::ConstructionBehavior;
