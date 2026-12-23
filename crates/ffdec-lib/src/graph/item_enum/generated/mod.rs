// SPDX-License-Identifier: LGPL-3.0-or-later
//! Closed enum of graph target item kinds.
//!
//! Replaces the former `GraphTargetItem` trait-object
//! hierarchy: items are stored as `Rc<GraphItem>` arena
//! slots and every operation dispatches by `match` on
//! the variant. Each variant boxes its item type
//! uniformly.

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
use crate::flash::action::model::increment_action_item::DecrementActionItem;
use crate::flash::action::model::increment_action_item::IncrementActionItem;
use crate::flash::action::model::init_array_action_item::InitArrayActionItem;
use crate::flash::action::model::init_object_action_item::InitObjectActionItem;
use crate::flash::action::model::literal_commands::EnumerationAssignmentValueActionItem;
use crate::flash::action::model::literal_commands::NextFrameActionItem;
use crate::flash::action::model::literal_commands::PlayActionItem;
use crate::flash::action::model::literal_commands::PrevFrameActionItem;
use crate::flash::action::model::literal_commands::StopActionItem;
use crate::flash::action::model::literal_commands::StopAllSoundsActionItem;
use crate::flash::action::model::literal_commands::StopDragActionItem;
use crate::flash::action::model::literal_commands::ToggleHighQualityActionItem;
use crate::flash::action::model::load_items::GetURL2ActionItem;
use crate::flash::action::model::load_items::LoadMovieActionItem;
use crate::flash::action::model::load_items::LoadMovieNumActionItem;
use crate::flash::action::model::load_items::LoadVariablesActionItem;
use crate::flash::action::model::load_items::LoadVariablesNumActionItem;
use crate::flash::action::model::new_method_action_item::NewMethodActionItem;
use crate::flash::action::model::new_object_action_item::NewObjectActionItem;
use crate::flash::action::model::operand_items::CallActionItem;
use crate::flash::action::model::operand_items::EvalActionItem;
use crate::flash::action::model::operand_items::RemoveSpriteActionItem;
use crate::flash::action::model::operand_items::TraceActionItem;
use crate::flash::action::model::operations::add_action_item::AddActionItem;
use crate::flash::action::model::operations::arithmetic::AndActionItem;
use crate::flash::action::model::operations::arithmetic::DivideActionItem;
use crate::flash::action::model::operations::arithmetic::LShiftActionItem;
use crate::flash::action::model::operations::arithmetic::ModuloActionItem;
use crate::flash::action::model::operations::arithmetic::MultiplyActionItem;
use crate::flash::action::model::operations::arithmetic::OrActionItem;
use crate::flash::action::model::operations::arithmetic::RShiftActionItem;
use crate::flash::action::model::operations::arithmetic::URShiftActionItem;
use crate::flash::action::model::operations::bit_xor_action_item::BitXorActionItem;
use crate::flash::action::model::operations::bitwise::BitAndActionItem;
use crate::flash::action::model::operations::bitwise::BitOrActionItem;
use crate::flash::action::model::operations::comparisons::EqActionItem;
use crate::flash::action::model::operations::comparisons::NeqActionItem;
use crate::flash::action::model::operations::comparisons::StrictEqActionItem;
use crate::flash::action::model::operations::comparisons::StrictNeqActionItem;
use crate::flash::action::model::operations::pre_increment_action_item::PreDecrementActionItem;
use crate::flash::action::model::operations::pre_increment_action_item::PreIncrementActionItem;
use crate::flash::action::model::operations::relational::GeActionItem;
use crate::flash::action::model::operations::relational::GtActionItem;
use crate::flash::action::model::operations::relational::LeActionItem;
use crate::flash::action::model::operations::relational::LtActionItem;
use crate::flash::action::model::operations::string_add_action_item::StringAddActionItem;
use crate::flash::action::model::operations::string_comparisons::InActionItem;
use crate::flash::action::model::operations::string_comparisons::InstanceOfActionItem;
use crate::flash::action::model::operations::string_comparisons::StringEqActionItem;
use crate::flash::action::model::operations::string_comparisons::StringGeActionItem;
use crate::flash::action::model::operations::string_comparisons::StringGtActionItem;
use crate::flash::action::model::operations::string_comparisons::StringLeActionItem;
use crate::flash::action::model::operations::string_comparisons::StringLtActionItem;
use crate::flash::action::model::operations::string_comparisons::StringNeActionItem;
use crate::flash::action::model::operations::subtract_action_item::SubtractActionItem;
use crate::flash::action::model::post_increment_action_item::PostDecrementActionItem;
use crate::flash::action::model::post_increment_action_item::PostIncrementActionItem;
use crate::flash::action::model::print_items::CloneSpriteActionItem;
use crate::flash::action::model::print_items::PrintActionItem;
use crate::flash::action::model::print_items::PrintAsBitmapActionItem;
use crate::flash::action::model::print_items::PrintAsBitmapNumActionItem;
use crate::flash::action::model::print_items::PrintNumActionItem;
use crate::flash::action::model::profile::castlecrashers::ToBooleanActionItem;
use crate::flash::action::model::random_number_action_item::RandomNumberActionItem;
use crate::flash::action::model::set_member_action_item::SetMemberActionItem;
use crate::flash::action::model::set_property_action_item::SetPropertyActionItem;
use crate::flash::action::model::set_variable_action_item::SetVariableActionItem;
use crate::flash::action::model::start_drag_action_item::StartDragActionItem;
use crate::flash::action::model::store_register_action_item::StoreRegisterActionItem;
use crate::flash::action::model::strict_pop_items::PopActionItem;
use crate::flash::action::model::strict_pop_items::StrictModeActionItem;
use crate::flash::action::model::string_extract_action_item::MBStringExtractActionItem;
use crate::flash::action::model::string_extract_action_item::StringExtractActionItem;
use crate::flash::action::model::string_items::GetURLActionItem;
use crate::flash::action::model::string_items::GotoFrameActionItem;
use crate::flash::action::model::string_items::GotoLabelActionItem;
use crate::flash::action::model::string_items::SetTargetActionItem;
use crate::flash::action::model::temporary_register::TemporaryRegister;
use crate::flash::action::model::temporary_register_mark::TemporaryRegisterMark;
use crate::flash::action::model::timer_items::GetTimeActionItem;
use crate::flash::action::model::timer_items::GetVersionActionItem;
use crate::flash::action::model::type_of_action_item::MBStringLengthActionItem;
use crate::flash::action::model::type_of_action_item::TypeOfActionItem;
use crate::flash::action::model::unary_action_items::AsciiToCharActionItem;
use crate::flash::action::model::unary_action_items::CharToAsciiActionItem;
use crate::flash::action::model::unary_action_items::MBAsciiToCharActionItem;
use crate::flash::action::model::unary_action_items::MBCharToAsciiActionItem;
use crate::flash::action::model::unary_action_items::StringLengthActionItem;
use crate::flash::action::model::unary_action_items::TargetPathActionItem;
use crate::flash::action::model::unary_action_items::ToIntegerActionItem;
use crate::flash::action::model::unary_action_items::ToNumberActionItem;
use crate::flash::action::model::unary_action_items::ToStringActionItem;
use crate::flash::action::model::unload_items::SetTarget2ActionItem;
use crate::flash::action::model::unload_items::UnLoadMovieActionItem;
use crate::flash::action::model::unload_items::UnLoadMovieNumActionItem;
use crate::flash::action::model::unresolved_constant_action_item::UnresolvedConstantActionItem;
use crate::flash::action::model::unsupported_action_item::UnsupportedActionItem;
use crate::flash::action::parser::script::variable_action_item::VariableActionItem;
use crate::graph::mark_item::MarkItem;
use crate::graph::model::and_or_items::AndItem;
use crate::graph::model::and_or_items::OrItem;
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
use crate::graph::model::parenthesis_item::ParenthesisItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::script_end_item::ScriptEndItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::model::shared_item::SharedItem;
use crate::graph::model::swap_item::SwapItem;
use crate::graph::model::switch_item::SwitchItem;
use crate::graph::model::temporary_item::TemporaryItem;
use crate::graph::model::ternar_op_item::TernarOpItem;
use crate::graph::model::true_item::TrueItem;
use crate::graph::model::unary_op_item::UnaryOpItemBase;
use crate::graph::model::unbounded_type_item::UnboundedTypeItem;
use crate::graph::model::universal_loop_item::UniversalLoopItem;
use crate::graph::model::while_item::WhileItem;
use crate::graph::not_compile_time_item::NotCompileTimeItem;
use crate::graph::type_function_item::TypeFunctionItem;
use crate::graph::type_item::TypeItem;

#[derive(Debug)]
pub enum GraphItem {
    AddActionItem(Box<AddActionItem>),
    AddAvm2Item(Box<AddAvm2Item>),
    AlchemyLoadAvm2Item(Box<AlchemyLoadAvm2Item>),
    AlchemySignExtendAvm2Item(Box<AlchemySignExtendAvm2Item>),
    AlchemyStoreAvm2Item(Box<AlchemyStoreAvm2Item>),
    AndActionItem(Box<AndActionItem>),
    AndItem(Box<AndItem>),
    AnyItem(Box<AnyItem>),
    ApplyTypeAvm2Item(Box<ApplyTypeAvm2Item>),
    AsTypeAvm2Item(Box<AsTypeAvm2Item>),
    AsciiToCharActionItem(Box<AsciiToCharActionItem>),
    BinaryOpItemBase(Box<BinaryOpItemBase>),
    BitAndActionItem(Box<BitAndActionItem>),
    BitAndAvm2Item(Box<BitAndAvm2Item>),
    BitNotAvm2Item(Box<BitNotAvm2Item>),
    BitOrActionItem(Box<BitOrActionItem>),
    BitOrAvm2Item(Box<BitOrAvm2Item>),
    BitXorActionItem(Box<BitXorActionItem>),
    BitXorAvm2Item(Box<BitXorAvm2Item>),
    BlockItem(Box<BlockItem>),
    BooleanAvm2Item(Box<BooleanAvm2Item>),
    BreakItem(Box<BreakItem>),
    CallActionItem(Box<CallActionItem>),
    CallAvm2Item(Box<CallAvm2Item>),
    CallFunctionActionItem(Box<CallFunctionActionItem>),
    CallMethodActionItem(Box<CallMethodActionItem>),
    CallMethodAvm2Item(Box<CallMethodAvm2Item>),
    CallPropertyAvm2Item(Box<CallPropertyAvm2Item>),
    CallStaticAvm2Item(Box<CallStaticAvm2Item>),
    CallSuperAvm2Item(Box<CallSuperAvm2Item>),
    CastOpActionItem(Box<CastOpActionItem>),
    CharToAsciiActionItem(Box<CharToAsciiActionItem>),
    ClassActionItem(Box<ClassActionItem>),
    ClassAvm2Item(Box<ClassAvm2Item>),
    CloneSpriteActionItem(Box<CloneSpriteActionItem>),
    CoerceAvm2Item(Box<CoerceAvm2Item>),
    CommaExpressionItem(Box<CommaExpressionItem>),
    CommentItem(Box<CommentItem>),
    ConstructAvm2Item(Box<ConstructAvm2Item>),
    ConstructPropAvm2Item(Box<ConstructPropAvm2Item>),
    ConstructSuperAvm2Item(Box<ConstructSuperAvm2Item>),
    ContinueItem(Box<ContinueItem>),
    ConvertAvm2Item(Box<ConvertAvm2Item>),
    DNanAvm2Item(Box<DNanAvm2Item>),
    DecLocalAvm2Item(Box<DecLocalAvm2Item>),
    DecimalValueAvm2Item(Box<DecimalValueAvm2Item>),
    DeclarationAvm2Item(Box<DeclarationAvm2Item>),
    DecrementActionItem(Box<DecrementActionItem>),
    DecrementAvm2Item(Box<DecrementAvm2Item>),
    DefaultItem(Box<DefaultItem>),
    DefaultXmlNamespace(Box<DefaultXmlNamespace>),
    DefineLocalActionItem(Box<DefineLocalActionItem>),
    DeleteActionItem(Box<DeleteActionItem>),
    DeletePropertyAvm2Item(Box<DeletePropertyAvm2Item>),
    DirectValueActionItem(Box<DirectValueActionItem>),
    DivideActionItem(Box<DivideActionItem>),
    DivideAvm2Item(Box<DivideAvm2Item>),
    DoWhileItem(Box<DoWhileItem>),
    DocCommentItem(Box<DocCommentItem>),
    DoubleValueAvm2Item(Box<DoubleValueAvm2Item>),
    DuplicateItem(Box<DuplicateItem>),
    DuplicateSourceItem(Box<DuplicateSourceItem>),
    EmptyCommand(Box<EmptyCommand>),
    EnumerateActionItem(Box<EnumerateActionItem>),
    EnumeratedValueActionItem(Box<EnumeratedValueActionItem>),
    EnumerationAssignmentValueActionItem(Box<EnumerationAssignmentValueActionItem>),
    EqActionItem(Box<EqActionItem>),
    EqAvm2Item(Box<EqAvm2Item>),
    EscapeXAttrAvm2Item(Box<EscapeXAttrAvm2Item>),
    EscapeXElemAvm2Item(Box<EscapeXElemAvm2Item>),
    EvalActionItem(Box<EvalActionItem>),
    ExceptionAvm2Item(Box<ExceptionAvm2Item>),
    ExtendsActionItem(Box<ExtendsActionItem>),
    FSCommand2ActionItem(Box<FSCommand2ActionItem>),
    FSCommandActionItem(Box<FSCommandActionItem>),
    FalseItem(Box<FalseItem>),
    FilterAvm2Item(Box<FilterAvm2Item>),
    FilteredCheckAvm2Item(Box<FilteredCheckAvm2Item>),
    FindDefAvm2Item(Box<FindDefAvm2Item>),
    FindPropertyAvm2Item(Box<FindPropertyAvm2Item>),
    Float4ValueAvm2Item(Box<Float4ValueAvm2Item>),
    FloatValueAvm2Item(Box<FloatValueAvm2Item>),
    ForEachInAvm2Item(Box<ForEachInAvm2Item>),
    ForInActionItem(Box<ForInActionItem>),
    ForInAvm2Item(Box<ForInAvm2Item>),
    ForItem(Box<ForItem>),
    FullMultinameAvm2Item(Box<FullMultinameAvm2Item>),
    FunctionActionItem(Box<FunctionActionItem>),
    GeActionItem(Box<GeActionItem>),
    GeAvm2Item(Box<GeAvm2Item>),
    GetDescendantsAvm2Item(Box<GetDescendantsAvm2Item>),
    GetLexAvm2Item(Box<GetLexAvm2Item>),
    GetMemberActionItem(Box<GetMemberActionItem>),
    GetPropertyActionItem(Box<GetPropertyActionItem>),
    GetPropertyAvm2Item(Box<GetPropertyAvm2Item>),
    GetSlotAvm2Item(Box<GetSlotAvm2Item>),
    GetSuperAvm2Item(Box<GetSuperAvm2Item>),
    GetTimeActionItem(Box<GetTimeActionItem>),
    GetURL2ActionItem(Box<GetURL2ActionItem>),
    GetURLActionItem(Box<GetURLActionItem>),
    GetVariableActionItem(Box<GetVariableActionItem>),
    GetVersionActionItem(Box<GetVersionActionItem>),
    GlobalAvm2Item(Box<GlobalAvm2Item>),
    GotoFrame2ActionItem(Box<GotoFrame2ActionItem>),
    GotoFrameActionItem(Box<GotoFrameActionItem>),
    GotoItem(Box<GotoItem>),
    GotoLabelActionItem(Box<GotoLabelActionItem>),
    GtActionItem(Box<GtActionItem>),
    GtAvm2Item(Box<GtAvm2Item>),
    HasNextAvm2Item(Box<HasNextAvm2Item>),
    IfFrameLoadedActionItem(Box<IfFrameLoadedActionItem>),
    IfItem(Box<IfItem>),
    ImplementsOpActionItem(Box<ImplementsOpActionItem>),
    InActionItem(Box<InActionItem>),
    IncLocalAvm2Item(Box<IncLocalAvm2Item>),
    IncrementActionItem(Box<IncrementActionItem>),
    IncrementAvm2Item(Box<IncrementAvm2Item>),
    InitArrayActionItem(Box<InitArrayActionItem>),
    InitObjectActionItem(Box<InitObjectActionItem>),
    InitPropertyAvm2Item(Box<InitPropertyAvm2Item>),
    InitVectorAvm2Item(Box<InitVectorAvm2Item>),
    InstanceOfActionItem(Box<InstanceOfActionItem>),
    InstanceOfAvm2Item(Box<InstanceOfAvm2Item>),
    IntegerValueAvm2Item(Box<IntegerValueAvm2Item>),
    IntegerValueItem(Box<IntegerValueItem>),
    InterfaceActionItem(Box<InterfaceActionItem>),
    InvalidAvm2Item(Box<InvalidAvm2Item>),
    IrOnlyItem(Box<IrOnlyItem>),
    IsTypeAvm2Item(Box<IsTypeAvm2Item>),
    LShiftActionItem(Box<LShiftActionItem>),
    LShiftAvm2Item(Box<LShiftAvm2Item>),
    LabelItem(Box<LabelItem>),
    LeActionItem(Box<LeActionItem>),
    LeAvm2Item(Box<LeAvm2Item>),
    LoadMovieActionItem(Box<LoadMovieActionItem>),
    LoadMovieNumActionItem(Box<LoadMovieNumActionItem>),
    LoadVariablesActionItem(Box<LoadVariablesActionItem>),
    LoadVariablesNumActionItem(Box<LoadVariablesNumActionItem>),
    LocalRegAvm2Item(Box<LocalRegAvm2Item>),
    LtActionItem(Box<LtActionItem>),
    LtAvm2Item(Box<LtAvm2Item>),
    MBAsciiToCharActionItem(Box<MBAsciiToCharActionItem>),
    MBCharToAsciiActionItem(Box<MBCharToAsciiActionItem>),
    MBStringExtractActionItem(Box<MBStringExtractActionItem>),
    MBStringLengthActionItem(Box<MBStringLengthActionItem>),
    MarkItem(Box<MarkItem>),
    ModelInAvm2Item(Box<ModelInAvm2Item>),
    ModuloActionItem(Box<ModuloActionItem>),
    ModuloAvm2Item(Box<ModuloAvm2Item>),
    MultiplyActionItem(Box<MultiplyActionItem>),
    MultiplyAvm2Item(Box<MultiplyAvm2Item>),
    NameSpaceAvm2Item(Box<NameSpaceAvm2Item>),
    NameValuePair(Box<NameValuePair>),
    NanAvm2Item(Box<NanAvm2Item>),
    NegAvm2Item(Box<NegAvm2Item>),
    NeqActionItem(Box<NeqActionItem>),
    NeqAvm2Item(Box<NeqAvm2Item>),
    NewActivationAvm2Item(Box<NewActivationAvm2Item>),
    NewArrayAvm2Item(Box<NewArrayAvm2Item>),
    NewFunctionAvm2Item(Box<NewFunctionAvm2Item>),
    NewMethodActionItem(Box<NewMethodActionItem>),
    NewObjectActionItem(Box<NewObjectActionItem>),
    NewObjectAvm2Item(Box<NewObjectAvm2Item>),
    NextFrameActionItem(Box<NextFrameActionItem>),
    NextNameAvm2Item(Box<NextNameAvm2Item>),
    NextValueAvm2Item(Box<NextValueAvm2Item>),
    NotCompileTimeItem(Box<NotCompileTimeItem>),
    NotItem(Box<NotItem>),
    NullAvm2Item(Box<NullAvm2Item>),
    NullCoalesceAvm2Item(Box<NullCoalesceAvm2Item>),
    OperationsInAvm2Item(Box<OperationsInAvm2Item>),
    OrActionItem(Box<OrActionItem>),
    OrItem(Box<OrItem>),
    ParenthesisItem(Box<ParenthesisItem>),
    PlayActionItem(Box<PlayActionItem>),
    PopActionItem(Box<PopActionItem>),
    PopItem(Box<PopItem>),
    PostDecrementActionItem(Box<PostDecrementActionItem>),
    PostDecrementAvm2Item(Box<PostDecrementAvm2Item>),
    PostIncrementActionItem(Box<PostIncrementActionItem>),
    PostIncrementAvm2Item(Box<PostIncrementAvm2Item>),
    PreDecrementActionItem(Box<PreDecrementActionItem>),
    PreDecrementAvm2Item(Box<PreDecrementAvm2Item>),
    PreIncrementActionItem(Box<PreIncrementActionItem>),
    PreIncrementAvm2Item(Box<PreIncrementAvm2Item>),
    PrevFrameActionItem(Box<PrevFrameActionItem>),
    PrintActionItem(Box<PrintActionItem>),
    PrintAsBitmapActionItem(Box<PrintAsBitmapActionItem>),
    PrintAsBitmapNumActionItem(Box<PrintAsBitmapNumActionItem>),
    PrintNumActionItem(Box<PrintNumActionItem>),
    PushItem(Box<PushItem>),
    RShiftActionItem(Box<RShiftActionItem>),
    RShiftAvm2Item(Box<RShiftAvm2Item>),
    RandomNumberActionItem(Box<RandomNumberActionItem>),
    RegExpAvm2Item(Box<RegExpAvm2Item>),
    RemoveSpriteActionItem(Box<RemoveSpriteActionItem>),
    ReturnActionItem(Box<ReturnActionItem>),
    ReturnValueAvm2Item(Box<ReturnValueAvm2Item>),
    ReturnVoidAvm2Item(Box<ReturnVoidAvm2Item>),
    ScriptEndItem(Box<ScriptEndItem>),
    SetLocalAvm2Item(Box<SetLocalAvm2Item>),
    SetMemberActionItem(Box<SetMemberActionItem>),
    SetPropertyActionItem(Box<SetPropertyActionItem>),
    SetPropertyAvm2Item(Box<SetPropertyAvm2Item>),
    SetSlotAvm2Item(Box<SetSlotAvm2Item>),
    SetSuperAvm2Item(Box<SetSuperAvm2Item>),
    SetTarget2ActionItem(Box<SetTarget2ActionItem>),
    SetTargetActionItem(Box<SetTargetActionItem>),
    SetTemporaryItem(Box<SetTemporaryItem>),
    SetVariableActionItem(Box<SetVariableActionItem>),
    SharedItem(Box<SharedItem>),
    StartDragActionItem(Box<StartDragActionItem>),
    StopActionItem(Box<StopActionItem>),
    StopAllSoundsActionItem(Box<StopAllSoundsActionItem>),
    StopDragActionItem(Box<StopDragActionItem>),
    StoreNewActivationAvm2Item(Box<StoreNewActivationAvm2Item>),
    StoreRegisterActionItem(Box<StoreRegisterActionItem>),
    StrictEqActionItem(Box<StrictEqActionItem>),
    StrictEqAvm2Item(Box<StrictEqAvm2Item>),
    StrictModeActionItem(Box<StrictModeActionItem>),
    StrictNeqActionItem(Box<StrictNeqActionItem>),
    StrictNeqAvm2Item(Box<StrictNeqAvm2Item>),
    StringAddActionItem(Box<StringAddActionItem>),
    StringAvm2Item(Box<StringAvm2Item>),
    StringEqActionItem(Box<StringEqActionItem>),
    StringExtractActionItem(Box<StringExtractActionItem>),
    StringGeActionItem(Box<StringGeActionItem>),
    StringGtActionItem(Box<StringGtActionItem>),
    StringLeActionItem(Box<StringLeActionItem>),
    StringLengthActionItem(Box<StringLengthActionItem>),
    StringLtActionItem(Box<StringLtActionItem>),
    StringNeActionItem(Box<StringNeActionItem>),
    SubtractActionItem(Box<SubtractActionItem>),
    SubtractAvm2Item(Box<SubtractAvm2Item>),
    SwapItem(Box<SwapItem>),
    SwitchItem(Box<SwitchItem>),
    TargetPathActionItem(Box<TargetPathActionItem>),
    TellTargetActionItem(Box<TellTargetActionItem>),
    TemporaryItem(Box<TemporaryItem>),
    TemporaryRegister(Box<TemporaryRegister>),
    TemporaryRegisterMark(Box<TemporaryRegisterMark>),
    TernarOpItem(Box<TernarOpItem>),
    ThisAvm2Item(Box<ThisAvm2Item>),
    ThrowActionItem(Box<ThrowActionItem>),
    ThrowAvm2Item(Box<ThrowAvm2Item>),
    ToBooleanActionItem(Box<ToBooleanActionItem>),
    ToIntegerActionItem(Box<ToIntegerActionItem>),
    ToNumberActionItem(Box<ToNumberActionItem>),
    ToStringActionItem(Box<ToStringActionItem>),
    ToggleHighQualityActionItem(Box<ToggleHighQualityActionItem>),
    TraceActionItem(Box<TraceActionItem>),
    TrueItem(Box<TrueItem>),
    TryActionItem(Box<TryActionItem>),
    TryAvm2Item(Box<TryAvm2Item>),
    TypeFunctionItem(Box<TypeFunctionItem>),
    TypeItem(Box<TypeItem>),
    TypeOfActionItem(Box<TypeOfActionItem>),
    TypeOfAvm2Item(Box<TypeOfAvm2Item>),
    URShiftActionItem(Box<URShiftActionItem>),
    URShiftAvm2Item(Box<URShiftAvm2Item>),
    UnLoadMovieActionItem(Box<UnLoadMovieActionItem>),
    UnLoadMovieNumActionItem(Box<UnLoadMovieNumActionItem>),
    UnPlusAvm2Item(Box<UnPlusAvm2Item>),
    UnaryOpItemBase(Box<UnaryOpItemBase>),
    UnboundedTypeItem(Box<UnboundedTypeItem>),
    UndefinedAvm2Item(Box<UndefinedAvm2Item>),
    UniversalLoopItem(Box<UniversalLoopItem>),
    UnparsedAvm2Item(Box<UnparsedAvm2Item>),
    UnresolvedConstantActionItem(Box<UnresolvedConstantActionItem>),
    UnsupportedActionItem(Box<UnsupportedActionItem>),
    VariableActionItem(Box<VariableActionItem>),
    WhileItem(Box<WhileItem>),
    WithActionItem(Box<WithActionItem>),
    WithAvm2Item(Box<WithAvm2Item>),
    WithEndAvm2Item(Box<WithEndAvm2Item>),
    WithObjectAvm2Item(Box<WithObjectAvm2Item>),
    XmlAvm2Item(Box<XmlAvm2Item>),
}

mod as_item;
mod base;
mod base_mut;
mod concrete_defaults_0;
mod concrete_defaults_1;
mod concrete_defaults_2;
mod dispatch_copy_deep;
mod dispatch_copy_shallow;
mod dispatch_equals;
mod dispatch_flags;
mod dispatch_result;
mod dispatch_return_type;
mod dispatch_return_value;
mod dispatch_source;
mod dispatch_through;
mod dispatch_tokens;
mod dispatch_visit;
mod downcast_mut;
mod from_impls_0;
mod from_impls_1;
mod from_impls_2;
mod from_impls_3;
mod from_impls_4;
mod from_impls_5;
mod from_impls_6;
mod simple_value;
