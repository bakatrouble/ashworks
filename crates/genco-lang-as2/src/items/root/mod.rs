//! Root AS2 language items.

pub(crate) mod part_a;

pub(crate) use part_a::declaration_item;
pub use part_a::declaration_item::Declaration;

pub(crate) use part_a::variable_item;
pub use part_a::variable_item::VariableItem;

pub(crate) use part_a::comment_item;
pub use part_a::comment_item::CommentItem;

pub(crate) use part_a::block_item;
pub use part_a::block_item::BlockItem;

pub(crate) use part_a::initclip_item;
pub use part_a::initclip_item::InitClipItem;

pub(crate) use part_a::strict_item;
pub use part_a::strict_item::StrictItem;
