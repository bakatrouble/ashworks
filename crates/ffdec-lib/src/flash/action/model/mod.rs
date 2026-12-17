// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.action.model` —
//! AS2 graph target items. Slice 6e-62 lands the base
//! (`action_item`), `DirectValueActionItem` and
//! `ConstantPool`; 6e-63..6e-65 add the operations
//! and unary batches; remaining items land per-batch
//! with their translate slices (see the port map).

pub mod action_item;
pub mod as2_class_member_scope;
pub mod call_function_action_item;
pub mod call_method_action_item;
pub mod compoundable_binary_op_as12;
pub mod constant_pool;
pub mod direct_value_action_item;
pub mod enumerated_value_action_item;
pub mod function_action_item;
pub mod get_member_action_item;
pub mod get_property_action_item;
pub mod get_variable_action_item;
pub mod increment_action_item;
pub mod init_array_action_item;
pub mod init_object_action_item;
pub mod new_method_action_item;
pub mod new_object_action_item;
pub mod operations;
pub mod post_increment_action_item;
pub mod random_number_action_item;
pub mod set_member_action_item;
pub mod set_property_action_item;
pub mod set_type_action_item;
pub mod set_variable_action_item;
pub mod store_register_action_item;
pub mod string_extract_action_item;
pub mod type_of_action_item;
pub mod unary_action_items;

pub use action_item::{ActionItem, ActionItemBase};
pub use as2_class_member_scope::As2ClassMemberScope;
pub use call_function_action_item::CallFunctionActionItem;
pub use call_method_action_item::CallMethodActionItem;
pub use compoundable_binary_op_as12::CompoundableBinaryOpAs12;
pub use constant_pool::ConstantPool;
pub use direct_value_action_item::DirectValueActionItem;
pub use enumerated_value_action_item::EnumeratedValueActionItem;
pub use function_action_item::FunctionActionItem;
pub use get_member_action_item::GetMemberActionItem;
pub use get_property_action_item::GetPropertyActionItem;
pub use get_variable_action_item::GetVariableActionItem;
pub use increment_action_item::{DecrementActionItem, IncrementActionItem};
pub use init_array_action_item::InitArrayActionItem;
pub use init_object_action_item::InitObjectActionItem;
pub use new_method_action_item::NewMethodActionItem;
pub use new_object_action_item::NewObjectActionItem;
pub use post_increment_action_item::{
    PostDecrementActionItem, PostIncrementActionItem, is_set_type_action_item,
};
pub use random_number_action_item::RandomNumberActionItem;
pub use set_member_action_item::SetMemberActionItem;
pub use set_property_action_item::SetPropertyActionItem;
pub use set_type_action_item::SetTypeActionItem;
pub use set_variable_action_item::SetVariableActionItem;
pub use store_register_action_item::StoreRegisterActionItem;
pub use string_extract_action_item::{MBStringExtractActionItem, StringExtractActionItem};
pub use type_of_action_item::{MBStringLengthActionItem, TypeOfActionItem};
pub use unary_action_items::{
    AsciiToCharActionItem, CharToAsciiActionItem, MBAsciiToCharActionItem, MBCharToAsciiActionItem,
    StringLengthActionItem, TargetPathActionItem, ToIntegerActionItem, ToNumberActionItem,
    ToStringActionItem,
};
