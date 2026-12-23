// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.action.model` —
//! AS2 graph target items. Slice 6e-62 lands the base
//! (`action_item`), `DirectValueActionItem` and
//! `ConstantPool`; 6e-63..6e-65 add the operations
//! and unary batches; remaining items land per-batch
//! with their translate slices (see the port map).

pub mod action_graph_target_dialect;
pub mod action_item;
pub mod as2_class_member_scope;
pub mod call_function_action_item;
pub mod call_method_action_item;
pub mod cast_op_action_item;
pub mod clauses;
pub mod compoundable_binary_op_as12;
pub mod constant_pool;
pub mod define_local_action_item;
pub mod delete_action_item;
pub mod direct_value_action_item;
pub mod enumerate_action_item;
pub mod enumerated_value_action_item;
pub mod exit_items;
pub mod extends_implements_items;
pub mod fscommand_items;
pub mod function_action_item;
pub mod function_action_item_expr;
pub mod get_member_action_item;
pub mod get_property_action_item;
pub mod get_variable_action_item;
pub mod goto_frame2_action_item;
pub mod increment_action_item;
pub mod init_array_action_item;
pub mod init_object_action_item;
pub mod literal_commands;
pub mod load_items;
pub mod new_method_action_item;
pub mod new_object_action_item;
pub mod operand_items;
pub mod operations;
pub mod post_increment_action_item;
pub mod print_items;
pub mod profile;
pub mod push_value;
pub mod random_number_action_item;
pub mod set_member_action_item;
pub mod set_property_action_item;
pub mod set_type_action_item;
pub mod set_variable_action_item;
pub mod start_drag_action_item;
pub mod store_register_action_item;
pub mod strict_pop_items;
pub mod string_extract_action_item;
pub mod string_items;
pub mod temporary_register;
pub mod temporary_register_mark;
pub mod timer_items;
pub mod type_of_action_item;
pub mod unary_action_items;
pub mod unload_items;
pub mod unresolved_constant_action_item;
pub mod unsupported_action_item;

pub use action_item::{ActionItem, ActionItemBase};
pub use as2_class_member_scope::As2ClassMemberScope;
pub use call_function_action_item::CallFunctionActionItem;
pub use call_method_action_item::CallMethodActionItem;
pub use clauses::{
    ClassActionItem, ClassTraitEntry, ForInActionItem, IfFrameLoadedActionItem,
    InterfaceActionItem, LoopActionItemBase, TellTargetActionItem, TryActionItem, WithActionItem,
};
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

pub use cast_op_action_item::CastOpActionItem;
pub use define_local_action_item::DefineLocalActionItem;
pub use delete_action_item::DeleteActionItem;
pub use enumerate_action_item::EnumerateActionItem;
pub use exit_items::{ReturnActionItem, ThrowActionItem};
pub use extends_implements_items::{ExtendsActionItem, ImplementsOpActionItem};
pub use fscommand_items::{FSCommand2ActionItem, FSCommandActionItem};
pub use goto_frame2_action_item::GotoFrame2ActionItem;
pub use literal_commands::{
    EnumerationAssignmentValueActionItem, NextFrameActionItem, PlayActionItem, PrevFrameActionItem,
    StopActionItem, StopAllSoundsActionItem, StopDragActionItem, ToggleHighQualityActionItem,
};
pub use load_items::{
    GetURL2ActionItem, LoadMovieActionItem, LoadMovieNumActionItem, LoadVariablesActionItem,
    LoadVariablesNumActionItem,
};
pub use operand_items::{CallActionItem, EvalActionItem, RemoveSpriteActionItem, TraceActionItem};
pub use print_items::{
    CloneSpriteActionItem, PrintActionItem, PrintAsBitmapActionItem, PrintAsBitmapNumActionItem,
    PrintNumActionItem,
};
pub use start_drag_action_item::StartDragActionItem;
pub use strict_pop_items::{PopActionItem, StrictModeActionItem};
pub use string_items::{
    GetURLActionItem, GotoFrameActionItem, GotoLabelActionItem, SetTargetActionItem,
};
pub use temporary_register::TemporaryRegister;
pub use temporary_register_mark::TemporaryRegisterMark;
pub use timer_items::{GetTimeActionItem, GetVersionActionItem};
pub use unload_items::{SetTarget2ActionItem, UnLoadMovieActionItem, UnLoadMovieNumActionItem};
pub use unresolved_constant_action_item::UnresolvedConstantActionItem;
pub use unsupported_action_item::UnsupportedActionItem;
