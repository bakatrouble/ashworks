// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.action.model.operations`.
//! Slice 6e-63 lands the arithmetic/bitwise/logical
//! batch (see `arithmetic`, `bitwise`, `add_action_item`,
//! `subtract_action_item` and the bitwise base) plus
//! the comparison/string batches of 6e-64 (`comparisons`,
//! `relational`, `string_comparisons`, `string_add_action_item`);
//! the pre/post-increment batch follows.

pub mod add_action_item;
pub mod arithmetic;
pub mod bit_xor_action_item;
pub mod bitwise;
pub mod bitwise_binary_op_action_item;
pub mod comparison_macro;
pub mod comparison_macro2;
pub mod comparisons;
pub mod inverted;
pub mod pre_increment_action_item;
pub mod relational;
pub mod string_add_action_item;
pub mod string_comparisons;
pub mod subtract_action_item;

pub use add_action_item::AddActionItem;
pub use arithmetic::{
    AndActionItem, DivideActionItem, LShiftActionItem, ModuloActionItem, MultiplyActionItem,
    OrActionItem, RShiftActionItem, URShiftActionItem,
};
pub use bit_xor_action_item::BitXorActionItem;
pub use bitwise::{BitAndActionItem, BitOrActionItem};
pub use bitwise_binary_op_action_item::BitwiseBinaryOpActionItemBase;
pub use comparisons::{EqActionItem, NeqActionItem, StrictEqActionItem, StrictNeqActionItem};
pub use pre_increment_action_item::{PreDecrementActionItem, PreIncrementActionItem};
pub use relational::{GeActionItem, GtActionItem, LeActionItem, LtActionItem};
pub use string_add_action_item::StringAddActionItem;
pub use string_comparisons::{
    InActionItem, InstanceOfActionItem, StringEqActionItem, StringGeActionItem, StringGtActionItem,
    StringLeActionItem, StringLtActionItem, StringNeActionItem,
};
pub use subtract_action_item::SubtractActionItem;
