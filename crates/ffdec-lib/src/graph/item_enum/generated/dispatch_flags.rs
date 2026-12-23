// SPDX-License-Identifier: LGPL-3.0-or-later
//! `GraphItem` dispatch (generated arms; see `mod.rs`).

use crate::flash::abc::avm2::model::boolean_avm2_item::BooleanAvm2Item;
use crate::flash::abc::avm2::model::call_avm2_item::CallAvm2Item;
use crate::flash::abc::avm2::model::call_method_avm2_item::CallMethodAvm2Item;
use crate::flash::abc::avm2::model::call_property_avm2_item::CallPropertyAvm2Item;
use crate::flash::abc::avm2::model::call_static_avm2_item::CallStaticAvm2Item;
use crate::flash::abc::avm2::model::call_super_avm2_item::CallSuperAvm2Item;
use crate::flash::abc::avm2::model::clauses::for_each_in_avm2_item::ForEachInAvm2Item;
use crate::flash::abc::avm2::model::clauses::for_in_avm2_item::ForInAvm2Item;
use crate::flash::abc::avm2::model::clauses::try_avm2_item::TryAvm2Item;
use crate::flash::abc::avm2::model::construct_avm2_item::ConstructAvm2Item;
use crate::flash::abc::avm2::model::construct_prop_avm2_item::ConstructPropAvm2Item;
use crate::flash::abc::avm2::model::construct_super_avm2_item::ConstructSuperAvm2Item;
use crate::flash::abc::avm2::model::dec_local_avm2_item::DecLocalAvm2Item;
use crate::flash::abc::avm2::model::decimal_value_avm2_item::DecimalValueAvm2Item;
use crate::flash::abc::avm2::model::default_xml_namespace::DefaultXmlNamespace;
use crate::flash::abc::avm2::model::double_value_avm2_item::DoubleValueAvm2Item;
use crate::flash::abc::avm2::model::float_value_avm2_item::FloatValueAvm2Item;
use crate::flash::abc::avm2::model::float4_value_avm2_item::Float4ValueAvm2Item;
use crate::flash::abc::avm2::model::inc_local_avm2_item::IncLocalAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::invalid_avm2_item::InvalidAvm2Item;
use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_decrement_avm2_item::PreDecrementAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_increment_avm2_item::PreIncrementAvm2Item;
use crate::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item;
use crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
use crate::flash::abc::avm2::model::reg_exp_avm2_item::RegExpAvm2Item;
use crate::flash::abc::avm2::model::return_value_avm2_item::ReturnValueAvm2Item;
use crate::flash::abc::avm2::model::return_void_avm2_item::ReturnVoidAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item;
use crate::flash::abc::avm2::model::set_super_avm2_item::SetSuperAvm2Item;
use crate::flash::abc::avm2::model::store_new_activation_avm2_item::StoreNewActivationAvm2Item;
use crate::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use crate::flash::abc::avm2::model::throw_avm2_item::ThrowAvm2Item;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::flash::abc::avm2::model::with_avm2_item::WithAvm2Item;
use crate::flash::abc::avm2::model::with_end_avm2_item::WithEndAvm2Item;
use crate::flash::action::model::call_function_action_item::CallFunctionActionItem;
use crate::flash::action::model::call_method_action_item::CallMethodActionItem;
use crate::flash::action::model::clauses::class_action_item::ClassActionItem;
use crate::flash::action::model::clauses::for_in_action_item::ForInActionItem;
use crate::flash::action::model::clauses::if_frame_loaded_action_item::IfFrameLoadedActionItem;
use crate::flash::action::model::clauses::interface_action_item::InterfaceActionItem;
use crate::flash::action::model::clauses::tell_target_action_item::TellTargetActionItem;
use crate::flash::action::model::clauses::try_action_item::TryActionItem;
use crate::flash::action::model::clauses::with_action_item::WithActionItem;
use crate::flash::action::model::define_local_action_item::DefineLocalActionItem;
use crate::flash::action::model::delete_action_item::DeleteActionItem;
use crate::flash::action::model::enumerate_action_item::EnumerateActionItem;
use crate::flash::action::model::exit_items::ReturnActionItem;
use crate::flash::action::model::exit_items::ThrowActionItem;
use crate::flash::action::model::fscommand_items::FSCommand2ActionItem;
use crate::flash::action::model::fscommand_items::FSCommandActionItem;
use crate::flash::action::model::function_action_item::FunctionActionItem;
use crate::flash::action::model::get_variable_action_item::GetVariableActionItem;
use crate::flash::action::model::goto_frame2_action_item::GotoFrame2ActionItem;
use crate::flash::action::model::new_method_action_item::NewMethodActionItem;
use crate::flash::action::model::new_object_action_item::NewObjectActionItem;
use crate::flash::action::model::operations::pre_increment_action_item::PreDecrementActionItem;
use crate::flash::action::model::operations::pre_increment_action_item::PreIncrementActionItem;
use crate::flash::action::model::print_items::CloneSpriteActionItem;
use crate::flash::action::model::set_member_action_item::SetMemberActionItem;
use crate::flash::action::model::set_property_action_item::SetPropertyActionItem;
use crate::flash::action::model::set_variable_action_item::SetVariableActionItem;
use crate::flash::action::model::start_drag_action_item::StartDragActionItem;
use crate::flash::action::model::store_register_action_item::StoreRegisterActionItem;
use crate::flash::action::model::strict_pop_items::PopActionItem;
use crate::flash::action::model::strict_pop_items::StrictModeActionItem;
use crate::flash::action::model::string_items::GetURLActionItem;
use crate::flash::action::model::string_items::GotoFrameActionItem;
use crate::flash::action::model::temporary_register_mark::TemporaryRegisterMark;
use crate::flash::action::model::unresolved_constant_action_item::UnresolvedConstantActionItem;
use crate::flash::action::model::unsupported_action_item::UnsupportedActionItem;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::defaults;
use crate::graph::item_arena::SourceId;
use crate::graph::mark_item::MarkItem;
use crate::graph::model::and_or_items::AndItem;
use crate::graph::model::and_or_items::OrItem;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::comment_item::CommentItem;
use crate::graph::model::doc_comment_item::DocCommentItem;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::for_item::ForItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::integer_value_item::IntegerValueItem;
use crate::graph::model::label_item::LabelItem;
use crate::graph::model::script_end_item::ScriptEndItem;
use crate::graph::model::swap_item::SwapItem;
use crate::graph::model::switch_item::SwitchItem;
use crate::graph::model::true_item::TrueItem;
use crate::graph::model::unary_op::UnaryOp;
use crate::graph::model::universal_loop_item::UniversalLoopItem;
use crate::graph::model::while_item::WhileItem;
use crate::graph::unit_arena::must_source_rc;

use super::GraphItem;

impl GraphItem {
    /// Java `has_side_effect` dispatch.
    #[must_use]
    pub fn has_side_effect(&self) -> bool {
        if let Some(r) = Self::has_side_effect_chunk_0(self) {
            return r;
        }
        if let Some(r) = Self::has_side_effect_chunk_1(self) {
            return r;
        }
        if let Some(r) = Self::has_side_effect_chunk_2(self) {
            return r;
        }
        if let Some(r) = Self::has_side_effect_chunk_3(self) {
            return r;
        }
        false
    }
    /// Java `is_empty` dispatch.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        match self {
            Self::MarkItem(_) => <MarkItem>::is_empty(),
            Self::NewFunctionAvm2Item(b) => b.is_empty(),
            Self::PopActionItem(_) => <PopActionItem>::is_empty(),
            Self::SharedItem(b) => b.is_empty(),
            Self::StoreNewActivationAvm2Item(_) => <StoreNewActivationAvm2Item>::is_empty(),
            Self::TemporaryRegisterMark(_) => <TemporaryRegisterMark>::is_empty(),
            _ => false,
        }
    }
    /// Java `is_compile_time` dispatch.
    #[must_use]
    pub fn is_compile_time(&self) -> bool {
        if let Some(r) = Self::is_compile_time_chunk_0(self) {
            return r;
        }
        if let Some(r) = Self::is_compile_time_chunk_1(self) {
            return r;
        }
        if let Some(r) = Self::is_compile_time_chunk_2(self) {
            return r;
        }
        false
    }
    /// Java `is_converted_compile_time` dispatch.
    #[must_use]
    pub fn is_converted_compile_time(&self) -> bool {
        match self {
            Self::GetPropertyAvm2Item(b) => b.is_converted_compile_time(),
            Self::LocalRegAvm2Item(b) => b.is_converted_compile_time(),
            Self::SharedItem(b) => b.is_converted_compile_time(),
            Self::ThisAvm2Item(b) => b.is_converted_compile_time(),
            _ => self.is_compile_time(),
        }
    }
    /// Java `get_precedence` dispatch.
    #[must_use]
    pub fn get_precedence(&self) -> i32 {
        match self {
            Self::AndItem(b) => <AndItem as BinaryOp>::get_precedence(b),
            Self::OrItem(b) => <OrItem as BinaryOp>::get_precedence(b),
            Self::PreDecrementActionItem(b) => {
                <PreDecrementActionItem as UnaryOp>::get_precedence(b)
            }
            Self::PreIncrementActionItem(b) => {
                <PreIncrementActionItem as UnaryOp>::get_precedence(b)
            }
            Self::SetLocalAvm2Item(b) => b.get_precedence(),
            Self::SharedItem(b) => b.get_precedence(),
            _ => self.base().precedence,
        }
    }
    /// Java `get_first_part` dispatch.
    #[must_use]
    pub fn get_first_part(&self) -> Option<GraphPartRef> {
        if matches!(
            self,
            Self::AddActionItem(_)
                | Self::AddAvm2Item(_)
                | Self::AndActionItem(_)
                | Self::AndItem(_)
                | Self::AsTypeAvm2Item(_)
                | Self::BinaryOpItemBase(_)
                | Self::BitAndActionItem(_)
                | Self::BitAndAvm2Item(_)
                | Self::BitOrActionItem(_)
                | Self::BitOrAvm2Item(_)
                | Self::BitXorActionItem(_)
                | Self::BitXorAvm2Item(_)
                | Self::CallActionItem(_)
                | Self::DivideActionItem(_)
                | Self::DivideAvm2Item(_)
                | Self::EqActionItem(_)
                | Self::EvalActionItem(_)
                | Self::GeActionItem(_)
                | Self::GtActionItem(_)
                | Self::InActionItem(_)
                | Self::InstanceOfActionItem(_)
                | Self::InstanceOfAvm2Item(_)
                | Self::IsTypeAvm2Item(_)
                | Self::LShiftActionItem(_)
                | Self::LShiftAvm2Item(_)
                | Self::LeActionItem(_)
                | Self::LtActionItem(_)
                | Self::ModuloActionItem(_)
                | Self::ModuloAvm2Item(_)
                | Self::MultiplyActionItem(_)
                | Self::MultiplyAvm2Item(_)
                | Self::NeqActionItem(_)
                | Self::OperationsInAvm2Item(_)
                | Self::OrActionItem(_)
                | Self::OrItem(_)
                | Self::PreDecrementActionItem(_)
                | Self::PreIncrementActionItem(_)
                | Self::RShiftActionItem(_)
                | Self::RShiftAvm2Item(_)
                | Self::RemoveSpriteActionItem(_)
                | Self::SetMemberActionItem(_)
                | Self::SetPropertyActionItem(_)
                | Self::SetVariableActionItem(_)
                | Self::SharedItem(_)
                | Self::StoreRegisterActionItem(_)
                | Self::StrictEqActionItem(_)
                | Self::StrictNeqActionItem(_)
                | Self::StringAddActionItem(_)
        ) {
            return Self::get_first_part_chunk_0(self);
        }
        if matches!(
            self,
            Self::StringEqActionItem(_)
                | Self::StringGeActionItem(_)
                | Self::StringGtActionItem(_)
                | Self::StringLeActionItem(_)
                | Self::StringLtActionItem(_)
                | Self::StringNeActionItem(_)
                | Self::SubtractActionItem(_)
                | Self::SubtractAvm2Item(_)
                | Self::TraceActionItem(_)
                | Self::URShiftActionItem(_)
                | Self::URShiftAvm2Item(_)
                | Self::UniversalLoopItem(_)
        ) {
            return Self::get_first_part_chunk_1(self);
        }
        defaults::first_part(self.base())
    }
    /// Java `needs_semicolon` dispatch.
    #[must_use]
    pub fn needs_semicolon(&self) -> bool {
        match self {
            Self::BreakItem(_) => <BreakItem>::needs_semicolon(),
            Self::ClassActionItem(_) => <ClassActionItem>::needs_semicolon(),
            Self::CommentItem(_) => <CommentItem>::needs_semicolon(),
            Self::DefaultXmlNamespace(_) => <DefaultXmlNamespace>::needs_semicolon(),
            Self::DocCommentItem(_) => <DocCommentItem>::needs_semicolon(),
            Self::ForEachInAvm2Item(_) => <ForEachInAvm2Item>::needs_semicolon(),
            Self::ForInActionItem(_) => <ForInActionItem>::needs_semicolon(),
            Self::ForInAvm2Item(_) => <ForInAvm2Item>::needs_semicolon(),
            Self::ForItem(_) => <ForItem>::needs_semicolon(),
            Self::FunctionActionItem(_) => <FunctionActionItem>::needs_semicolon(),
            Self::GotoItem(b) => b.needs_semicolon(),
            Self::IfFrameLoadedActionItem(_) => <IfFrameLoadedActionItem>::needs_semicolon(),
            Self::IfItem(_) => <IfItem>::needs_semicolon(),
            Self::InterfaceActionItem(_) => <InterfaceActionItem>::needs_semicolon(),
            Self::LabelItem(_) => <LabelItem>::needs_semicolon(),
            Self::PopActionItem(_) => <PopActionItem>::needs_semicolon(),
            Self::ReturnActionItem(_) => <ReturnActionItem>::needs_semicolon(),
            Self::ReturnValueAvm2Item(_) => <ReturnValueAvm2Item>::needs_semicolon(),
            Self::ReturnVoidAvm2Item(_) => <ReturnVoidAvm2Item>::needs_semicolon(),
            Self::ScriptEndItem(_) => <ScriptEndItem>::needs_semicolon(),
            Self::SharedItem(b) => b.needs_semicolon(),
            Self::StoreNewActivationAvm2Item(_) => <StoreNewActivationAvm2Item>::needs_semicolon(),
            Self::StrictModeActionItem(_) => <StrictModeActionItem>::needs_semicolon(),
            Self::SwitchItem(_) => <SwitchItem>::needs_semicolon(),
            Self::TellTargetActionItem(_) => <TellTargetActionItem>::needs_semicolon(),
            Self::TemporaryRegisterMark(_) => <TemporaryRegisterMark>::needs_semicolon(),
            Self::ThrowActionItem(_) => <ThrowActionItem>::needs_semicolon(),
            Self::ThrowAvm2Item(_) => <ThrowAvm2Item>::needs_semicolon(),
            Self::TryActionItem(_) => <TryActionItem>::needs_semicolon(),
            Self::TryAvm2Item(_) => <TryAvm2Item>::needs_semicolon(),
            Self::UniversalLoopItem(_) => <UniversalLoopItem>::needs_semicolon(),
            Self::VariableActionItem(b) => b.needs_semicolon(),
            Self::WhileItem(_) => <WhileItem>::needs_semicolon(),
            Self::WithActionItem(_) => <WithActionItem>::needs_semicolon(),
            Self::WithAvm2Item(_) => <WithAvm2Item>::needs_semicolon(),
            Self::WithEndAvm2Item(_) => <WithEndAvm2Item>::needs_semicolon(),
            _ => true,
        }
    }
    /// Java `needs_new_line` dispatch.
    #[must_use]
    pub fn needs_new_line(&self) -> bool {
        match self {
            Self::FunctionActionItem(_) => <FunctionActionItem>::needs_new_line(),
            Self::SharedItem(b) => b.needs_new_line(),
            _ => false,
        }
    }
    /// Java `handles_new_line` dispatch.
    #[must_use]
    pub fn handles_new_line(&self) -> bool {
        match self {
            Self::SharedItem(b) => b.handles_new_line(),
            Self::WithAvm2Item(_) => <WithAvm2Item>::handles_new_line(),
            _ => false,
        }
    }
    /// Java `has_single_new_line_around` dispatch.
    #[must_use]
    pub fn has_single_new_line_around(&self) -> bool {
        match self {
            Self::SharedItem(b) => b.has_single_new_line_around(),
            _ => false,
        }
    }
    /// Java `is_variable_computed` dispatch.
    #[must_use]
    pub fn is_variable_computed(&self) -> bool {
        if let Some(r) = Self::is_variable_computed_chunk_0(self) {
            return r;
        }
        if let Some(r) = Self::is_variable_computed_chunk_1(self) {
            return r;
        }
        false
    }
    /// Java `get_src` dispatch.
    #[must_use]
    pub fn get_src(&self) -> Option<SourceId> {
        match self {
            Self::SharedItem(b) => b.get_src(),
            _ => self.base().src,
        }
    }
    /// Java `get_line_start_item` dispatch.
    #[must_use]
    pub fn get_line_start_item(&self) -> Option<SourceId> {
        match self {
            Self::SharedItem(b) => b.get_line_start_item(),
            _ => self.base().line_start_item,
        }
    }
    /// Java `get_pos` dispatch.
    #[must_use]
    pub fn get_pos(&self) -> i32 {
        match self {
            Self::SharedItem(b) => b.get_pos(),
            _ => self.base().pos,
        }
    }
    /// Java `set_pos` dispatch.
    pub fn set_pos(&mut self, pos: i32) {
        match self {
            Self::SharedItem(b) => b.set_pos(pos),
            _ => {
                self.base_mut().pos = pos;
            }
        }
    }
    /// Java `get_more_src` dispatch.
    #[must_use]
    pub fn get_more_src(&mut self) -> &mut Vec<GraphSourceItemPos> {
        match self {
            Self::SharedItem(b) => b.get_more_src(),
            _ => &mut self.base_mut().more_src,
        }
    }
    /// Java `get_line` dispatch.
    #[must_use]
    pub fn get_line(&self) -> i32 {
        match self {
            Self::SharedItem(b) => b.get_line(),
            _ => self
                .base()
                .src
                .as_ref()
                .map_or(0, |src| must_source_rc(*src).get_line()),
        }
    }
    /// Java `get_file` dispatch.
    #[must_use]
    pub fn get_file(&self) -> Option<String> {
        match self {
            Self::SharedItem(b) => b.get_file(),
            _ => self
                .base()
                .src
                .as_ref()
                .map(|src| must_source_rc(*src).get_file()),
        }
    }
    fn has_side_effect_chunk_0(&self) -> Option<bool> {
        match self {
            Self::AddActionItem(b) => Some(b.has_side_effect()),
            Self::AddAvm2Item(b) => Some(b.has_side_effect()),
            Self::AndActionItem(b) => Some(b.has_side_effect()),
            Self::AndItem(b) => Some(b.has_side_effect()),
            Self::AsTypeAvm2Item(b) => Some(b.has_side_effect()),
            Self::BinaryOpItemBase(b) => Some(b.has_side_effect()),
            Self::BitAndActionItem(b) => Some(b.has_side_effect()),
            Self::BitAndAvm2Item(b) => Some(b.has_side_effect()),
            Self::BitNotAvm2Item(b) => Some(b.has_side_effect()),
            Self::BitOrActionItem(b) => Some(b.has_side_effect()),
            Self::BitOrAvm2Item(b) => Some(b.has_side_effect()),
            Self::BitXorActionItem(b) => Some(b.has_side_effect()),
            Self::BitXorAvm2Item(b) => Some(b.has_side_effect()),
            Self::CallActionItem(b) => Some(b.has_side_effect()),
            Self::CallAvm2Item(_) => Some(<CallAvm2Item>::has_side_effect()),
            Self::CallFunctionActionItem(_) => Some(<CallFunctionActionItem>::has_side_effect()),
            Self::CallMethodActionItem(_) => Some(<CallMethodActionItem>::has_side_effect()),
            Self::CallMethodAvm2Item(_) => Some(<CallMethodAvm2Item>::has_side_effect()),
            Self::CallPropertyAvm2Item(_) => Some(<CallPropertyAvm2Item>::has_side_effect()),
            Self::CallStaticAvm2Item(_) => Some(<CallStaticAvm2Item>::has_side_effect()),
            Self::CallSuperAvm2Item(_) => Some(<CallSuperAvm2Item>::has_side_effect()),
            Self::CloneSpriteActionItem(_) => Some(<CloneSpriteActionItem>::has_side_effect()),
            Self::ConstructAvm2Item(_) => Some(<ConstructAvm2Item>::has_side_effect()),
            Self::ConstructPropAvm2Item(_) => Some(<ConstructPropAvm2Item>::has_side_effect()),
            Self::ConstructSuperAvm2Item(_) => Some(<ConstructSuperAvm2Item>::has_side_effect()),
            Self::DecLocalAvm2Item(_) => Some(<DecLocalAvm2Item>::has_side_effect()),
            Self::DefineLocalActionItem(_) => Some(<DefineLocalActionItem>::has_side_effect()),
            Self::DeleteActionItem(_) => Some(<DeleteActionItem>::has_side_effect()),
            Self::DivideActionItem(b) => Some(b.has_side_effect()),
            Self::DivideAvm2Item(b) => Some(b.has_side_effect()),
            Self::DuplicateItem(b) => Some(b.has_side_effect()),
            Self::DuplicateSourceItem(b) => Some(b.has_side_effect()),
            Self::EnumerateActionItem(_) => Some(<EnumerateActionItem>::has_side_effect()),
            Self::EnumerationAssignmentValueActionItem(b) => Some(b.has_side_effect()),
            Self::EqActionItem(b) => Some(b.has_side_effect()),
            Self::EqAvm2Item(b) => Some(b.has_side_effect()),
            Self::EvalActionItem(b) => Some(b.has_side_effect()),
            Self::FSCommand2ActionItem(_) => Some(<FSCommand2ActionItem>::has_side_effect()),
            Self::FSCommandActionItem(_) => Some(<FSCommandActionItem>::has_side_effect()),
            Self::FunctionActionItem(_) => Some(<FunctionActionItem>::has_side_effect()),
            Self::GeActionItem(b) => Some(b.has_side_effect()),
            Self::GeAvm2Item(b) => Some(b.has_side_effect()),
            Self::GetURL2ActionItem(b) => Some(b.has_side_effect()),
            Self::GetURLActionItem(_) => Some(<GetURLActionItem>::has_side_effect()),
            Self::GotoFrame2ActionItem(_) => Some(<GotoFrame2ActionItem>::has_side_effect()),
            Self::GotoFrameActionItem(_) => Some(<GotoFrameActionItem>::has_side_effect()),
            Self::GotoLabelActionItem(b) => Some(b.has_side_effect()),
            Self::GtActionItem(b) => Some(b.has_side_effect()),
            _ => None,
        }
    }
    fn has_side_effect_chunk_1(&self) -> Option<bool> {
        match self {
            Self::GtAvm2Item(b) => Some(b.has_side_effect()),
            Self::InActionItem(b) => Some(b.has_side_effect()),
            Self::IncLocalAvm2Item(_) => Some(<IncLocalAvm2Item>::has_side_effect()),
            Self::InitArrayActionItem(b) => Some(b.has_side_effect()),
            Self::InitObjectActionItem(b) => Some(b.has_side_effect()),
            Self::InstanceOfActionItem(b) => Some(b.has_side_effect()),
            Self::InstanceOfAvm2Item(b) => Some(b.has_side_effect()),
            Self::InvalidAvm2Item(_) => Some(<InvalidAvm2Item>::has_side_effect()),
            Self::IsTypeAvm2Item(b) => Some(b.has_side_effect()),
            Self::LShiftActionItem(b) => Some(b.has_side_effect()),
            Self::LShiftAvm2Item(b) => Some(b.has_side_effect()),
            Self::LeActionItem(b) => Some(b.has_side_effect()),
            Self::LeAvm2Item(b) => Some(b.has_side_effect()),
            Self::LoadMovieActionItem(b) => Some(b.has_side_effect()),
            Self::LoadMovieNumActionItem(b) => Some(b.has_side_effect()),
            Self::LoadVariablesActionItem(b) => Some(b.has_side_effect()),
            Self::LoadVariablesNumActionItem(b) => Some(b.has_side_effect()),
            Self::LtActionItem(b) => Some(b.has_side_effect()),
            Self::LtAvm2Item(b) => Some(b.has_side_effect()),
            Self::ModuloActionItem(b) => Some(b.has_side_effect()),
            Self::ModuloAvm2Item(b) => Some(b.has_side_effect()),
            Self::MultiplyActionItem(b) => Some(b.has_side_effect()),
            Self::MultiplyAvm2Item(b) => Some(b.has_side_effect()),
            Self::NameValuePair(b) => Some(b.has_side_effect()),
            Self::NegAvm2Item(b) => Some(b.has_side_effect()),
            Self::NeqActionItem(b) => Some(b.has_side_effect()),
            Self::NeqAvm2Item(b) => Some(b.has_side_effect()),
            Self::NewArrayAvm2Item(b) => Some(b.has_side_effect()),
            Self::NewMethodActionItem(_) => Some(<NewMethodActionItem>::has_side_effect()),
            Self::NewObjectActionItem(_) => Some(<NewObjectActionItem>::has_side_effect()),
            Self::NewObjectAvm2Item(b) => Some(b.has_side_effect()),
            Self::NextFrameActionItem(b) => Some(b.has_side_effect()),
            Self::OperationsInAvm2Item(b) => Some(b.has_side_effect()),
            Self::OrActionItem(b) => Some(b.has_side_effect()),
            Self::OrItem(b) => Some(b.has_side_effect()),
            Self::PlayActionItem(b) => Some(b.has_side_effect()),
            Self::PopItem(b) => Some(b.has_side_effect()),
            Self::PostDecrementActionItem(b) => Some(b.has_side_effect()),
            Self::PostDecrementAvm2Item(_) => Some(<PostDecrementAvm2Item>::has_side_effect()),
            Self::PostIncrementActionItem(b) => Some(b.has_side_effect()),
            Self::PostIncrementAvm2Item(_) => Some(<PostIncrementAvm2Item>::has_side_effect()),
            Self::PreDecrementActionItem(b) => Some(b.has_side_effect()),
            Self::PreDecrementAvm2Item(_) => Some(<PreDecrementAvm2Item>::has_side_effect()),
            Self::PreIncrementActionItem(b) => Some(b.has_side_effect()),
            Self::PreIncrementAvm2Item(_) => Some(<PreIncrementAvm2Item>::has_side_effect()),
            Self::PrevFrameActionItem(b) => Some(b.has_side_effect()),
            Self::PrintActionItem(b) => Some(b.has_side_effect()),
            Self::PrintAsBitmapActionItem(b) => Some(b.has_side_effect()),
            _ => None,
        }
    }
    fn has_side_effect_chunk_2(&self) -> Option<bool> {
        match self {
            Self::PrintAsBitmapNumActionItem(b) => Some(b.has_side_effect()),
            Self::PrintNumActionItem(b) => Some(b.has_side_effect()),
            Self::RShiftActionItem(b) => Some(b.has_side_effect()),
            Self::RShiftAvm2Item(b) => Some(b.has_side_effect()),
            Self::RemoveSpriteActionItem(b) => Some(b.has_side_effect()),
            Self::ReturnActionItem(_) => Some(<ReturnActionItem>::has_side_effect()),
            Self::ReturnValueAvm2Item(_) => Some(<ReturnValueAvm2Item>::has_side_effect()),
            Self::ReturnVoidAvm2Item(_) => Some(<ReturnVoidAvm2Item>::has_side_effect()),
            Self::SetLocalAvm2Item(_) => Some(<SetLocalAvm2Item>::has_side_effect()),
            Self::SetMemberActionItem(_) => Some(<SetMemberActionItem>::has_side_effect()),
            Self::SetPropertyActionItem(_) => Some(<SetPropertyActionItem>::has_side_effect()),
            Self::SetPropertyAvm2Item(_) => Some(<SetPropertyAvm2Item>::has_side_effect()),
            Self::SetSlotAvm2Item(_) => Some(<SetSlotAvm2Item>::has_side_effect()),
            Self::SetSuperAvm2Item(_) => Some(<SetSuperAvm2Item>::has_side_effect()),
            Self::SetTarget2ActionItem(b) => Some(b.has_side_effect()),
            Self::SetTargetActionItem(b) => Some(b.has_side_effect()),
            Self::SetTemporaryItem(b) => Some(b.has_side_effect()),
            Self::SetVariableActionItem(_) => Some(<SetVariableActionItem>::has_side_effect()),
            Self::SharedItem(b) => Some(b.has_side_effect()),
            Self::StartDragActionItem(_) => Some(<StartDragActionItem>::has_side_effect()),
            Self::StopActionItem(b) => Some(b.has_side_effect()),
            Self::StopAllSoundsActionItem(b) => Some(b.has_side_effect()),
            Self::StopDragActionItem(b) => Some(b.has_side_effect()),
            Self::StoreRegisterActionItem(_) => Some(<StoreRegisterActionItem>::has_side_effect()),
            Self::StrictEqActionItem(b) => Some(b.has_side_effect()),
            Self::StrictEqAvm2Item(b) => Some(b.has_side_effect()),
            Self::StrictModeActionItem(_) => Some(<StrictModeActionItem>::has_side_effect()),
            Self::StrictNeqActionItem(b) => Some(b.has_side_effect()),
            Self::StrictNeqAvm2Item(b) => Some(b.has_side_effect()),
            Self::StringAddActionItem(b) => Some(b.has_side_effect()),
            Self::StringEqActionItem(b) => Some(b.has_side_effect()),
            Self::StringGeActionItem(b) => Some(b.has_side_effect()),
            Self::StringGtActionItem(b) => Some(b.has_side_effect()),
            Self::StringLeActionItem(b) => Some(b.has_side_effect()),
            Self::StringLtActionItem(b) => Some(b.has_side_effect()),
            Self::StringNeActionItem(b) => Some(b.has_side_effect()),
            Self::SubtractActionItem(b) => Some(b.has_side_effect()),
            Self::SubtractAvm2Item(b) => Some(b.has_side_effect()),
            Self::SwapItem(_) => Some(<SwapItem>::has_side_effect()),
            Self::TemporaryItem(b) => Some(b.has_side_effect()),
            Self::ThrowActionItem(_) => Some(<ThrowActionItem>::has_side_effect()),
            Self::ThrowAvm2Item(_) => Some(<ThrowAvm2Item>::has_side_effect()),
            Self::ToggleHighQualityActionItem(b) => Some(b.has_side_effect()),
            Self::TraceActionItem(b) => Some(b.has_side_effect()),
            Self::TypeOfAvm2Item(b) => Some(b.has_side_effect()),
            Self::URShiftActionItem(b) => Some(b.has_side_effect()),
            Self::URShiftAvm2Item(b) => Some(b.has_side_effect()),
            Self::UnLoadMovieActionItem(b) => Some(b.has_side_effect()),
            _ => None,
        }
    }
    fn has_side_effect_chunk_3(&self) -> Option<bool> {
        match self {
            Self::UnLoadMovieNumActionItem(b) => Some(b.has_side_effect()),
            Self::UnPlusAvm2Item(b) => Some(b.has_side_effect()),
            Self::UnaryOpItemBase(b) => Some(b.has_side_effect()),
            Self::UnsupportedActionItem(_) => Some(<UnsupportedActionItem>::has_side_effect()),
            _ => None,
        }
    }
    fn is_compile_time_chunk_0(&self) -> Option<bool> {
        match self {
            Self::AddActionItem(b) => Some(b.is_compile_time()),
            Self::AddAvm2Item(b) => Some(b.is_compile_time()),
            Self::AndActionItem(b) => Some(b.is_compile_time()),
            Self::AndItem(b) => Some(b.is_compile_time()),
            Self::AsTypeAvm2Item(b) => Some(b.is_compile_time()),
            Self::AsciiToCharActionItem(b) => Some(b.is_compile_time()),
            Self::BinaryOpItemBase(b) => Some(b.is_compile_time()),
            Self::BitAndActionItem(b) => Some(b.is_compile_time()),
            Self::BitAndAvm2Item(b) => Some(b.is_compile_time()),
            Self::BitOrActionItem(b) => Some(b.is_compile_time()),
            Self::BitOrAvm2Item(b) => Some(b.is_compile_time()),
            Self::BitXorActionItem(b) => Some(b.is_compile_time()),
            Self::BitXorAvm2Item(b) => Some(b.is_compile_time()),
            Self::BooleanAvm2Item(_) => Some(<BooleanAvm2Item>::is_compile_time()),
            Self::CallAvm2Item(b) => Some(b.is_compile_time()),
            Self::CallFunctionActionItem(b) => Some(b.is_compile_time()),
            Self::CharToAsciiActionItem(b) => Some(b.is_compile_time()),
            Self::CoerceAvm2Item(b) => Some(b.is_compile_time()),
            Self::ConvertAvm2Item(b) => Some(b.is_compile_time()),
            Self::DecimalValueAvm2Item(_) => Some(<DecimalValueAvm2Item>::is_compile_time()),
            Self::DecrementActionItem(b) => Some(b.is_compile_time()),
            Self::DecrementAvm2Item(b) => Some(b.is_compile_time()),
            Self::DirectValueActionItem(b) => Some(b.is_compile_time()),
            Self::DivideActionItem(b) => Some(b.is_compile_time()),
            Self::DivideAvm2Item(b) => Some(b.is_compile_time()),
            Self::DoubleValueAvm2Item(_) => Some(<DoubleValueAvm2Item>::is_compile_time()),
            Self::DuplicateItem(b) => Some(b.is_compile_time()),
            Self::DuplicateSourceItem(b) => Some(b.is_compile_time()),
            Self::EqActionItem(b) => Some(b.is_compile_time()),
            Self::EqAvm2Item(b) => Some(b.is_compile_time()),
            Self::FalseItem(_) => Some(<FalseItem>::is_compile_time()),
            Self::Float4ValueAvm2Item(_) => Some(<Float4ValueAvm2Item>::is_compile_time()),
            Self::FloatValueAvm2Item(_) => Some(<FloatValueAvm2Item>::is_compile_time()),
            Self::GeActionItem(b) => Some(b.is_compile_time()),
            Self::GeAvm2Item(b) => Some(b.is_compile_time()),
            Self::GetPropertyAvm2Item(b) => Some(b.is_compile_time()),
            Self::GtActionItem(b) => Some(b.is_compile_time()),
            Self::GtAvm2Item(b) => Some(b.is_compile_time()),
            Self::IfItem(b) => Some(b.is_compile_time()),
            Self::InActionItem(b) => Some(b.is_compile_time()),
            Self::IncrementActionItem(b) => Some(b.is_compile_time()),
            Self::IncrementAvm2Item(b) => Some(b.is_compile_time()),
            Self::InstanceOfActionItem(b) => Some(b.is_compile_time()),
            Self::InstanceOfAvm2Item(b) => Some(b.is_compile_time()),
            Self::IntegerValueAvm2Item(_) => Some(<IntegerValueAvm2Item>::is_compile_time()),
            Self::IntegerValueItem(_) => Some(<IntegerValueItem>::is_compile_time()),
            Self::IsTypeAvm2Item(b) => Some(b.is_compile_time()),
            Self::LShiftActionItem(b) => Some(b.is_compile_time()),
            _ => None,
        }
    }
    fn is_compile_time_chunk_1(&self) -> Option<bool> {
        match self {
            Self::LShiftAvm2Item(b) => Some(b.is_compile_time()),
            Self::LeActionItem(b) => Some(b.is_compile_time()),
            Self::LeAvm2Item(b) => Some(b.is_compile_time()),
            Self::LocalRegAvm2Item(b) => Some(b.is_compile_time()),
            Self::LtActionItem(b) => Some(b.is_compile_time()),
            Self::LtAvm2Item(b) => Some(b.is_compile_time()),
            Self::MBAsciiToCharActionItem(b) => Some(b.is_compile_time()),
            Self::MBCharToAsciiActionItem(b) => Some(b.is_compile_time()),
            Self::ModuloActionItem(b) => Some(b.is_compile_time()),
            Self::ModuloAvm2Item(b) => Some(b.is_compile_time()),
            Self::MultiplyActionItem(b) => Some(b.is_compile_time()),
            Self::MultiplyAvm2Item(b) => Some(b.is_compile_time()),
            Self::NeqActionItem(b) => Some(b.is_compile_time()),
            Self::NeqAvm2Item(b) => Some(b.is_compile_time()),
            Self::NewArrayAvm2Item(b) => Some(b.is_compile_time()),
            Self::NewObjectAvm2Item(b) => Some(b.is_compile_time()),
            Self::NotItem(b) => Some(b.is_compile_time()),
            Self::NullAvm2Item(_) => Some(<NullAvm2Item>::is_compile_time()),
            Self::OperationsInAvm2Item(b) => Some(b.is_compile_time()),
            Self::OrActionItem(b) => Some(b.is_compile_time()),
            Self::OrItem(b) => Some(b.is_compile_time()),
            Self::PreDecrementActionItem(b) => Some(b.is_compile_time()),
            Self::PreIncrementActionItem(b) => Some(b.is_compile_time()),
            Self::RShiftActionItem(b) => Some(b.is_compile_time()),
            Self::RShiftAvm2Item(b) => Some(b.is_compile_time()),
            Self::RegExpAvm2Item(_) => Some(<RegExpAvm2Item>::is_compile_time()),
            Self::ReturnActionItem(_) => Some(<ReturnActionItem>::is_compile_time()),
            Self::SetTemporaryItem(b) => Some(b.is_compile_time()),
            Self::SetVariableActionItem(b) => Some(b.is_compile_time()),
            Self::SharedItem(b) => Some(b.is_compile_time()),
            Self::StrictEqActionItem(b) => Some(b.is_compile_time()),
            Self::StrictEqAvm2Item(b) => Some(b.is_compile_time()),
            Self::StrictNeqActionItem(b) => Some(b.is_compile_time()),
            Self::StrictNeqAvm2Item(b) => Some(b.is_compile_time()),
            Self::StringAvm2Item(_) => Some(<StringAvm2Item>::is_compile_time()),
            Self::StringEqActionItem(b) => Some(b.is_compile_time()),
            Self::StringGeActionItem(b) => Some(b.is_compile_time()),
            Self::StringGtActionItem(b) => Some(b.is_compile_time()),
            Self::StringLeActionItem(b) => Some(b.is_compile_time()),
            Self::StringLengthActionItem(b) => Some(b.is_compile_time()),
            Self::StringLtActionItem(b) => Some(b.is_compile_time()),
            Self::StringNeActionItem(b) => Some(b.is_compile_time()),
            Self::SubtractActionItem(b) => Some(b.is_compile_time()),
            Self::SubtractAvm2Item(b) => Some(b.is_compile_time()),
            Self::TargetPathActionItem(b) => Some(b.is_compile_time()),
            Self::TemporaryItem(b) => Some(b.is_compile_time()),
            Self::ToIntegerActionItem(b) => Some(b.is_compile_time()),
            Self::ToNumberActionItem(b) => Some(b.is_compile_time()),
            _ => None,
        }
    }
    fn is_compile_time_chunk_2(&self) -> Option<bool> {
        match self {
            Self::ToStringActionItem(b) => Some(b.is_compile_time()),
            Self::TrueItem(_) => Some(<TrueItem>::is_compile_time()),
            Self::TypeOfActionItem(b) => Some(b.is_compile_time()),
            Self::TypeOfAvm2Item(b) => Some(b.is_compile_time()),
            Self::URShiftActionItem(b) => Some(b.is_compile_time()),
            Self::URShiftAvm2Item(b) => Some(b.is_compile_time()),
            Self::UnaryOpItemBase(b) => Some(b.is_compile_time()),
            Self::UndefinedAvm2Item(_) => Some(<UndefinedAvm2Item>::is_compile_time()),
            Self::UnresolvedConstantActionItem(_) => {
                Some(<UnresolvedConstantActionItem>::is_compile_time())
            }
            _ => None,
        }
    }
    fn get_first_part_chunk_0(&self) -> Option<GraphPartRef> {
        match self {
            Self::AddActionItem(b) => b.get_first_part(),
            Self::AddAvm2Item(b) => b.get_first_part(),
            Self::AndActionItem(b) => b.get_first_part(),
            Self::AndItem(b) => b.get_first_part(),
            Self::AsTypeAvm2Item(b) => b.get_first_part(),
            Self::BinaryOpItemBase(b) => b.get_first_part(),
            Self::BitAndActionItem(b) => b.get_first_part(),
            Self::BitAndAvm2Item(b) => b.get_first_part(),
            Self::BitOrActionItem(b) => b.get_first_part(),
            Self::BitOrAvm2Item(b) => b.get_first_part(),
            Self::BitXorActionItem(b) => b.get_first_part(),
            Self::BitXorAvm2Item(b) => b.get_first_part(),
            Self::CallActionItem(b) => b.get_first_part(),
            Self::DivideActionItem(b) => b.get_first_part(),
            Self::DivideAvm2Item(b) => b.get_first_part(),
            Self::EqActionItem(b) => b.get_first_part(),
            Self::EvalActionItem(b) => b.get_first_part(),
            Self::GeActionItem(b) => b.get_first_part(),
            Self::GtActionItem(b) => b.get_first_part(),
            Self::InActionItem(b) => b.get_first_part(),
            Self::InstanceOfActionItem(b) => b.get_first_part(),
            Self::InstanceOfAvm2Item(b) => b.get_first_part(),
            Self::IsTypeAvm2Item(b) => b.get_first_part(),
            Self::LShiftActionItem(b) => b.get_first_part(),
            Self::LShiftAvm2Item(b) => b.get_first_part(),
            Self::LeActionItem(b) => b.get_first_part(),
            Self::LtActionItem(b) => b.get_first_part(),
            Self::ModuloActionItem(b) => b.get_first_part(),
            Self::ModuloAvm2Item(b) => b.get_first_part(),
            Self::MultiplyActionItem(b) => b.get_first_part(),
            Self::MultiplyAvm2Item(b) => b.get_first_part(),
            Self::NeqActionItem(b) => b.get_first_part(),
            Self::OperationsInAvm2Item(b) => b.get_first_part(),
            Self::OrActionItem(b) => b.get_first_part(),
            Self::OrItem(b) => b.get_first_part(),
            Self::PreDecrementActionItem(b) => b.get_first_part(),
            Self::PreIncrementActionItem(b) => b.get_first_part(),
            Self::RShiftActionItem(b) => b.get_first_part(),
            Self::RShiftAvm2Item(b) => b.get_first_part(),
            Self::RemoveSpriteActionItem(b) => b.get_first_part(),
            Self::SetMemberActionItem(b) => b.get_first_part(),
            Self::SetPropertyActionItem(b) => b.get_first_part(),
            Self::SetVariableActionItem(b) => b.get_first_part(),
            Self::SharedItem(b) => b.get_first_part(),
            Self::StoreRegisterActionItem(b) => b.get_first_part(),
            Self::StrictEqActionItem(b) => b.get_first_part(),
            Self::StrictNeqActionItem(b) => b.get_first_part(),
            Self::StringAddActionItem(b) => b.get_first_part(),
            _ => None,
        }
    }
    fn get_first_part_chunk_1(&self) -> Option<GraphPartRef> {
        match self {
            Self::StringEqActionItem(b) => b.get_first_part(),
            Self::StringGeActionItem(b) => b.get_first_part(),
            Self::StringGtActionItem(b) => b.get_first_part(),
            Self::StringLeActionItem(b) => b.get_first_part(),
            Self::StringLtActionItem(b) => b.get_first_part(),
            Self::StringNeActionItem(b) => b.get_first_part(),
            Self::SubtractActionItem(b) => b.get_first_part(),
            Self::SubtractAvm2Item(b) => b.get_first_part(),
            Self::TraceActionItem(b) => b.get_first_part(),
            Self::URShiftActionItem(b) => b.get_first_part(),
            Self::URShiftAvm2Item(b) => b.get_first_part(),
            Self::UniversalLoopItem(b) => b.get_first_part(),
            _ => None,
        }
    }
    fn is_variable_computed_chunk_0(&self) -> Option<bool> {
        match self {
            Self::AddActionItem(b) => Some(b.is_variable_computed()),
            Self::AddAvm2Item(b) => Some(b.is_variable_computed()),
            Self::AndActionItem(b) => Some(b.is_variable_computed()),
            Self::AndItem(b) => Some(b.is_variable_computed()),
            Self::AsTypeAvm2Item(b) => Some(b.is_variable_computed()),
            Self::BinaryOpItemBase(b) => Some(b.is_variable_computed()),
            Self::BitAndActionItem(b) => Some(b.is_variable_computed()),
            Self::BitAndAvm2Item(b) => Some(b.is_variable_computed()),
            Self::BitOrActionItem(b) => Some(b.is_variable_computed()),
            Self::BitOrAvm2Item(b) => Some(b.is_variable_computed()),
            Self::BitXorActionItem(b) => Some(b.is_variable_computed()),
            Self::BitXorAvm2Item(b) => Some(b.is_variable_computed()),
            Self::DirectValueActionItem(b) => Some(b.is_variable_computed()),
            Self::DivideActionItem(b) => Some(b.is_variable_computed()),
            Self::DivideAvm2Item(b) => Some(b.is_variable_computed()),
            Self::DuplicateItem(b) => Some(b.is_variable_computed()),
            Self::DuplicateSourceItem(b) => Some(b.is_variable_computed()),
            Self::EqActionItem(b) => Some(b.is_variable_computed()),
            Self::EqAvm2Item(b) => Some(b.is_variable_computed()),
            Self::GeActionItem(b) => Some(b.is_variable_computed()),
            Self::GeAvm2Item(b) => Some(b.is_variable_computed()),
            Self::GetVariableActionItem(_) => Some(<GetVariableActionItem>::is_variable_computed()),
            Self::GtActionItem(b) => Some(b.is_variable_computed()),
            Self::GtAvm2Item(b) => Some(b.is_variable_computed()),
            Self::InActionItem(b) => Some(b.is_variable_computed()),
            Self::InstanceOfActionItem(b) => Some(b.is_variable_computed()),
            Self::InstanceOfAvm2Item(b) => Some(b.is_variable_computed()),
            Self::IsTypeAvm2Item(b) => Some(b.is_variable_computed()),
            Self::LShiftActionItem(b) => Some(b.is_variable_computed()),
            Self::LShiftAvm2Item(b) => Some(b.is_variable_computed()),
            Self::LeActionItem(b) => Some(b.is_variable_computed()),
            Self::LeAvm2Item(b) => Some(b.is_variable_computed()),
            Self::LtActionItem(b) => Some(b.is_variable_computed()),
            Self::LtAvm2Item(b) => Some(b.is_variable_computed()),
            Self::ModuloActionItem(b) => Some(b.is_variable_computed()),
            Self::ModuloAvm2Item(b) => Some(b.is_variable_computed()),
            Self::MultiplyActionItem(b) => Some(b.is_variable_computed()),
            Self::MultiplyAvm2Item(b) => Some(b.is_variable_computed()),
            Self::NeqActionItem(b) => Some(b.is_variable_computed()),
            Self::NeqAvm2Item(b) => Some(b.is_variable_computed()),
            Self::OperationsInAvm2Item(b) => Some(b.is_variable_computed()),
            Self::OrActionItem(b) => Some(b.is_variable_computed()),
            Self::OrItem(b) => Some(b.is_variable_computed()),
            Self::PreDecrementActionItem(b) => Some(b.is_variable_computed()),
            Self::PreIncrementActionItem(b) => Some(b.is_variable_computed()),
            Self::RShiftActionItem(b) => Some(b.is_variable_computed()),
            Self::RShiftAvm2Item(b) => Some(b.is_variable_computed()),
            Self::SetTemporaryItem(b) => Some(b.is_variable_computed()),
            _ => None,
        }
    }
    fn is_variable_computed_chunk_1(&self) -> Option<bool> {
        match self {
            Self::SharedItem(b) => Some(b.is_variable_computed()),
            Self::StrictEqActionItem(b) => Some(b.is_variable_computed()),
            Self::StrictEqAvm2Item(b) => Some(b.is_variable_computed()),
            Self::StrictNeqActionItem(b) => Some(b.is_variable_computed()),
            Self::StrictNeqAvm2Item(b) => Some(b.is_variable_computed()),
            Self::StringAddActionItem(b) => Some(b.is_variable_computed()),
            Self::StringEqActionItem(b) => Some(b.is_variable_computed()),
            Self::StringGeActionItem(b) => Some(b.is_variable_computed()),
            Self::StringGtActionItem(b) => Some(b.is_variable_computed()),
            Self::StringLeActionItem(b) => Some(b.is_variable_computed()),
            Self::StringLtActionItem(b) => Some(b.is_variable_computed()),
            Self::StringNeActionItem(b) => Some(b.is_variable_computed()),
            Self::SubtractActionItem(b) => Some(b.is_variable_computed()),
            Self::SubtractAvm2Item(b) => Some(b.is_variable_computed()),
            Self::TemporaryItem(b) => Some(b.is_variable_computed()),
            Self::URShiftActionItem(b) => Some(b.is_variable_computed()),
            Self::URShiftAvm2Item(b) => Some(b.is_variable_computed()),
            Self::UnaryOpItemBase(b) => Some(b.is_variable_computed()),
            Self::UnresolvedConstantActionItem(b) => Some(b.is_variable_computed()),
            _ => None,
        }
    }
}
