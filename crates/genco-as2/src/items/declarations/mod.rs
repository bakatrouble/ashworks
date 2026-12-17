//! Declarations AS2 language items.

pub(crate) mod class_item;
pub use class_item::ClassItem;

pub(crate) mod interface_item;
pub use interface_item::InterfaceItem;

pub(crate) mod function_item;
pub use function_item::{FunctionItem, OwnedParameter, Parameter};

pub(crate) mod signature_item;
pub use signature_item::SignatureItem;

pub(crate) mod bindings_item;
pub use bindings_item::{Binding, BindingsItem, OwnedBinding};

pub(crate) mod variables_item;
pub use variables_item::VariablesItem;

pub(crate) mod intrinsic_class_item;
pub use intrinsic_class_item::IntrinsicClassItem;

pub(crate) mod function_assignment_item;
pub use function_assignment_item::FunctionAssignmentItem;

pub(crate) mod prototype_method_item;
pub use prototype_method_item::{OwnedPrototypeMethod, PrototypeMethod, PrototypeMethodItem};

pub(crate) mod prototype_class_item;
pub use prototype_class_item::PrototypeClassItem;

pub(crate) mod include_item;
pub use include_item::IncludeItem;
