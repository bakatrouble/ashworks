// SPDX-License-Identifier: LGPL-3.0-or-later
//! Type-level no-`Clone` assertions for arena item types
//! (FLEX-396 completeness part (a)).
//!
//! Every concrete `GraphTargetItem` / `GraphSourceItem`
//! implementor must NOT implement `Clone`: duplication goes
//! through `ItemArena::copy_subtree` / `share` or the
//! inherent `arena_copy` only. The enumeration below was
//! generated from the `impl GraphTargetItem for X` /
//! `impl GraphSourceItem for X` list plus macro-generated
//! item types; regenerate it when adding item types (the
//! syn scan in `arena_scan_test` catches new `Clone`
//! derives on unlisted types).

use static_assertions::assert_not_impl_any;

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one assertion per concrete item type (generated enumeration)"
)]

fn all_item_types_are_not_clone_a() {
    assert_not_impl_any!(dyn ffdec_lib::graph::graph_target_item::GraphTargetItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::add_action_item::AddActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::add_avm2_item::AddAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::alchemy_load_avm2_item::AlchemyLoadAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::alchemy_sign_extend_avm2_item::AlchemySignExtendAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::alchemy_store_avm2_item::AlchemyStoreAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::arithmetic::AndActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::and_or_items::AndItem: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::any_item::AnyItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::apply_type_avm2_item::ApplyTypeAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::as_type_avm2_item::AsTypeAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::unary_action_items::AsciiToCharActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::binary_op_item::BinaryOpItemBase: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::bitwise::BitAndActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::bit_and_avm2_item::BitAndAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::bit_not_avm2_item::BitNotAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::bitwise::BitOrActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::bit_or_avm2_item::BitOrAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::bit_xor_action_item::BitXorActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::bit_xor_avm2_item::BitXorAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::block_item::BlockItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::boolean_avm2_item::BooleanAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::break_item::BreakItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operand_items::CallActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::call_avm2_item::CallAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::call_function_action_item::CallFunctionActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::call_method_action_item::CallMethodActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::call_method_avm2_item::CallMethodAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::call_property_avm2_item::CallPropertyAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::call_static_avm2_item::CallStaticAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::call_super_avm2_item::CallSuperAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::cast_op_action_item::CastOpActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::unary_action_items::CharToAsciiActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::clauses::class_action_item::ClassActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::class_avm2_item::ClassAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::print_items::CloneSpriteActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::coerce_avm2_item::CoerceAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::comma_expression_item::CommaExpressionItem: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::comment_item::CommentItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::construct_avm2_item::ConstructAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::construct_prop_avm2_item::ConstructPropAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::construct_super_avm2_item::ConstructSuperAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::continue_item::ContinueItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::d_nan_avm2_item::DNanAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::dec_local_avm2_item::DecLocalAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::decimal_value_avm2_item::DecimalValueAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::clauses::declaration_avm2_item::DeclarationAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::increment_action_item::DecrementActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::default_item::DefaultItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::default_xml_namespace::DefaultXmlNamespace: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::define_local_action_item::DefineLocalActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::delete_action_item::DeleteActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::delete_property_avm2_item::DeletePropertyAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::direct_value_action_item::DirectValueActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::arithmetic::DivideActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::divide_avm2_item::DivideAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::dowhile_item::DoWhileItem: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::doc_comment_item::DocCommentItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::double_value_avm2_item::DoubleValueAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::duplicate_item::DuplicateItem: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::duplicate_source_item::DuplicateSourceItem: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::empty_command::EmptyCommand: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::enumerate_action_item::EnumerateActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::enumerated_value_action_item::EnumeratedValueActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::literal_commands::EnumerationAssignmentValueActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::comparisons::EqActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::eq_avm2_item::EqAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::escape_x_attr_avm2_item::EscapeXAttrAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::escape_x_elem_avm2_item::EscapeXElemAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operand_items::EvalActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::extends_implements_items::ExtendsActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::fscommand_items::FSCommand2ActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::fscommand_items::FSCommandActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::false_item::FalseItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::clauses::filter_avm2_item::FilterAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::filtered_check_avm2_item::FilteredCheckAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::find_def_avm2_item::FindDefAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::float4_value_avm2_item::Float4ValueAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::float_value_avm2_item::FloatValueAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::clauses::for_each_in_avm2_item::ForEachInAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::clauses::for_in_action_item::ForInActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::clauses::for_in_avm2_item::ForInAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::for_item::ForItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::function_action_item::FunctionActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::relational::GeActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::ge_avm2_item::GeAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::get_descendants_avm2_item::GetDescendantsAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::get_lex_avm2_item::GetLexAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::get_member_action_item::GetMemberActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::get_property_action_item::GetPropertyActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::get_slot_avm2_item::GetSlotAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::get_super_avm2_item::GetSuperAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::timer_items::GetTimeActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::load_items::GetURL2ActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::string_items::GetURLActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::get_variable_action_item::GetVariableActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::timer_items::GetVersionActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::global_avm2_item::GlobalAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::goto_frame2_action_item::GotoFrame2ActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::string_items::GotoFrameActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::goto_item::GotoItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::string_items::GotoLabelActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::relational::GtActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::gt_avm2_item::GtAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::has_next_avm2_item::HasNextAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::clauses::if_frame_loaded_action_item::IfFrameLoadedActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::if_item::IfItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::extends_implements_items::ImplementsOpActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::string_comparisons::InActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::in_avm2_item::InAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::inc_local_avm2_item::IncLocalAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::increment_action_item::IncrementActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::increment_avm2_item::IncrementAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::init_array_action_item::InitArrayActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::init_object_action_item::InitObjectActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::init_property_avm2_item::InitPropertyAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::init_vector_avm2_item::InitVectorAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::string_comparisons::InstanceOfActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::instance_of_avm2_item::InstanceOfAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::integer_value_item::IntegerValueItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::clauses::interface_action_item::InterfaceActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::invalid_avm2_item::InvalidAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::ir_only_item::IrOnlyItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::is_type_avm2_item::IsTypeAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::arithmetic::LShiftActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::lshift_avm2_item::LShiftAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::label_item::LabelItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::relational::LeActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::le_avm2_item::LeAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::load_items::LoadMovieActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::load_items::LoadMovieNumActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::load_items::LoadVariablesActionItem: Clone);
}

#[test]
fn clone_on_items_fails_to_compile() {
    let t = trybuild::TestCases::new();
    t.compile_fail("tests/ui/clone_box_dyn_item.rs");
    t.compile_fail("tests/ui/clone_concrete_item.rs");
}
