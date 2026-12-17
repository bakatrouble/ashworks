//! Root AS2 language items.

pub(crate) mod declaration_item;
pub use declaration_item::Declaration;

pub(crate) mod variable_item;
pub use variable_item::VariableItem;

pub(crate) mod comment_item;
pub use comment_item::CommentItem;

pub(crate) mod block_item;
pub use block_item::BlockItem;

pub(crate) mod initclip_item;
pub use initclip_item::InitClipItem;

pub(crate) mod strict_item;
pub use strict_item::StrictItem;
