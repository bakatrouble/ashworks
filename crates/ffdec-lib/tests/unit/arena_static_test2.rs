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

fn all_item_types_are_not_clone_b() {
    assert_not_impl_any!(ffdec_lib::flash::action::model::load_items::LoadVariablesNumActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::relational::LtActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::lt_avm2_item::LtAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::unary_action_items::MBAsciiToCharActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::unary_action_items::MBCharToAsciiActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::string_extract_action_item::MBStringExtractActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::type_of_action_item::MBStringLengthActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::graph::mark_item::MarkItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::arithmetic::ModuloActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::modulo_avm2_item::ModuloAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::arithmetic::MultiplyActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::multiply_avm2_item::MultiplyAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::name_space_avm2_item::NameSpaceAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::name_value_pair::NameValuePair: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::nan_avm2_item::NanAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::neg_avm2_item::NegAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::comparisons::NeqActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::neq_avm2_item::NeqAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::new_activation_avm2_item::NewActivationAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::new_array_avm2_item::NewArrayAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::new_function_avm2_item::NewFunctionAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::new_method_action_item::NewMethodActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::new_object_action_item::NewObjectActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::new_object_avm2_item::NewObjectAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::literal_commands::NextFrameActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::next_name_avm2_item::NextNameAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::next_value_avm2_item::NextValueAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::graph::not_compile_time_item::NotCompileTimeItem: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::not_item::NotItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::null_avm2_item::NullAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::null_coalesce_avm2_item::NullCoalesceAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::arithmetic::OrActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::and_or_items::OrItem: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::parenthesis_item::ParenthesisItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::literal_commands::PlayActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::strict_pop_items::PopActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::pop_item::PopItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::post_increment_action_item::PostDecrementActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::post_increment_action_item::PostIncrementActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::pre_increment_action_item::PreDecrementActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::pre_decrement_avm2_item::PreDecrementAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::pre_increment_action_item::PreIncrementActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::pre_increment_avm2_item::PreIncrementAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::literal_commands::PrevFrameActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::print_items::PrintActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::print_items::PrintAsBitmapActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::print_items::PrintAsBitmapNumActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::print_items::PrintNumActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::push_item::PushItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::arithmetic::RShiftActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::rshift_avm2_item::RShiftAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::random_number_action_item::RandomNumberActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::reg_exp_avm2_item::RegExpAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operand_items::RemoveSpriteActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::exit_items::ReturnActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::return_value_avm2_item::ReturnValueAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::return_void_avm2_item::ReturnVoidAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::script_end_item::ScriptEndItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::set_member_action_item::SetMemberActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::set_property_action_item::SetPropertyActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::set_super_avm2_item::SetSuperAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::unload_items::SetTarget2ActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::string_items::SetTargetActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::set_temporary_item::SetTemporaryItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::set_variable_action_item::SetVariableActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::shared_item::SharedItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::start_drag_action_item::StartDragActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::literal_commands::StopActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::literal_commands::StopAllSoundsActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::literal_commands::StopDragActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::store_new_activation_avm2_item::StoreNewActivationAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::store_register_action_item::StoreRegisterActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::comparisons::StrictEqActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::strict_eq_avm2_item::StrictEqAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::strict_pop_items::StrictModeActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::comparisons::StrictNeqActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::strict_neq_avm2_item::StrictNeqAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::string_add_action_item::StringAddActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::string_avm2_item::StringAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::string_comparisons::StringEqActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::string_extract_action_item::StringExtractActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::string_comparisons::StringGeActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::string_comparisons::StringGtActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::string_comparisons::StringLeActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::unary_action_items::StringLengthActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::string_comparisons::StringLtActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::string_comparisons::StringNeActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::subtract_action_item::SubtractActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::subtract_avm2_item::SubtractAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::swap_item::SwapItem: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::switch_item::SwitchItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::unary_action_items::TargetPathActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::clauses::tell_target_action_item::TellTargetActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::temporary_item::TemporaryItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::temporary_register::TemporaryRegister: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::temporary_register_mark::TemporaryRegisterMark: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::ternar_op_item::TernarOpItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::this_avm2_item::ThisAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::exit_items::ThrowActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::throw_avm2_item::ThrowAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::profile::castlecrashers::ToBooleanActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::unary_action_items::ToIntegerActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::unary_action_items::ToNumberActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::unary_action_items::ToStringActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::literal_commands::ToggleHighQualityActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operand_items::TraceActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::true_item::TrueItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::clauses::try_action_item::TryActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::clauses::try_avm2_item::TryAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::graph::type_function_item::TypeFunctionItem: Clone);
    assert_not_impl_any!(ffdec_lib::graph::type_item::TypeItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::type_of_action_item::TypeOfActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::type_of_avm2_item::TypeOfAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::operations::arithmetic::URShiftActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::urshift_avm2_item::URShiftAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::unload_items::UnLoadMovieActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::unload_items::UnLoadMovieNumActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::operations::un_plus_avm2_item::UnPlusAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::unary_op_item::UnaryOpItemBase: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::unbounded_type_item::UnboundedTypeItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::universal_loop_item::UniversalLoopItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::unparsed_avm2_item::UnparsedAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::unresolved_constant_action_item::UnresolvedConstantActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::unsupported_action_item::UnsupportedActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::parser::script::variable_action_item::VariableActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::graph::model::while_item::WhileItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::action::model::clauses::with_action_item::WithActionItem: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::with_avm2_item::WithAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::with_end_avm2_item::WithEndAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::with_object_avm2_item::WithObjectAvm2Item: Clone);
    assert_not_impl_any!(ffdec_lib::flash::abc::avm2::model::xml_avm2_item::XmlAvm2Item: Clone);
}
