//! Declarations AS3 language items.

pub(crate) mod part_a;
pub(crate) mod part_b;
pub(crate) mod part_c;
pub(crate) mod part_d;

pub use part_a::class_item::ClassItem;

pub use part_a::interface_item::InterfaceItem;

pub use part_a::signature_item::SignatureItem;

pub use part_a::metadata_item::MetadataItem;

pub use part_b::namespace_item::NamespaceItem;

pub use part_b::use_namespace_item::UseNamespaceItem;

pub use part_b::include_item::IncludeItem;

pub use part_b::import_directive_item::ImportDirectiveItem;

pub use part_b::use_pragma_item::UsePragmaItem;

pub use part_c::bindings_item::{Binding, BindingsItem, OwnedBinding};

pub use part_c::variables_item::VariablesItem;

pub use part_d::function_item::{FunctionItem, FunctionKind, OwnedParameter, Parameter};
