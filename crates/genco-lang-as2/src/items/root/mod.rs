//! Root AS2 language items.

pub(crate) mod part_a;

pub use part_a::declaration_item::Declaration;

pub use part_a::variable_item::VariableItem;

pub use part_a::comment_item::CommentItem;

pub use part_a::block_item::BlockItem;

pub use part_a::initclip_item::InitClipItem;

pub use part_a::strict_item::StrictItem;
