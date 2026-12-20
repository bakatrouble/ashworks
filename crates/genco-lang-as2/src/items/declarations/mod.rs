//! Declarations AS2 language items.

pub(crate) mod part_a;
pub(crate) mod part_b;
pub(crate) mod part_c;
pub(crate) mod part_d;

pub(crate) use part_a::class_item;
pub use part_a::class_item::ClassItem;

pub(crate) use part_a::interface_item;
pub use part_a::interface_item::InterfaceItem;

pub(crate) use part_a::function_item;
pub use part_a::function_item::{FunctionItem, OwnedParameter, Parameter};

pub(crate) use part_b::signature_item;
pub use part_b::signature_item::SignatureItem;

pub(crate) use part_b::bindings_item;
pub use part_b::bindings_item::{Binding, BindingsItem, OwnedBinding};

pub(crate) use part_b::variables_item;
pub use part_b::variables_item::VariablesItem;

pub(crate) use part_b::intrinsic_class_item;
pub use part_b::intrinsic_class_item::IntrinsicClassItem;

pub(crate) use part_c::function_assignment_item;
pub use part_c::function_assignment_item::FunctionAssignmentItem;

pub(crate) use part_c::prototype_method_item;
pub use part_c::prototype_method_item::{
    OwnedPrototypeMethod, PrototypeMethod, PrototypeMethodItem,
};

pub(crate) use part_c::prototype_class_item;
pub use part_c::prototype_class_item::PrototypeClassItem;

pub(crate) use part_d::include_item;
pub use part_d::include_item::IncludeItem;
