// SPDX-License-Identifier: LGPL-3.0-or-later
//! `GraphItem` dispatch (generated arms; see `mod.rs`).

use super::GraphItem;
use crate::flash::abc::avm2::model::alchemy_load_avm2_item::AlchemyLoadAvm2Item;
use crate::flash::abc::avm2::model::alchemy_sign_extend_avm2_item::AlchemySignExtendAvm2Item;
use crate::flash::abc::avm2::model::alchemy_store_avm2_item::AlchemyStoreAvm2Item;
use crate::flash::abc::avm2::model::apply_type_avm2_item::ApplyTypeAvm2Item;
use crate::flash::abc::avm2::model::boolean_avm2_item::BooleanAvm2Item;
use crate::flash::abc::avm2::model::call_avm2_item::CallAvm2Item;
use crate::flash::abc::avm2::model::call_method_avm2_item::CallMethodAvm2Item;
use crate::flash::abc::avm2::model::call_property_avm2_item::CallPropertyAvm2Item;
use crate::flash::abc::avm2::model::call_static_avm2_item::CallStaticAvm2Item;
use crate::flash::abc::avm2::model::call_super_avm2_item::CallSuperAvm2Item;
use crate::flash::abc::avm2::model::class_avm2_item::ClassAvm2Item;
use crate::flash::abc::avm2::model::clauses::declaration_avm2_item::DeclarationAvm2Item;
use crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item;
use crate::flash::abc::avm2::model::clauses::filter_avm2_item::FilterAvm2Item;
use crate::flash::abc::avm2::model::clauses::for_each_in_avm2_item::ForEachInAvm2Item;
use crate::flash::abc::avm2::model::clauses::for_in_avm2_item::ForInAvm2Item;
use crate::flash::abc::avm2::model::clauses::try_avm2_item::TryAvm2Item;
use crate::flash::abc::avm2::model::coerce_avm2_item::CoerceAvm2Item;
use crate::flash::abc::avm2::model::construct_avm2_item::ConstructAvm2Item;
use crate::flash::abc::avm2::model::construct_prop_avm2_item::ConstructPropAvm2Item;
use crate::flash::abc::avm2::model::construct_super_avm2_item::ConstructSuperAvm2Item;
use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
use crate::flash::abc::avm2::model::d_nan_avm2_item::DNanAvm2Item;
use crate::flash::abc::avm2::model::dec_local_avm2_item::DecLocalAvm2Item;
use crate::flash::abc::avm2::model::decimal_value_avm2_item::DecimalValueAvm2Item;
use crate::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;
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
use crate::flash::abc::avm2::model::get_lex_avm2_item::GetLexAvm2Item;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::get_slot_avm2_item::GetSlotAvm2Item;
use crate::flash::abc::avm2::model::get_super_avm2_item::GetSuperAvm2Item;
use crate::flash::abc::avm2::model::global_avm2_item::GlobalAvm2Item;
use crate::flash::abc::avm2::model::has_next_avm2_item::HasNextAvm2Item;
use crate::flash::abc::avm2::model::in_avm2_item::InAvm2Item as ModelInAvm2Item;
use crate::flash::abc::avm2::model::inc_local_avm2_item::IncLocalAvm2Item;
use crate::flash::abc::avm2::model::increment_avm2_item::IncrementAvm2Item;
use crate::flash::abc::avm2::model::init_property_avm2_item::InitPropertyAvm2Item;
use crate::flash::abc::avm2::model::init_vector_avm2_item::InitVectorAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::invalid_avm2_item::InvalidAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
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
use crate::flash::abc::avm2::model::null_coalesce_avm2_item::NullCoalesceAvm2Item;
use crate::flash::abc::avm2::model::operations::add_avm2_item::AddAvm2Item;
use crate::flash::abc::avm2::model::operations::as_type_avm2_item::AsTypeAvm2Item;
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
use crate::flash::abc::avm2::model::operations::pre_decrement_avm2_item::PreDecrementAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_increment_avm2_item::PreIncrementAvm2Item;
use crate::flash::abc::avm2::model::operations::rshift_avm2_item::RShiftAvm2Item;
use crate::flash::abc::avm2::model::operations::strict_eq_avm2_item::StrictEqAvm2Item;
use crate::flash::abc::avm2::model::operations::strict_neq_avm2_item::StrictNeqAvm2Item;
use crate::flash::abc::avm2::model::operations::subtract_avm2_item::SubtractAvm2Item;
use crate::flash::abc::avm2::model::operations::type_of_avm2_item::TypeOfAvm2Item;
use crate::flash::abc::avm2::model::operations::un_plus_avm2_item::UnPlusAvm2Item;
use crate::flash::abc::avm2::model::operations::urshift_avm2_item::URShiftAvm2Item;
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
use crate::flash::abc::avm2::model::this_avm2_item::ThisAvm2Item;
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
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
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
use crate::flash::action::model::temporary_register_mark::TemporaryRegisterMark;
use crate::flash::action::model::timer_items::GetTimeActionItem;
use crate::flash::action::model::timer_items::GetVersionActionItem;
use crate::flash::action::model::type_of_action_item::MBStringLengthActionItem;
use crate::flash::action::model::type_of_action_item::TypeOfActionItem;
use crate::flash::action::model::unresolved_constant_action_item::UnresolvedConstantActionItem;
use crate::flash::action::model::unsupported_action_item::UnsupportedActionItem;
use crate::graph::mark_item::MarkItem;
use crate::graph::model::any_item::AnyItem;
use crate::graph::model::binary_op_item::BinaryOpItemBase;
use crate::graph::model::block_item::BlockItem;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::comma_expression_item::CommaExpressionItem;
use crate::graph::model::comment_item::CommentItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::default_item::DefaultItem;
use crate::graph::model::doc_comment_item::DocCommentItem;
use crate::graph::model::dowhile_item::DoWhileItem;
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
use crate::graph::model::empty_command::EmptyCommand;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::for_item::ForItem;
use crate::graph::model::goto_item::GotoItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::integer_value_item::IntegerValueItem;
use crate::graph::model::ir_only_item::IrOnlyItem;
use crate::graph::model::label_item::LabelItem;
use crate::graph::model::not_item::NotItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::script_end_item::ScriptEndItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::model::swap_item::SwapItem;
use crate::graph::model::switch_item::SwitchItem;
use crate::graph::model::temporary_item::TemporaryItem;
use crate::graph::model::ternar_op_item::TernarOpItem;
use crate::graph::model::true_item::TrueItem;
use crate::graph::model::unary_op_item::UnaryOpItemBase;
use crate::graph::model::unbounded_type_item::UnboundedTypeItem;
use crate::graph::model::universal_loop_item::UniversalLoopItem;
use crate::graph::model::while_item::WhileItem;
use crate::graph::type_function_item::TypeFunctionItem;
use crate::graph::type_item::TypeItem;

impl GraphItem {
    /// Java `has_return_value` dispatch.
    #[must_use]
    pub fn has_return_value(&self) -> bool {
        if let Some(r) = Self::has_return_value_chunk_0(self) {
            return r;
        }
        if let Some(r) = Self::has_return_value_chunk_1(self) {
            return r;
        }
        if let Some(r) = Self::has_return_value_chunk_2(self) {
            return r;
        }
        if let Some(r) = Self::has_return_value_chunk_3(self) {
            return r;
        }
        if let Some(r) = Self::has_return_value_chunk_4(self) {
            return r;
        }
        if let Some(r) = Self::has_return_value_chunk_5(self) {
            return r;
        }
        unreachable!("all variants dispatch")
    }
    fn has_return_value_chunk_0(&self) -> Option<bool> {
        match self {
            Self::AddActionItem(_) => Some(<AddActionItem>::has_return_value()),
            Self::AddAvm2Item(_) => Some(<AddAvm2Item>::has_return_value()),
            Self::AlchemyLoadAvm2Item(_) => Some(<AlchemyLoadAvm2Item>::has_return_value()),
            Self::AlchemySignExtendAvm2Item(_) => {
                Some(<AlchemySignExtendAvm2Item>::has_return_value())
            }
            Self::AlchemyStoreAvm2Item(_) => Some(<AlchemyStoreAvm2Item>::has_return_value()),
            Self::AndActionItem(b) => Some(b.has_return_value()),
            Self::AndItem(b) => Some(b.has_return_value()),
            Self::AnyItem(_) => Some(<AnyItem>::has_return_value()),
            Self::ApplyTypeAvm2Item(_) => Some(<ApplyTypeAvm2Item>::has_return_value()),
            Self::AsTypeAvm2Item(_) => Some(<AsTypeAvm2Item>::has_return_value()),
            Self::AsciiToCharActionItem(b) => Some(b.has_return_value()),
            Self::BinaryOpItemBase(_) => Some(<BinaryOpItemBase>::has_return_value()),
            Self::BitAndActionItem(b) => Some(b.has_return_value()),
            Self::BitAndAvm2Item(_) => Some(<BitAndAvm2Item>::has_return_value()),
            Self::BitNotAvm2Item(_) => Some(<BitNotAvm2Item>::has_return_value()),
            Self::BitOrActionItem(b) => Some(b.has_return_value()),
            Self::BitOrAvm2Item(_) => Some(<BitOrAvm2Item>::has_return_value()),
            Self::BitXorActionItem(_) => Some(<BitXorActionItem>::has_return_value()),
            Self::BitXorAvm2Item(_) => Some(<BitXorAvm2Item>::has_return_value()),
            Self::BlockItem(_) => Some(<BlockItem>::has_return_value()),
            Self::BooleanAvm2Item(_) => Some(<BooleanAvm2Item>::has_return_value()),
            Self::BreakItem(_) => Some(<BreakItem>::has_return_value()),
            Self::CallActionItem(b) => Some(b.has_return_value()),
            Self::CallAvm2Item(_) => Some(<CallAvm2Item>::has_return_value()),
            Self::CallFunctionActionItem(_) => Some(<CallFunctionActionItem>::has_return_value()),
            Self::CallMethodActionItem(_) => Some(<CallMethodActionItem>::has_return_value()),
            Self::CallMethodAvm2Item(_) => Some(<CallMethodAvm2Item>::has_return_value()),
            Self::CallPropertyAvm2Item(_) => Some(<CallPropertyAvm2Item>::has_return_value()),
            Self::CallStaticAvm2Item(_) => Some(<CallStaticAvm2Item>::has_return_value()),
            Self::CallSuperAvm2Item(_) => Some(<CallSuperAvm2Item>::has_return_value()),
            Self::CastOpActionItem(_) => Some(<CastOpActionItem>::has_return_value()),
            Self::CharToAsciiActionItem(b) => Some(b.has_return_value()),
            Self::ClassActionItem(_) => Some(<ClassActionItem>::has_return_value()),
            Self::ClassAvm2Item(_) => Some(<ClassAvm2Item>::has_return_value()),
            Self::CloneSpriteActionItem(_) => Some(<CloneSpriteActionItem>::has_return_value()),
            Self::CoerceAvm2Item(_) => Some(<CoerceAvm2Item>::has_return_value()),
            Self::CommaExpressionItem(_) => Some(<CommaExpressionItem>::has_return_value()),
            Self::CommentItem(_) => Some(<CommentItem>::has_return_value()),
            Self::ConstructAvm2Item(_) => Some(<ConstructAvm2Item>::has_return_value()),
            Self::ConstructPropAvm2Item(_) => Some(<ConstructPropAvm2Item>::has_return_value()),
            Self::ConstructSuperAvm2Item(_) => Some(<ConstructSuperAvm2Item>::has_return_value()),
            Self::ContinueItem(_) => Some(<ContinueItem>::has_return_value()),
            Self::ConvertAvm2Item(_) => Some(<ConvertAvm2Item>::has_return_value()),
            Self::DNanAvm2Item(_) => Some(<DNanAvm2Item>::has_return_value()),
            Self::DecLocalAvm2Item(_) => Some(<DecLocalAvm2Item>::has_return_value()),
            Self::DecimalValueAvm2Item(_) => Some(<DecimalValueAvm2Item>::has_return_value()),
            Self::DeclarationAvm2Item(_) => Some(<DeclarationAvm2Item>::has_return_value()),
            Self::DecrementActionItem(b) => Some(b.has_return_value()),
            _ => None,
        }
    }
    fn has_return_value_chunk_1(&self) -> Option<bool> {
        match self {
            Self::DecrementAvm2Item(_) => Some(<DecrementAvm2Item>::has_return_value()),
            Self::DefaultItem(_) => Some(<DefaultItem>::has_return_value()),
            Self::DefaultXmlNamespace(_) => Some(<DefaultXmlNamespace>::has_return_value()),
            Self::DefineLocalActionItem(_) => Some(<DefineLocalActionItem>::has_return_value()),
            Self::DeleteActionItem(_) => Some(<DeleteActionItem>::has_return_value()),
            Self::DeletePropertyAvm2Item(_) => Some(<DeletePropertyAvm2Item>::has_return_value()),
            Self::DirectValueActionItem(_) => Some(<DirectValueActionItem>::has_return_value()),
            Self::DivideActionItem(b) => Some(b.has_return_value()),
            Self::DivideAvm2Item(_) => Some(<DivideAvm2Item>::has_return_value()),
            Self::DoWhileItem(_) => Some(<DoWhileItem>::has_return_value()),
            Self::DocCommentItem(_) => Some(<DocCommentItem>::has_return_value()),
            Self::DoubleValueAvm2Item(_) => Some(<DoubleValueAvm2Item>::has_return_value()),
            Self::DuplicateItem(_) => Some(<DuplicateItem>::has_return_value()),
            Self::DuplicateSourceItem(_) => Some(<DuplicateSourceItem>::has_return_value()),
            Self::EmptyCommand(_) => Some(<EmptyCommand>::has_return_value()),
            Self::EnumerateActionItem(_) => Some(<EnumerateActionItem>::has_return_value()),
            Self::EnumeratedValueActionItem(_) => {
                Some(<EnumeratedValueActionItem>::has_return_value())
            }
            Self::EnumerationAssignmentValueActionItem(b) => Some(b.has_return_value()),
            Self::EqActionItem(b) => Some(b.has_return_value()),
            Self::EqAvm2Item(_) => Some(<EqAvm2Item>::has_return_value()),
            Self::EscapeXAttrAvm2Item(_) => Some(<EscapeXAttrAvm2Item>::has_return_value()),
            Self::EscapeXElemAvm2Item(_) => Some(<EscapeXElemAvm2Item>::has_return_value()),
            Self::EvalActionItem(b) => Some(b.has_return_value()),
            Self::ExceptionAvm2Item(_) => Some(<ExceptionAvm2Item>::has_return_value()),
            Self::ExtendsActionItem(_) => Some(<ExtendsActionItem>::has_return_value()),
            Self::FSCommand2ActionItem(_) => Some(<FSCommand2ActionItem>::has_return_value()),
            Self::FSCommandActionItem(_) => Some(<FSCommandActionItem>::has_return_value()),
            Self::FalseItem(_) => Some(<FalseItem>::has_return_value()),
            Self::FilterAvm2Item(_) => Some(<FilterAvm2Item>::has_return_value()),
            Self::FilteredCheckAvm2Item(_) => Some(<FilteredCheckAvm2Item>::has_return_value()),
            Self::FindDefAvm2Item(_) => Some(<FindDefAvm2Item>::has_return_value()),
            Self::FindPropertyAvm2Item(_) => Some(<FindPropertyAvm2Item>::has_return_value()),
            Self::Float4ValueAvm2Item(_) => Some(<Float4ValueAvm2Item>::has_return_value()),
            Self::FloatValueAvm2Item(_) => Some(<FloatValueAvm2Item>::has_return_value()),
            Self::ForEachInAvm2Item(_) => Some(<ForEachInAvm2Item>::has_return_value()),
            Self::ForInActionItem(_) => Some(<ForInActionItem>::has_return_value()),
            Self::ForInAvm2Item(_) => Some(<ForInAvm2Item>::has_return_value()),
            Self::ForItem(_) => Some(<ForItem>::has_return_value()),
            Self::FullMultinameAvm2Item(_) => Some(<FullMultinameAvm2Item>::has_return_value()),
            Self::FunctionActionItem(_) => Some(<FunctionActionItem>::has_return_value()),
            Self::GeActionItem(b) => Some(b.has_return_value()),
            Self::GeAvm2Item(_) => Some(<GeAvm2Item>::has_return_value()),
            Self::GetDescendantsAvm2Item(_) => Some(<GetDescendantsAvm2Item>::has_return_value()),
            Self::GetLexAvm2Item(_) => Some(<GetLexAvm2Item>::has_return_value()),
            Self::GetMemberActionItem(_) => Some(<GetMemberActionItem>::has_return_value()),
            Self::GetPropertyActionItem(_) => Some(<GetPropertyActionItem>::has_return_value()),
            Self::GetPropertyAvm2Item(_) => Some(<GetPropertyAvm2Item>::has_return_value()),
            Self::GetSlotAvm2Item(_) => Some(<GetSlotAvm2Item>::has_return_value()),
            _ => None,
        }
    }
    fn has_return_value_chunk_2(&self) -> Option<bool> {
        match self {
            Self::GetSuperAvm2Item(_) => Some(<GetSuperAvm2Item>::has_return_value()),
            Self::GetTimeActionItem(_) => Some(<GetTimeActionItem>::has_return_value()),
            Self::GetURL2ActionItem(b) => Some(b.has_return_value()),
            Self::GetURLActionItem(_) => Some(<GetURLActionItem>::has_return_value()),
            Self::GetVariableActionItem(_) => Some(<GetVariableActionItem>::has_return_value()),
            Self::GetVersionActionItem(_) => Some(<GetVersionActionItem>::has_return_value()),
            Self::GlobalAvm2Item(_) => Some(<GlobalAvm2Item>::has_return_value()),
            Self::GotoFrame2ActionItem(_) => Some(<GotoFrame2ActionItem>::has_return_value()),
            Self::GotoFrameActionItem(_) => Some(<GotoFrameActionItem>::has_return_value()),
            Self::GotoItem(_) => Some(<GotoItem>::has_return_value()),
            Self::GotoLabelActionItem(b) => Some(b.has_return_value()),
            Self::GtActionItem(b) => Some(b.has_return_value()),
            Self::GtAvm2Item(_) => Some(<GtAvm2Item>::has_return_value()),
            Self::HasNextAvm2Item(_) => Some(<HasNextAvm2Item>::has_return_value()),
            Self::IfFrameLoadedActionItem(_) => Some(<IfFrameLoadedActionItem>::has_return_value()),
            Self::IfItem(_) => Some(<IfItem>::has_return_value()),
            Self::ImplementsOpActionItem(_) => Some(<ImplementsOpActionItem>::has_return_value()),
            Self::InActionItem(b) => Some(b.has_return_value()),
            Self::IncLocalAvm2Item(_) => Some(<IncLocalAvm2Item>::has_return_value()),
            Self::IncrementActionItem(b) => Some(b.has_return_value()),
            Self::IncrementAvm2Item(_) => Some(<IncrementAvm2Item>::has_return_value()),
            Self::InitArrayActionItem(_) => Some(<InitArrayActionItem>::has_return_value()),
            Self::InitObjectActionItem(_) => Some(<InitObjectActionItem>::has_return_value()),
            Self::InitPropertyAvm2Item(_) => Some(<InitPropertyAvm2Item>::has_return_value()),
            Self::InitVectorAvm2Item(_) => Some(<InitVectorAvm2Item>::has_return_value()),
            Self::InstanceOfActionItem(b) => Some(b.has_return_value()),
            Self::InstanceOfAvm2Item(_) => Some(<InstanceOfAvm2Item>::has_return_value()),
            Self::IntegerValueAvm2Item(_) => Some(<IntegerValueAvm2Item>::has_return_value()),
            Self::IntegerValueItem(_) => Some(<IntegerValueItem>::has_return_value()),
            Self::InterfaceActionItem(_) => Some(<InterfaceActionItem>::has_return_value()),
            Self::InvalidAvm2Item(_) => Some(<InvalidAvm2Item>::has_return_value()),
            Self::IrOnlyItem(_) => Some(<IrOnlyItem>::has_return_value()),
            Self::IsTypeAvm2Item(_) => Some(<IsTypeAvm2Item>::has_return_value()),
            Self::LShiftActionItem(b) => Some(b.has_return_value()),
            Self::LShiftAvm2Item(_) => Some(<LShiftAvm2Item>::has_return_value()),
            Self::LabelItem(_) => Some(<LabelItem>::has_return_value()),
            Self::LeActionItem(b) => Some(b.has_return_value()),
            Self::LeAvm2Item(_) => Some(<LeAvm2Item>::has_return_value()),
            Self::LoadMovieActionItem(b) => Some(b.has_return_value()),
            Self::LoadMovieNumActionItem(b) => Some(b.has_return_value()),
            Self::LoadVariablesActionItem(b) => Some(b.has_return_value()),
            Self::LoadVariablesNumActionItem(b) => Some(b.has_return_value()),
            Self::LocalRegAvm2Item(_) => Some(<LocalRegAvm2Item>::has_return_value()),
            Self::LtActionItem(b) => Some(b.has_return_value()),
            Self::LtAvm2Item(_) => Some(<LtAvm2Item>::has_return_value()),
            Self::MBAsciiToCharActionItem(b) => Some(b.has_return_value()),
            Self::MBCharToAsciiActionItem(b) => Some(b.has_return_value()),
            Self::MBStringExtractActionItem(b) => Some(b.has_return_value()),
            _ => None,
        }
    }
    fn has_return_value_chunk_3(&self) -> Option<bool> {
        match self {
            Self::MBStringLengthActionItem(_) => {
                Some(<MBStringLengthActionItem>::has_return_value())
            }
            Self::MarkItem(_) => Some(<MarkItem>::has_return_value()),
            Self::ModelInAvm2Item(_) => Some(<ModelInAvm2Item>::has_return_value()),
            Self::ModuloActionItem(b) => Some(b.has_return_value()),
            Self::ModuloAvm2Item(_) => Some(<ModuloAvm2Item>::has_return_value()),
            Self::MultiplyActionItem(b) => Some(b.has_return_value()),
            Self::MultiplyAvm2Item(_) => Some(<MultiplyAvm2Item>::has_return_value()),
            Self::NameSpaceAvm2Item(_) => Some(<NameSpaceAvm2Item>::has_return_value()),
            Self::NameValuePair(_) => Some(<NameValuePair>::has_return_value()),
            Self::NanAvm2Item(_) => Some(<NanAvm2Item>::has_return_value()),
            Self::NegAvm2Item(_) => Some(<NegAvm2Item>::has_return_value()),
            Self::NeqActionItem(b) => Some(b.has_return_value()),
            Self::NeqAvm2Item(_) => Some(<NeqAvm2Item>::has_return_value()),
            Self::NewActivationAvm2Item(_) => Some(<NewActivationAvm2Item>::has_return_value()),
            Self::NewArrayAvm2Item(_) => Some(<NewArrayAvm2Item>::has_return_value()),
            Self::NewFunctionAvm2Item(_) => Some(<NewFunctionAvm2Item>::has_return_value()),
            Self::NewMethodActionItem(_) => Some(<NewMethodActionItem>::has_return_value()),
            Self::NewObjectActionItem(_) => Some(<NewObjectActionItem>::has_return_value()),
            Self::NewObjectAvm2Item(_) => Some(<NewObjectAvm2Item>::has_return_value()),
            Self::NextFrameActionItem(b) => Some(b.has_return_value()),
            Self::NextNameAvm2Item(_) => Some(<NextNameAvm2Item>::has_return_value()),
            Self::NextValueAvm2Item(_) => Some(<NextValueAvm2Item>::has_return_value()),
            Self::NotCompileTimeItem(b) => Some(b.has_return_value()),
            Self::NotItem(_) => Some(<NotItem>::has_return_value()),
            Self::NullAvm2Item(_) => Some(<NullAvm2Item>::has_return_value()),
            Self::NullCoalesceAvm2Item(_) => Some(<NullCoalesceAvm2Item>::has_return_value()),
            Self::OperationsInAvm2Item(_) => Some(<OperationsInAvm2Item>::has_return_value()),
            Self::OrActionItem(b) => Some(b.has_return_value()),
            Self::OrItem(b) => Some(b.has_return_value()),
            Self::ParenthesisItem(b) => Some(b.has_return_value()),
            Self::PlayActionItem(b) => Some(b.has_return_value()),
            Self::PopActionItem(_) => Some(<PopActionItem>::has_return_value()),
            Self::PopItem(_) => Some(<PopItem>::has_return_value()),
            Self::PostDecrementActionItem(b) => Some(b.has_return_value()),
            Self::PostDecrementAvm2Item(_) => Some(<PostDecrementAvm2Item>::has_return_value()),
            Self::PostIncrementActionItem(b) => Some(b.has_return_value()),
            Self::PostIncrementAvm2Item(_) => Some(<PostIncrementAvm2Item>::has_return_value()),
            Self::PreDecrementActionItem(b) => Some(b.has_return_value()),
            Self::PreDecrementAvm2Item(_) => Some(<PreDecrementAvm2Item>::has_return_value()),
            Self::PreIncrementActionItem(b) => Some(b.has_return_value()),
            Self::PreIncrementAvm2Item(_) => Some(<PreIncrementAvm2Item>::has_return_value()),
            Self::PrevFrameActionItem(b) => Some(b.has_return_value()),
            Self::PrintActionItem(b) => Some(b.has_return_value()),
            Self::PrintAsBitmapActionItem(b) => Some(b.has_return_value()),
            Self::PrintAsBitmapNumActionItem(b) => Some(b.has_return_value()),
            Self::PrintNumActionItem(b) => Some(b.has_return_value()),
            Self::PushItem(_) => Some(<PushItem>::has_return_value()),
            Self::RShiftActionItem(b) => Some(b.has_return_value()),
            _ => None,
        }
    }
    fn has_return_value_chunk_4(&self) -> Option<bool> {
        match self {
            Self::RShiftAvm2Item(_) => Some(<RShiftAvm2Item>::has_return_value()),
            Self::RandomNumberActionItem(_) => Some(<RandomNumberActionItem>::has_return_value()),
            Self::RegExpAvm2Item(_) => Some(<RegExpAvm2Item>::has_return_value()),
            Self::RemoveSpriteActionItem(b) => Some(b.has_return_value()),
            Self::ReturnActionItem(_) => Some(<ReturnActionItem>::has_return_value()),
            Self::ReturnValueAvm2Item(_) => Some(<ReturnValueAvm2Item>::has_return_value()),
            Self::ReturnVoidAvm2Item(_) => Some(<ReturnVoidAvm2Item>::has_return_value()),
            Self::ScriptEndItem(_) => Some(<ScriptEndItem>::has_return_value()),
            Self::SetLocalAvm2Item(_) => Some(<SetLocalAvm2Item>::has_return_value()),
            Self::SetMemberActionItem(_) => Some(<SetMemberActionItem>::has_return_value()),
            Self::SetPropertyActionItem(_) => Some(<SetPropertyActionItem>::has_return_value()),
            Self::SetPropertyAvm2Item(_) => Some(<SetPropertyAvm2Item>::has_return_value()),
            Self::SetSlotAvm2Item(_) => Some(<SetSlotAvm2Item>::has_return_value()),
            Self::SetSuperAvm2Item(_) => Some(<SetSuperAvm2Item>::has_return_value()),
            Self::SetTarget2ActionItem(b) => Some(b.has_return_value()),
            Self::SetTargetActionItem(b) => Some(b.has_return_value()),
            Self::SetTemporaryItem(_) => Some(<SetTemporaryItem>::has_return_value()),
            Self::SetVariableActionItem(_) => Some(<SetVariableActionItem>::has_return_value()),
            Self::SharedItem(b) => Some(b.has_return_value()),
            Self::StartDragActionItem(_) => Some(<StartDragActionItem>::has_return_value()),
            Self::StopActionItem(b) => Some(b.has_return_value()),
            Self::StopAllSoundsActionItem(b) => Some(b.has_return_value()),
            Self::StopDragActionItem(b) => Some(b.has_return_value()),
            Self::StoreNewActivationAvm2Item(_) => {
                Some(<StoreNewActivationAvm2Item>::has_return_value())
            }
            Self::StoreRegisterActionItem(_) => Some(<StoreRegisterActionItem>::has_return_value()),
            Self::StrictEqActionItem(b) => Some(b.has_return_value()),
            Self::StrictEqAvm2Item(_) => Some(<StrictEqAvm2Item>::has_return_value()),
            Self::StrictModeActionItem(_) => Some(<StrictModeActionItem>::has_return_value()),
            Self::StrictNeqActionItem(b) => Some(b.has_return_value()),
            Self::StrictNeqAvm2Item(_) => Some(<StrictNeqAvm2Item>::has_return_value()),
            Self::StringAddActionItem(_) => Some(<StringAddActionItem>::has_return_value()),
            Self::StringAvm2Item(_) => Some(<StringAvm2Item>::has_return_value()),
            Self::StringEqActionItem(b) => Some(b.has_return_value()),
            Self::StringExtractActionItem(b) => Some(b.has_return_value()),
            Self::StringGeActionItem(b) => Some(b.has_return_value()),
            Self::StringGtActionItem(b) => Some(b.has_return_value()),
            Self::StringLeActionItem(b) => Some(b.has_return_value()),
            Self::StringLengthActionItem(b) => Some(b.has_return_value()),
            Self::StringLtActionItem(b) => Some(b.has_return_value()),
            Self::StringNeActionItem(b) => Some(b.has_return_value()),
            Self::SubtractActionItem(_) => Some(<SubtractActionItem>::has_return_value()),
            Self::SubtractAvm2Item(_) => Some(<SubtractAvm2Item>::has_return_value()),
            Self::SwapItem(_) => Some(<SwapItem>::has_return_value()),
            Self::SwitchItem(_) => Some(<SwitchItem>::has_return_value()),
            Self::TargetPathActionItem(b) => Some(b.has_return_value()),
            Self::TellTargetActionItem(_) => Some(<TellTargetActionItem>::has_return_value()),
            Self::TemporaryItem(_) => Some(<TemporaryItem>::has_return_value()),
            Self::TemporaryRegister(b) => Some(b.has_return_value()),
            _ => None,
        }
    }
    fn has_return_value_chunk_5(&self) -> Option<bool> {
        match self {
            Self::TemporaryRegisterMark(_) => Some(<TemporaryRegisterMark>::has_return_value()),
            Self::TernarOpItem(_) => Some(<TernarOpItem>::has_return_value()),
            Self::ThisAvm2Item(_) => Some(<ThisAvm2Item>::has_return_value()),
            Self::ThrowActionItem(_) => Some(<ThrowActionItem>::has_return_value()),
            Self::ThrowAvm2Item(_) => Some(<ThrowAvm2Item>::has_return_value()),
            Self::ToBooleanActionItem(_) => Some(<ToBooleanActionItem>::has_return_value()),
            Self::ToIntegerActionItem(b) => Some(b.has_return_value()),
            Self::ToNumberActionItem(b) => Some(b.has_return_value()),
            Self::ToStringActionItem(b) => Some(b.has_return_value()),
            Self::ToggleHighQualityActionItem(b) => Some(b.has_return_value()),
            Self::TraceActionItem(b) => Some(b.has_return_value()),
            Self::TrueItem(_) => Some(<TrueItem>::has_return_value()),
            Self::TryActionItem(_) => Some(<TryActionItem>::has_return_value()),
            Self::TryAvm2Item(_) => Some(<TryAvm2Item>::has_return_value()),
            Self::TypeFunctionItem(_) => Some(<TypeFunctionItem>::has_return_value()),
            Self::TypeItem(_) => Some(<TypeItem>::has_return_value()),
            Self::TypeOfActionItem(_) => Some(<TypeOfActionItem>::has_return_value()),
            Self::TypeOfAvm2Item(_) => Some(<TypeOfAvm2Item>::has_return_value()),
            Self::URShiftActionItem(b) => Some(b.has_return_value()),
            Self::URShiftAvm2Item(_) => Some(<URShiftAvm2Item>::has_return_value()),
            Self::UnLoadMovieActionItem(b) => Some(b.has_return_value()),
            Self::UnLoadMovieNumActionItem(b) => Some(b.has_return_value()),
            Self::UnPlusAvm2Item(_) => Some(<UnPlusAvm2Item>::has_return_value()),
            Self::UnaryOpItemBase(_) => Some(<UnaryOpItemBase>::has_return_value()),
            Self::UnboundedTypeItem(_) => Some(<UnboundedTypeItem>::has_return_value()),
            Self::UndefinedAvm2Item(_) => Some(<UndefinedAvm2Item>::has_return_value()),
            Self::UniversalLoopItem(_) => Some(<UniversalLoopItem>::has_return_value()),
            Self::UnparsedAvm2Item(_) => Some(<UnparsedAvm2Item>::has_return_value()),
            Self::UnresolvedConstantActionItem(_) => {
                Some(<UnresolvedConstantActionItem>::has_return_value())
            }
            Self::UnsupportedActionItem(_) => Some(<UnsupportedActionItem>::has_return_value()),
            Self::VariableActionItem(b) => Some(b.has_return_value()),
            Self::WhileItem(_) => Some(<WhileItem>::has_return_value()),
            Self::WithActionItem(_) => Some(<WithActionItem>::has_return_value()),
            Self::WithAvm2Item(_) => Some(<WithAvm2Item>::has_return_value()),
            Self::WithEndAvm2Item(_) => Some(<WithEndAvm2Item>::has_return_value()),
            Self::WithObjectAvm2Item(_) => Some(<WithObjectAvm2Item>::has_return_value()),
            Self::XmlAvm2Item(_) => Some(<XmlAvm2Item>::has_return_value()),
            _ => None,
        }
    }
}
