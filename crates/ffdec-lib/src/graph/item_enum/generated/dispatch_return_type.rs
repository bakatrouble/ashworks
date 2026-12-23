// SPDX-License-Identifier: LGPL-3.0-or-later
//! `GraphItem` dispatch (generated arms; see `mod.rs`).

use crate::flash::abc::avm2::model::alchemy_sign_extend_avm2_item::AlchemySignExtendAvm2Item;
use crate::flash::abc::avm2::model::alchemy_store_avm2_item::AlchemyStoreAvm2Item;
use crate::flash::abc::avm2::model::apply_type_avm2_item::ApplyTypeAvm2Item;
use crate::flash::abc::avm2::model::boolean_avm2_item::BooleanAvm2Item;
use crate::flash::abc::avm2::model::call_method_avm2_item::CallMethodAvm2Item;
use crate::flash::abc::avm2::model::call_static_avm2_item::CallStaticAvm2Item;
use crate::flash::abc::avm2::model::call_super_avm2_item::CallSuperAvm2Item;
use crate::flash::abc::avm2::model::class_avm2_item::ClassAvm2Item;
use crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item;
use crate::flash::abc::avm2::model::clauses::filter_avm2_item::FilterAvm2Item;
use crate::flash::abc::avm2::model::clauses::for_each_in_avm2_item::ForEachInAvm2Item;
use crate::flash::abc::avm2::model::clauses::for_in_avm2_item::ForInAvm2Item;
use crate::flash::abc::avm2::model::clauses::try_avm2_item::TryAvm2Item;
use crate::flash::abc::avm2::model::construct_super_avm2_item::ConstructSuperAvm2Item;
use crate::flash::abc::avm2::model::d_nan_avm2_item::DNanAvm2Item;
use crate::flash::abc::avm2::model::dec_local_avm2_item::DecLocalAvm2Item;
use crate::flash::abc::avm2::model::decimal_value_avm2_item::DecimalValueAvm2Item;
use crate::flash::abc::avm2::model::default_xml_namespace::DefaultXmlNamespace;
use crate::flash::abc::avm2::model::double_value_avm2_item::DoubleValueAvm2Item;
use crate::flash::abc::avm2::model::escape_x_attr_avm2_item::EscapeXAttrAvm2Item;
use crate::flash::abc::avm2::model::escape_x_elem_avm2_item::EscapeXElemAvm2Item;
use crate::flash::abc::avm2::model::filtered_check_avm2_item::FilteredCheckAvm2Item;
use crate::flash::abc::avm2::model::find_def_avm2_item::FindDefAvm2Item;
use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use crate::flash::abc::avm2::model::float_value_avm2_item::FloatValueAvm2Item;
use crate::flash::abc::avm2::model::float4_value_avm2_item::Float4ValueAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::get_descendants_avm2_item::GetDescendantsAvm2Item;
use crate::flash::abc::avm2::model::global_avm2_item::GlobalAvm2Item;
use crate::flash::abc::avm2::model::has_next_avm2_item::HasNextAvm2Item;
use crate::flash::abc::avm2::model::in_avm2_item::InAvm2Item as ModelInAvm2Item;
use crate::flash::abc::avm2::model::inc_local_avm2_item::IncLocalAvm2Item;
use crate::flash::abc::avm2::model::init_property_avm2_item::InitPropertyAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::invalid_avm2_item::InvalidAvm2Item;
use crate::flash::abc::avm2::model::name_space_avm2_item::NameSpaceAvm2Item;
use crate::flash::abc::avm2::model::name_value_pair::NameValuePair;
use crate::flash::abc::avm2::model::nan_avm2_item::NanAvm2Item;
use crate::flash::abc::avm2::model::new_activation_avm2_item::NewActivationAvm2Item;
use crate::flash::abc::avm2::model::new_array_avm2_item::NewArrayAvm2Item;
use crate::flash::abc::avm2::model::new_function_avm2_item::NewFunctionAvm2Item;
use crate::flash::abc::avm2::model::new_object_avm2_item::NewObjectAvm2Item;
use crate::flash::abc::avm2::model::next_name_avm2_item::NextNameAvm2Item;
use crate::flash::abc::avm2::model::next_value_avm2_item::NextValueAvm2Item;
use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use crate::flash::abc::avm2::model::operations::bit_and_avm2_item::BitAndAvm2Item;
use crate::flash::abc::avm2::model::operations::bit_not_avm2_item::BitNotAvm2Item;
use crate::flash::abc::avm2::model::operations::bit_or_avm2_item::BitOrAvm2Item;
use crate::flash::abc::avm2::model::operations::bit_xor_avm2_item::BitXorAvm2Item;
use crate::flash::abc::avm2::model::operations::delete_property_avm2_item::DeletePropertyAvm2Item;
use crate::flash::abc::avm2::model::operations::divide_avm2_item::DivideAvm2Item;
use crate::flash::abc::avm2::model::operations::eq_avm2_item::EqAvm2Item;
use crate::flash::abc::avm2::model::operations::ge_avm2_item::GeAvm2Item;
use crate::flash::abc::avm2::model::operations::gt_avm2_item::GtAvm2Item;
use crate::flash::abc::avm2::model::operations::in_avm2_item::InAvm2Item as OperationsInAvm2Item;
use crate::flash::abc::avm2::model::operations::instance_of_avm2_item::InstanceOfAvm2Item;
use crate::flash::abc::avm2::model::operations::is_type_avm2_item::IsTypeAvm2Item;
use crate::flash::abc::avm2::model::operations::le_avm2_item::LeAvm2Item;
use crate::flash::abc::avm2::model::operations::lshift_avm2_item::LShiftAvm2Item;
use crate::flash::abc::avm2::model::operations::lt_avm2_item::LtAvm2Item;
use crate::flash::abc::avm2::model::operations::modulo_avm2_item::ModuloAvm2Item;
use crate::flash::abc::avm2::model::operations::multiply_avm2_item::MultiplyAvm2Item;
use crate::flash::abc::avm2::model::operations::neg_avm2_item::NegAvm2Item;
use crate::flash::abc::avm2::model::operations::neq_avm2_item::NeqAvm2Item;
use crate::flash::abc::avm2::model::operations::rshift_avm2_item::RShiftAvm2Item;
use crate::flash::abc::avm2::model::operations::strict_eq_avm2_item::StrictEqAvm2Item;
use crate::flash::abc::avm2::model::operations::strict_neq_avm2_item::StrictNeqAvm2Item;
use crate::flash::abc::avm2::model::operations::subtract_avm2_item::SubtractAvm2Item;
use crate::flash::abc::avm2::model::operations::type_of_avm2_item::TypeOfAvm2Item;
use crate::flash::abc::avm2::model::operations::un_plus_avm2_item::UnPlusAvm2Item;
use crate::flash::abc::avm2::model::operations::urshift_avm2_item::URShiftAvm2Item;
use crate::flash::abc::avm2::model::reg_exp_avm2_item::RegExpAvm2Item;
use crate::flash::abc::avm2::model::return_value_avm2_item::ReturnValueAvm2Item;
use crate::flash::abc::avm2::model::return_void_avm2_item::ReturnVoidAvm2Item;
use crate::flash::abc::avm2::model::store_new_activation_avm2_item::StoreNewActivationAvm2Item;
use crate::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use crate::flash::abc::avm2::model::throw_avm2_item::ThrowAvm2Item;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::flash::abc::avm2::model::unparsed_avm2_item::UnparsedAvm2Item;
use crate::flash::abc::avm2::model::with_avm2_item::WithAvm2Item;
use crate::flash::abc::avm2::model::with_end_avm2_item::WithEndAvm2Item;
use crate::flash::abc::avm2::model::with_object_avm2_item::WithObjectAvm2Item;
use crate::flash::abc::avm2::model::xml_avm2_item::XmlAvm2Item;
use crate::flash::action::model::call_function_action_item::CallFunctionActionItem;
use crate::flash::action::model::call_method_action_item::CallMethodActionItem;
use crate::flash::action::model::cast_op_action_item::CastOpActionItem;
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
use crate::flash::action::model::enumerated_value_action_item::EnumeratedValueActionItem;
use crate::flash::action::model::exit_items::ReturnActionItem;
use crate::flash::action::model::exit_items::ThrowActionItem;
use crate::flash::action::model::extends_implements_items::ExtendsActionItem;
use crate::flash::action::model::extends_implements_items::ImplementsOpActionItem;
use crate::flash::action::model::fscommand_items::FSCommand2ActionItem;
use crate::flash::action::model::fscommand_items::FSCommandActionItem;
use crate::flash::action::model::function_action_item::FunctionActionItem;
use crate::flash::action::model::get_member_action_item::GetMemberActionItem;
use crate::flash::action::model::get_property_action_item::GetPropertyActionItem;
use crate::flash::action::model::get_variable_action_item::GetVariableActionItem;
use crate::flash::action::model::goto_frame2_action_item::GotoFrame2ActionItem;
use crate::flash::action::model::init_array_action_item::InitArrayActionItem;
use crate::flash::action::model::init_object_action_item::InitObjectActionItem;
use crate::flash::action::model::new_method_action_item::NewMethodActionItem;
use crate::flash::action::model::new_object_action_item::NewObjectActionItem;
use crate::flash::action::model::operations::add_action_item::AddActionItem;
use crate::flash::action::model::operations::bit_xor_action_item::BitXorActionItem;
use crate::flash::action::model::operations::string_add_action_item::StringAddActionItem;
use crate::flash::action::model::operations::subtract_action_item::SubtractActionItem;
use crate::flash::action::model::print_items::CloneSpriteActionItem;
use crate::flash::action::model::profile::castlecrashers::ToBooleanActionItem;
use crate::flash::action::model::random_number_action_item::RandomNumberActionItem;
use crate::flash::action::model::set_member_action_item::SetMemberActionItem;
use crate::flash::action::model::set_property_action_item::SetPropertyActionItem;
use crate::flash::action::model::set_variable_action_item::SetVariableActionItem;
use crate::flash::action::model::start_drag_action_item::StartDragActionItem;
use crate::flash::action::model::store_register_action_item::StoreRegisterActionItem;
use crate::flash::action::model::strict_pop_items::PopActionItem;
use crate::flash::action::model::strict_pop_items::StrictModeActionItem;
use crate::flash::action::model::string_items::GetURLActionItem;
use crate::flash::action::model::string_items::GotoFrameActionItem;
use crate::flash::action::model::temporary_register::TemporaryRegister;
use crate::flash::action::model::temporary_register_mark::TemporaryRegisterMark;
use crate::flash::action::model::timer_items::GetTimeActionItem;
use crate::flash::action::model::timer_items::GetVersionActionItem;
use crate::flash::action::model::type_of_action_item::MBStringLengthActionItem;
use crate::flash::action::model::type_of_action_item::TypeOfActionItem;
use crate::flash::action::model::unresolved_constant_action_item::UnresolvedConstantActionItem;
use crate::flash::action::model::unsupported_action_item::UnsupportedActionItem;
use crate::flash::action::parser::script::variable_action_item::VariableActionItem;
use crate::graph::item_arena::ItemId;
use crate::graph::mark_item::MarkItem;
use crate::graph::model::any_item::AnyItem;
use crate::graph::model::binary_op_item::BinaryOpItemBase;
use crate::graph::model::block_item::BlockItem;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::comment_item::CommentItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::default_item::DefaultItem;
use crate::graph::model::doc_comment_item::DocCommentItem;
use crate::graph::model::dowhile_item::DoWhileItem;
use crate::graph::model::empty_command::EmptyCommand;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::for_item::ForItem;
use crate::graph::model::goto_item::GotoItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::integer_value_item::IntegerValueItem;
use crate::graph::model::ir_only_item::IrOnlyItem;
use crate::graph::model::label_item::LabelItem;
use crate::graph::model::not_item::NotItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::script_end_item::ScriptEndItem;
use crate::graph::model::swap_item::SwapItem;
use crate::graph::model::switch_item::SwitchItem;
use crate::graph::model::true_item::TrueItem;
use crate::graph::model::unary_op_item::UnaryOpItemBase;
use crate::graph::model::unbounded_type_item::UnboundedTypeItem;
use crate::graph::model::while_item::WhileItem;
use crate::graph::not_compile_time_item::NotCompileTimeItem;
use crate::graph::type_function_item::TypeFunctionItem;
use crate::graph::type_item::TypeItem;

use super::GraphItem;

impl GraphItem {
    /// Java `return_type` dispatch.
    #[must_use]
    pub fn return_type(&self, self_id: ItemId) -> ItemId {
        if let Some(r) = Self::return_type_chunk_0(self, self_id) {
            return r;
        }
        if let Some(r) = Self::return_type_chunk_1(self, self_id) {
            return r;
        }
        if let Some(r) = Self::return_type_chunk_2(self, self_id) {
            return r;
        }
        if let Some(r) = Self::return_type_chunk_3(self, self_id) {
            return r;
        }
        if let Some(r) = Self::return_type_chunk_4(self, self_id) {
            return r;
        }
        if let Some(r) = Self::return_type_chunk_5(self, self_id) {
            return r;
        }
        unreachable!("all variants dispatch")
    }
    fn return_type_chunk_0(&self, self_id: ItemId) -> Option<ItemId> {
        match self {
            Self::AddActionItem(_) => Some(<AddActionItem>::return_type(self_id)),
            Self::AddAvm2Item(b) => Some(b.return_type(self_id)),
            Self::AlchemyLoadAvm2Item(b) => Some(b.return_type(self_id)),
            Self::AlchemySignExtendAvm2Item(_) => {
                Some(<AlchemySignExtendAvm2Item>::return_type(self_id))
            }
            Self::AlchemyStoreAvm2Item(_) => Some(<AlchemyStoreAvm2Item>::return_type(self_id)),
            Self::AndActionItem(b) => Some(b.return_type(self_id)),
            Self::AndItem(b) => Some(b.return_type(self_id)),
            Self::AnyItem(_) => Some(<AnyItem>::return_type(self_id)),
            Self::ApplyTypeAvm2Item(_) => Some(<ApplyTypeAvm2Item>::return_type(self_id)),
            Self::AsTypeAvm2Item(b) => Some(b.return_type(self_id)),
            Self::AsciiToCharActionItem(b) => Some(b.return_type(self_id)),
            Self::BinaryOpItemBase(_) => Some(<BinaryOpItemBase>::return_type(self_id)),
            Self::BitAndActionItem(b) => Some(b.return_type(self_id)),
            Self::BitAndAvm2Item(_) => Some(<BitAndAvm2Item>::return_type(self_id)),
            Self::BitNotAvm2Item(_) => Some(<BitNotAvm2Item>::return_type(self_id)),
            Self::BitOrActionItem(b) => Some(b.return_type(self_id)),
            Self::BitOrAvm2Item(_) => Some(<BitOrAvm2Item>::return_type(self_id)),
            Self::BitXorActionItem(_) => Some(<BitXorActionItem>::return_type(self_id)),
            Self::BitXorAvm2Item(_) => Some(<BitXorAvm2Item>::return_type(self_id)),
            Self::BlockItem(_) => Some(<BlockItem>::return_type(self_id)),
            Self::BooleanAvm2Item(_) => Some(<BooleanAvm2Item>::return_type(self_id)),
            Self::BreakItem(_) => Some(<BreakItem>::return_type(self_id)),
            Self::CallActionItem(b) => Some(b.return_type(self_id)),
            Self::CallAvm2Item(b) => Some(b.return_type(self_id)),
            Self::CallFunctionActionItem(_) => Some(<CallFunctionActionItem>::return_type(self_id)),
            Self::CallMethodActionItem(_) => Some(<CallMethodActionItem>::return_type(self_id)),
            Self::CallMethodAvm2Item(_) => Some(<CallMethodAvm2Item>::return_type(self_id)),
            Self::CallPropertyAvm2Item(b) => Some(b.return_type(self_id)),
            Self::CallStaticAvm2Item(_) => Some(<CallStaticAvm2Item>::return_type(self_id)),
            Self::CallSuperAvm2Item(_) => Some(<CallSuperAvm2Item>::return_type(self_id)),
            Self::CastOpActionItem(_) => Some(<CastOpActionItem>::return_type(self_id)),
            Self::CharToAsciiActionItem(b) => Some(b.return_type(self_id)),
            Self::ClassActionItem(_) => Some(<ClassActionItem>::return_type(self_id)),
            Self::ClassAvm2Item(_) => Some(<ClassAvm2Item>::return_type(self_id)),
            Self::CloneSpriteActionItem(_) => Some(<CloneSpriteActionItem>::return_type(self_id)),
            Self::CoerceAvm2Item(b) => Some(b.return_type(self_id)),
            Self::CommaExpressionItem(b) => Some(b.return_type(self_id)),
            Self::CommentItem(_) => Some(<CommentItem>::return_type(self_id)),
            Self::ConstructAvm2Item(b) => Some(b.return_type(self_id)),
            Self::ConstructPropAvm2Item(b) => Some(b.return_type(self_id)),
            Self::ConstructSuperAvm2Item(_) => Some(<ConstructSuperAvm2Item>::return_type(self_id)),
            Self::ContinueItem(_) => Some(<ContinueItem>::return_type(self_id)),
            Self::ConvertAvm2Item(b) => Some(b.return_type(self_id)),
            Self::DNanAvm2Item(_) => Some(<DNanAvm2Item>::return_type(self_id)),
            Self::DecLocalAvm2Item(_) => Some(<DecLocalAvm2Item>::return_type(self_id)),
            Self::DecimalValueAvm2Item(_) => Some(<DecimalValueAvm2Item>::return_type(self_id)),
            Self::DeclarationAvm2Item(b) => Some(b.return_type(self_id)),
            Self::DecrementActionItem(b) => Some(b.return_type(self_id)),
            _ => None,
        }
    }
    fn return_type_chunk_1(&self, self_id: ItemId) -> Option<ItemId> {
        match self {
            Self::DecrementAvm2Item(b) => Some(b.return_type(self_id)),
            Self::DefaultItem(_) => Some(<DefaultItem>::return_type(self_id)),
            Self::DefaultXmlNamespace(_) => Some(<DefaultXmlNamespace>::return_type(self_id)),
            Self::DefineLocalActionItem(_) => Some(<DefineLocalActionItem>::return_type(self_id)),
            Self::DeleteActionItem(_) => Some(<DeleteActionItem>::return_type(self_id)),
            Self::DeletePropertyAvm2Item(_) => Some(<DeletePropertyAvm2Item>::return_type(self_id)),
            Self::DirectValueActionItem(b) => Some(b.return_type(self_id)),
            Self::DivideActionItem(b) => Some(b.return_type(self_id)),
            Self::DivideAvm2Item(_) => Some(<DivideAvm2Item>::return_type(self_id)),
            Self::DoWhileItem(_) => Some(<DoWhileItem>::return_type(self_id)),
            Self::DocCommentItem(_) => Some(<DocCommentItem>::return_type(self_id)),
            Self::DoubleValueAvm2Item(_) => Some(<DoubleValueAvm2Item>::return_type(self_id)),
            Self::DuplicateItem(b) => Some(b.return_type(self_id)),
            Self::DuplicateSourceItem(b) => Some(b.return_type(self_id)),
            Self::EmptyCommand(_) => Some(<EmptyCommand>::return_type(self_id)),
            Self::EnumerateActionItem(_) => Some(<EnumerateActionItem>::return_type(self_id)),
            Self::EnumeratedValueActionItem(_) => {
                Some(<EnumeratedValueActionItem>::return_type(self_id))
            }
            Self::EnumerationAssignmentValueActionItem(b) => Some(b.return_type(self_id)),
            Self::EqActionItem(b) => Some(b.return_type(self_id)),
            Self::EqAvm2Item(_) => Some(<EqAvm2Item>::return_type(self_id)),
            Self::EscapeXAttrAvm2Item(_) => Some(<EscapeXAttrAvm2Item>::return_type(self_id)),
            Self::EscapeXElemAvm2Item(_) => Some(<EscapeXElemAvm2Item>::return_type(self_id)),
            Self::EvalActionItem(b) => Some(b.return_type(self_id)),
            Self::ExceptionAvm2Item(_) => Some(<ExceptionAvm2Item>::return_type(self_id)),
            Self::ExtendsActionItem(_) => Some(<ExtendsActionItem>::return_type(self_id)),
            Self::FSCommand2ActionItem(_) => Some(<FSCommand2ActionItem>::return_type(self_id)),
            Self::FSCommandActionItem(_) => Some(<FSCommandActionItem>::return_type(self_id)),
            Self::FalseItem(_) => Some(<FalseItem>::return_type(self_id)),
            Self::FilterAvm2Item(_) => Some(<FilterAvm2Item>::return_type(self_id)),
            Self::FilteredCheckAvm2Item(_) => Some(<FilteredCheckAvm2Item>::return_type(self_id)),
            Self::FindDefAvm2Item(_) => Some(<FindDefAvm2Item>::return_type(self_id)),
            Self::FindPropertyAvm2Item(_) => Some(<FindPropertyAvm2Item>::return_type(self_id)),
            Self::Float4ValueAvm2Item(_) => Some(<Float4ValueAvm2Item>::return_type(self_id)),
            Self::FloatValueAvm2Item(_) => Some(<FloatValueAvm2Item>::return_type(self_id)),
            Self::ForEachInAvm2Item(_) => Some(<ForEachInAvm2Item>::return_type(self_id)),
            Self::ForInActionItem(_) => Some(<ForInActionItem>::return_type(self_id)),
            Self::ForInAvm2Item(_) => Some(<ForInAvm2Item>::return_type(self_id)),
            Self::ForItem(_) => Some(<ForItem>::return_type(self_id)),
            Self::FullMultinameAvm2Item(_) => Some(<FullMultinameAvm2Item>::return_type(self_id)),
            Self::FunctionActionItem(_) => Some(<FunctionActionItem>::return_type(self_id)),
            Self::GeActionItem(b) => Some(b.return_type(self_id)),
            Self::GeAvm2Item(_) => Some(<GeAvm2Item>::return_type(self_id)),
            Self::GetDescendantsAvm2Item(_) => Some(<GetDescendantsAvm2Item>::return_type(self_id)),
            Self::GetLexAvm2Item(b) => Some(b.return_type(self_id)),
            Self::GetMemberActionItem(_) => Some(<GetMemberActionItem>::return_type(self_id)),
            Self::GetPropertyActionItem(_) => Some(<GetPropertyActionItem>::return_type(self_id)),
            Self::GetPropertyAvm2Item(b) => Some(b.return_type(self_id)),
            Self::GetSlotAvm2Item(b) => Some(b.return_type(self_id)),
            _ => None,
        }
    }
    fn return_type_chunk_2(&self, self_id: ItemId) -> Option<ItemId> {
        match self {
            Self::GetSuperAvm2Item(b) => Some(b.return_type(self_id)),
            Self::GetTimeActionItem(_) => Some(<GetTimeActionItem>::return_type(self_id)),
            Self::GetURL2ActionItem(b) => Some(b.return_type(self_id)),
            Self::GetURLActionItem(_) => Some(<GetURLActionItem>::return_type(self_id)),
            Self::GetVariableActionItem(_) => Some(<GetVariableActionItem>::return_type(self_id)),
            Self::GetVersionActionItem(_) => Some(<GetVersionActionItem>::return_type(self_id)),
            Self::GlobalAvm2Item(_) => Some(<GlobalAvm2Item>::return_type(self_id)),
            Self::GotoFrame2ActionItem(_) => Some(<GotoFrame2ActionItem>::return_type(self_id)),
            Self::GotoFrameActionItem(_) => Some(<GotoFrameActionItem>::return_type(self_id)),
            Self::GotoItem(_) => Some(<GotoItem>::return_type(self_id)),
            Self::GotoLabelActionItem(b) => Some(b.return_type(self_id)),
            Self::GtActionItem(b) => Some(b.return_type(self_id)),
            Self::GtAvm2Item(_) => Some(<GtAvm2Item>::return_type(self_id)),
            Self::HasNextAvm2Item(_) => Some(<HasNextAvm2Item>::return_type(self_id)),
            Self::IfFrameLoadedActionItem(_) => {
                Some(<IfFrameLoadedActionItem>::return_type(self_id))
            }
            Self::IfItem(_) => Some(<IfItem>::return_type(self_id)),
            Self::ImplementsOpActionItem(_) => Some(<ImplementsOpActionItem>::return_type(self_id)),
            Self::InActionItem(b) => Some(b.return_type(self_id)),
            Self::IncLocalAvm2Item(_) => Some(<IncLocalAvm2Item>::return_type(self_id)),
            Self::IncrementActionItem(b) => Some(b.return_type(self_id)),
            Self::IncrementAvm2Item(b) => Some(b.return_type(self_id)),
            Self::InitArrayActionItem(_) => Some(<InitArrayActionItem>::return_type(self_id)),
            Self::InitObjectActionItem(_) => Some(<InitObjectActionItem>::return_type(self_id)),
            Self::InitPropertyAvm2Item(_) => Some(<InitPropertyAvm2Item>::return_type(self_id)),
            Self::InitVectorAvm2Item(b) => Some(b.return_type(self_id)),
            Self::InstanceOfActionItem(b) => Some(b.return_type(self_id)),
            Self::InstanceOfAvm2Item(_) => Some(<InstanceOfAvm2Item>::return_type(self_id)),
            Self::IntegerValueAvm2Item(_) => Some(<IntegerValueAvm2Item>::return_type(self_id)),
            Self::IntegerValueItem(_) => Some(<IntegerValueItem>::return_type(self_id)),
            Self::InterfaceActionItem(_) => Some(<InterfaceActionItem>::return_type(self_id)),
            Self::InvalidAvm2Item(_) => Some(<InvalidAvm2Item>::return_type(self_id)),
            Self::IrOnlyItem(_) => Some(<IrOnlyItem>::return_type(self_id)),
            Self::IsTypeAvm2Item(_) => Some(<IsTypeAvm2Item>::return_type(self_id)),
            Self::LShiftActionItem(b) => Some(b.return_type(self_id)),
            Self::LShiftAvm2Item(_) => Some(<LShiftAvm2Item>::return_type(self_id)),
            Self::LabelItem(_) => Some(<LabelItem>::return_type(self_id)),
            Self::LeActionItem(b) => Some(b.return_type(self_id)),
            Self::LeAvm2Item(_) => Some(<LeAvm2Item>::return_type(self_id)),
            Self::LoadMovieActionItem(b) => Some(b.return_type(self_id)),
            Self::LoadMovieNumActionItem(b) => Some(b.return_type(self_id)),
            Self::LoadVariablesActionItem(b) => Some(b.return_type(self_id)),
            Self::LoadVariablesNumActionItem(b) => Some(b.return_type(self_id)),
            Self::LocalRegAvm2Item(b) => Some(b.return_type(self_id)),
            Self::LtActionItem(b) => Some(b.return_type(self_id)),
            Self::LtAvm2Item(_) => Some(<LtAvm2Item>::return_type(self_id)),
            Self::MBAsciiToCharActionItem(b) => Some(b.return_type(self_id)),
            Self::MBCharToAsciiActionItem(b) => Some(b.return_type(self_id)),
            Self::MBStringExtractActionItem(b) => Some(b.return_type(self_id)),
            _ => None,
        }
    }
    fn return_type_chunk_3(&self, self_id: ItemId) -> Option<ItemId> {
        match self {
            Self::MBStringLengthActionItem(_) => {
                Some(<MBStringLengthActionItem>::return_type(self_id))
            }
            Self::MarkItem(_) => Some(<MarkItem>::return_type(self_id)),
            Self::ModelInAvm2Item(_) => Some(<ModelInAvm2Item>::return_type(self_id)),
            Self::ModuloActionItem(b) => Some(b.return_type(self_id)),
            Self::ModuloAvm2Item(_) => Some(<ModuloAvm2Item>::return_type(self_id)),
            Self::MultiplyActionItem(b) => Some(b.return_type(self_id)),
            Self::MultiplyAvm2Item(_) => Some(<MultiplyAvm2Item>::return_type(self_id)),
            Self::NameSpaceAvm2Item(_) => Some(<NameSpaceAvm2Item>::return_type(self_id)),
            Self::NameValuePair(_) => Some(<NameValuePair>::return_type(self_id)),
            Self::NanAvm2Item(_) => Some(<NanAvm2Item>::return_type(self_id)),
            Self::NegAvm2Item(_) => Some(<NegAvm2Item>::return_type(self_id)),
            Self::NeqActionItem(b) => Some(b.return_type(self_id)),
            Self::NeqAvm2Item(_) => Some(<NeqAvm2Item>::return_type(self_id)),
            Self::NewActivationAvm2Item(_) => Some(<NewActivationAvm2Item>::return_type(self_id)),
            Self::NewArrayAvm2Item(_) => Some(<NewArrayAvm2Item>::return_type(self_id)),
            Self::NewFunctionAvm2Item(_) => Some(<NewFunctionAvm2Item>::return_type(self_id)),
            Self::NewMethodActionItem(_) => Some(<NewMethodActionItem>::return_type(self_id)),
            Self::NewObjectActionItem(_) => Some(<NewObjectActionItem>::return_type(self_id)),
            Self::NewObjectAvm2Item(_) => Some(<NewObjectAvm2Item>::return_type(self_id)),
            Self::NextFrameActionItem(b) => Some(b.return_type(self_id)),
            Self::NextNameAvm2Item(_) => Some(<NextNameAvm2Item>::return_type(self_id)),
            Self::NextValueAvm2Item(_) => Some(<NextValueAvm2Item>::return_type(self_id)),
            Self::NotCompileTimeItem(_) => Some(<NotCompileTimeItem>::return_type(self_id)),
            Self::NotItem(_) => Some(<NotItem>::return_type(self_id)),
            Self::NullAvm2Item(_) => Some(<NullAvm2Item>::return_type(self_id)),
            Self::NullCoalesceAvm2Item(b) => Some(b.return_type(self_id)),
            Self::OperationsInAvm2Item(_) => Some(<OperationsInAvm2Item>::return_type(self_id)),
            Self::OrActionItem(b) => Some(b.return_type(self_id)),
            Self::OrItem(b) => Some(b.return_type(self_id)),
            Self::ParenthesisItem(b) => Some(b.return_type(self_id)),
            Self::PlayActionItem(b) => Some(b.return_type(self_id)),
            Self::PopActionItem(_) => Some(<PopActionItem>::return_type(self_id)),
            Self::PopItem(b) => Some(b.return_type(self_id)),
            Self::PostDecrementActionItem(b) => Some(b.return_type(self_id)),
            Self::PostDecrementAvm2Item(b) => Some(b.return_type(self_id)),
            Self::PostIncrementActionItem(b) => Some(b.return_type(self_id)),
            Self::PostIncrementAvm2Item(b) => Some(b.return_type(self_id)),
            Self::PreDecrementActionItem(b) => Some(b.return_type(self_id)),
            Self::PreDecrementAvm2Item(b) => Some(b.return_type(self_id)),
            Self::PreIncrementActionItem(b) => Some(b.return_type(self_id)),
            Self::PreIncrementAvm2Item(b) => Some(b.return_type(self_id)),
            Self::PrevFrameActionItem(b) => Some(b.return_type(self_id)),
            Self::PrintActionItem(b) => Some(b.return_type(self_id)),
            Self::PrintAsBitmapActionItem(b) => Some(b.return_type(self_id)),
            Self::PrintAsBitmapNumActionItem(b) => Some(b.return_type(self_id)),
            Self::PrintNumActionItem(b) => Some(b.return_type(self_id)),
            Self::PushItem(_) => Some(<PushItem>::return_type(self_id)),
            Self::RShiftActionItem(b) => Some(b.return_type(self_id)),
            _ => None,
        }
    }
    fn return_type_chunk_4(&self, self_id: ItemId) -> Option<ItemId> {
        match self {
            Self::RShiftAvm2Item(_) => Some(<RShiftAvm2Item>::return_type(self_id)),
            Self::RandomNumberActionItem(_) => Some(<RandomNumberActionItem>::return_type(self_id)),
            Self::RegExpAvm2Item(_) => Some(<RegExpAvm2Item>::return_type(self_id)),
            Self::RemoveSpriteActionItem(b) => Some(b.return_type(self_id)),
            Self::ReturnActionItem(_) => Some(<ReturnActionItem>::return_type(self_id)),
            Self::ReturnValueAvm2Item(_) => Some(<ReturnValueAvm2Item>::return_type(self_id)),
            Self::ReturnVoidAvm2Item(_) => Some(<ReturnVoidAvm2Item>::return_type(self_id)),
            Self::ScriptEndItem(_) => Some(<ScriptEndItem>::return_type(self_id)),
            Self::SetLocalAvm2Item(b) => Some(b.return_type(self_id)),
            Self::SetMemberActionItem(_) => Some(<SetMemberActionItem>::return_type(self_id)),
            Self::SetPropertyActionItem(_) => Some(<SetPropertyActionItem>::return_type(self_id)),
            Self::SetPropertyAvm2Item(b) => Some(b.return_type(self_id)),
            Self::SetSlotAvm2Item(b) => Some(b.return_type(self_id)),
            Self::SetSuperAvm2Item(b) => Some(b.return_type(self_id)),
            Self::SetTarget2ActionItem(b) => Some(b.return_type(self_id)),
            Self::SetTargetActionItem(b) => Some(b.return_type(self_id)),
            Self::SetTemporaryItem(b) => Some(b.return_type(self_id)),
            Self::SetVariableActionItem(_) => Some(<SetVariableActionItem>::return_type(self_id)),
            Self::SharedItem(b) => Some(b.return_type(self_id)),
            Self::StartDragActionItem(_) => Some(<StartDragActionItem>::return_type(self_id)),
            Self::StopActionItem(b) => Some(b.return_type(self_id)),
            Self::StopAllSoundsActionItem(b) => Some(b.return_type(self_id)),
            Self::StopDragActionItem(b) => Some(b.return_type(self_id)),
            Self::StoreNewActivationAvm2Item(_) => {
                Some(<StoreNewActivationAvm2Item>::return_type(self_id))
            }
            Self::StoreRegisterActionItem(_) => {
                Some(<StoreRegisterActionItem>::return_type(self_id))
            }
            Self::StrictEqActionItem(b) => Some(b.return_type(self_id)),
            Self::StrictEqAvm2Item(_) => Some(<StrictEqAvm2Item>::return_type(self_id)),
            Self::StrictModeActionItem(_) => Some(<StrictModeActionItem>::return_type(self_id)),
            Self::StrictNeqActionItem(b) => Some(b.return_type(self_id)),
            Self::StrictNeqAvm2Item(_) => Some(<StrictNeqAvm2Item>::return_type(self_id)),
            Self::StringAddActionItem(_) => Some(<StringAddActionItem>::return_type(self_id)),
            Self::StringAvm2Item(_) => Some(<StringAvm2Item>::return_type(self_id)),
            Self::StringEqActionItem(b) => Some(b.return_type(self_id)),
            Self::StringExtractActionItem(b) => Some(b.return_type(self_id)),
            Self::StringGeActionItem(b) => Some(b.return_type(self_id)),
            Self::StringGtActionItem(b) => Some(b.return_type(self_id)),
            Self::StringLeActionItem(b) => Some(b.return_type(self_id)),
            Self::StringLengthActionItem(b) => Some(b.return_type(self_id)),
            Self::StringLtActionItem(b) => Some(b.return_type(self_id)),
            Self::StringNeActionItem(b) => Some(b.return_type(self_id)),
            Self::SubtractActionItem(_) => Some(<SubtractActionItem>::return_type(self_id)),
            Self::SubtractAvm2Item(_) => Some(<SubtractAvm2Item>::return_type(self_id)),
            Self::SwapItem(_) => Some(<SwapItem>::return_type(self_id)),
            Self::SwitchItem(_) => Some(<SwitchItem>::return_type(self_id)),
            Self::TargetPathActionItem(b) => Some(b.return_type(self_id)),
            Self::TellTargetActionItem(_) => Some(<TellTargetActionItem>::return_type(self_id)),
            Self::TemporaryItem(b) => Some(b.return_type(self_id)),
            Self::TemporaryRegister(_) => Some(<TemporaryRegister>::return_type(self_id)),
            _ => None,
        }
    }
    fn return_type_chunk_5(&self, self_id: ItemId) -> Option<ItemId> {
        match self {
            Self::TemporaryRegisterMark(_) => Some(<TemporaryRegisterMark>::return_type(self_id)),
            Self::TernarOpItem(b) => Some(b.return_type(self_id)),
            Self::ThisAvm2Item(b) => Some(b.return_type(self_id)),
            Self::ThrowActionItem(_) => Some(<ThrowActionItem>::return_type(self_id)),
            Self::ThrowAvm2Item(_) => Some(<ThrowAvm2Item>::return_type(self_id)),
            Self::ToBooleanActionItem(_) => Some(<ToBooleanActionItem>::return_type(self_id)),
            Self::ToIntegerActionItem(b) => Some(b.return_type(self_id)),
            Self::ToNumberActionItem(b) => Some(b.return_type(self_id)),
            Self::ToStringActionItem(b) => Some(b.return_type(self_id)),
            Self::ToggleHighQualityActionItem(b) => Some(b.return_type(self_id)),
            Self::TraceActionItem(b) => Some(b.return_type(self_id)),
            Self::TrueItem(_) => Some(<TrueItem>::return_type(self_id)),
            Self::TryActionItem(_) => Some(<TryActionItem>::return_type(self_id)),
            Self::TryAvm2Item(_) => Some(<TryAvm2Item>::return_type(self_id)),
            Self::TypeFunctionItem(_) => Some(<TypeFunctionItem>::return_type(self_id)),
            Self::TypeItem(_) => Some(<TypeItem>::return_type(self_id)),
            Self::TypeOfActionItem(_) => Some(<TypeOfActionItem>::return_type(self_id)),
            Self::TypeOfAvm2Item(_) => Some(<TypeOfAvm2Item>::return_type(self_id)),
            Self::URShiftActionItem(b) => Some(b.return_type(self_id)),
            Self::URShiftAvm2Item(_) => Some(<URShiftAvm2Item>::return_type(self_id)),
            Self::UnLoadMovieActionItem(b) => Some(b.return_type(self_id)),
            Self::UnLoadMovieNumActionItem(b) => Some(b.return_type(self_id)),
            Self::UnPlusAvm2Item(_) => Some(<UnPlusAvm2Item>::return_type(self_id)),
            Self::UnaryOpItemBase(_) => Some(<UnaryOpItemBase>::return_type(self_id)),
            Self::UnboundedTypeItem(_) => Some(<UnboundedTypeItem>::return_type(self_id)),
            Self::UndefinedAvm2Item(_) => Some(<UndefinedAvm2Item>::return_type(self_id)),
            Self::UniversalLoopItem(b) => Some(b.return_type(self_id)),
            Self::UnparsedAvm2Item(_) => Some(<UnparsedAvm2Item>::return_type(self_id)),
            Self::UnresolvedConstantActionItem(_) => {
                Some(<UnresolvedConstantActionItem>::return_type(self_id))
            }
            Self::UnsupportedActionItem(_) => Some(<UnsupportedActionItem>::return_type(self_id)),
            Self::VariableActionItem(_) => Some(<VariableActionItem>::return_type(self_id)),
            Self::WhileItem(_) => Some(<WhileItem>::return_type(self_id)),
            Self::WithActionItem(_) => Some(<WithActionItem>::return_type(self_id)),
            Self::WithAvm2Item(_) => Some(<WithAvm2Item>::return_type(self_id)),
            Self::WithEndAvm2Item(_) => Some(<WithEndAvm2Item>::return_type(self_id)),
            Self::WithObjectAvm2Item(_) => Some(<WithObjectAvm2Item>::return_type(self_id)),
            Self::XmlAvm2Item(_) => Some(<XmlAvm2Item>::return_type(self_id)),
            _ => None,
        }
    }
}
