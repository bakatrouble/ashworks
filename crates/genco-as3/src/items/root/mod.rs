//! Root AS3 language items.

pub(crate) mod part_a;
pub(crate) mod part_b;

pub(crate) use part_a::import_item;
pub use part_a::import_item::Import;

pub(crate) use part_a::declaration_item;
pub use part_a::declaration_item::Declaration;

pub(crate) use part_a::package_item;
pub use part_a::package_item::PackageItem;

pub(crate) use part_a::variable_item;
pub use part_a::variable_item::VariableItem;

pub(crate) use part_a::comment_item;
pub use part_a::comment_item::CommentItem;

pub(crate) use part_b::block_item;
pub use part_b::block_item::BlockItem;
