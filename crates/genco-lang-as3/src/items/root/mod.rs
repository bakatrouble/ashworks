//! Root AS3 language items.

pub(crate) mod part_a;
pub(crate) mod part_b;

pub use part_a::import_item::Import;

pub use part_a::declaration_item::Declaration;

pub use part_a::package_item::PackageItem;

pub use part_a::variable_item::VariableItem;

pub use part_a::comment_item::CommentItem;

pub use part_b::block_item::BlockItem;
