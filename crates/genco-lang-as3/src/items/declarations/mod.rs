//! Declarations AS3 language items.

pub(crate) mod part_a;
pub(crate) mod part_b;
pub(crate) mod part_c;
pub(crate) mod part_d;

pub(crate) use part_a::class_item;
pub use part_a::class_item::ClassItem;

pub(crate) use part_a::interface_item;
pub use part_a::interface_item::InterfaceItem;

pub(crate) use part_a::signature_item;
pub use part_a::signature_item::SignatureItem;

pub(crate) use part_a::metadata_item;
pub use part_a::metadata_item::MetadataItem;

pub(crate) use part_b::namespace_item;
pub use part_b::namespace_item::NamespaceItem;

pub(crate) use part_b::use_namespace_item;
pub use part_b::use_namespace_item::UseNamespaceItem;

pub(crate) use part_b::include_item;
pub use part_b::include_item::IncludeItem;

pub(crate) use part_b::import_directive_item;
pub use part_b::import_directive_item::ImportDirectiveItem;

pub(crate) use part_b::use_pragma_item;
pub use part_b::use_pragma_item::UsePragmaItem;

pub(crate) use part_c::bindings_item;
pub use part_c::bindings_item::{Binding, BindingsItem, OwnedBinding};

pub(crate) use part_c::variables_item;
pub use part_c::variables_item::VariablesItem;

pub(crate) use part_d::function_item;
pub use part_d::function_item::{FunctionItem, FunctionKind, OwnedParameter, Parameter};
