//! Statements AS3 language items.

pub(crate) mod part_a;
pub(crate) mod part_b;
pub(crate) mod part_c;
pub(crate) mod part_d;

pub(crate) use part_a::statement_item;
pub use part_a::statement_item::Statement;

pub(crate) use part_a::if_item;
pub use part_a::if_item::IfItem;

pub(crate) use part_a::if_statement_item;
pub use part_a::if_statement_item::IfStatementItem;

pub(crate) use part_a::return_item;
pub use part_a::return_item::ReturnItem;

pub(crate) use part_a::sequence_item;
pub use part_a::sequence_item::SequenceItem;

pub(crate) use part_a::expression_statement_item;
pub use part_a::expression_statement_item::ExpressionStatementItem;

pub(crate) use part_b::empty_item;
pub use part_b::empty_item::EmptyItem;

pub(crate) use part_b::standalone_block_item;
pub use part_b::standalone_block_item::StandaloneBlockItem;

pub(crate) use part_b::super_call_item;
pub use part_b::super_call_item::SuperCallItem;

pub(crate) use part_b::throw_item;
pub use part_b::throw_item::ThrowItem;

pub(crate) use part_b::while_item;
pub use part_b::while_item::WhileItem;

pub(crate) use part_b::for_item;
pub use part_b::for_item::ForItem;

pub(crate) use part_b::for_in_item;
pub use part_b::for_in_item::ForInItem;

pub(crate) use part_c::do_while_item;
pub use part_c::do_while_item::DoWhileItem;

pub(crate) use part_c::break_item;
pub use part_c::break_item::BreakItem;

pub(crate) use part_c::continue_item;
pub use part_c::continue_item::ContinueItem;

pub(crate) use part_c::labeled_item;
pub use part_c::labeled_item::LabeledItem;

pub(crate) use part_c::with_item;
pub use part_c::with_item::WithItem;

pub(crate) use part_c::default_xml_namespace_item;
pub use part_c::default_xml_namespace_item::DefaultXmlNamespaceItem;

pub(crate) use part_d::conditional_block_item;
pub use part_d::conditional_block_item::ConditionalBlockItem;

pub(crate) use part_d::switch_item;
pub use part_d::switch_item::{Case, OwnedCase, SwitchItem};

pub(crate) use part_d::try_item;
pub use part_d::try_item::{Catch, OwnedCatch, TryItem};
