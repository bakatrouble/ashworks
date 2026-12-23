// SPDX-License-Identifier: LGPL-3.0-or-later
//! `From` conversions into `GraphItem` (one per item type).

use crate::flash::abc::avm2::model::in_avm2_item::InAvm2Item as ModelInAvm2Item;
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
use crate::flash::abc::avm2::model::operations::instance_of_avm2_item::InstanceOfAvm2Item;
use crate::flash::abc::avm2::model::operations::is_type_avm2_item::IsTypeAvm2Item;
use crate::flash::abc::avm2::model::operations::le_avm2_item::LeAvm2Item;
use crate::flash::abc::avm2::model::operations::lshift_avm2_item::LShiftAvm2Item;
use crate::flash::abc::avm2::model::operations::lt_avm2_item::LtAvm2Item;
use crate::flash::abc::avm2::model::operations::modulo_avm2_item::ModuloAvm2Item;
use crate::flash::abc::avm2::model::operations::multiply_avm2_item::MultiplyAvm2Item;
use crate::flash::abc::avm2::model::operations::neg_avm2_item::NegAvm2Item;
use crate::flash::abc::avm2::model::operations::neq_avm2_item::NeqAvm2Item;
use crate::flash::action::model::clauses::interface_action_item::InterfaceActionItem;
use crate::flash::action::model::load_items::LoadMovieActionItem;
use crate::flash::action::model::load_items::LoadMovieNumActionItem;
use crate::flash::action::model::load_items::LoadVariablesActionItem;
use crate::flash::action::model::load_items::LoadVariablesNumActionItem;
use crate::flash::action::model::operations::arithmetic::LShiftActionItem;
use crate::flash::action::model::operations::arithmetic::ModuloActionItem;
use crate::flash::action::model::operations::arithmetic::MultiplyActionItem;
use crate::flash::action::model::operations::comparisons::NeqActionItem;
use crate::flash::action::model::operations::relational::LeActionItem;
use crate::flash::action::model::operations::relational::LtActionItem;
use crate::flash::action::model::operations::string_comparisons::InstanceOfActionItem;
use crate::flash::action::model::string_extract_action_item::MBStringExtractActionItem;
use crate::flash::action::model::type_of_action_item::MBStringLengthActionItem;
use crate::flash::action::model::unary_action_items::MBAsciiToCharActionItem;
use crate::flash::action::model::unary_action_items::MBCharToAsciiActionItem;
use crate::graph::mark_item::MarkItem;
use crate::graph::model::integer_value_item::IntegerValueItem;
use crate::graph::model::ir_only_item::IrOnlyItem;
use crate::graph::model::label_item::LabelItem;

use super::GraphItem;

impl From<InitVectorAvm2Item> for GraphItem {
    fn from(item: InitVectorAvm2Item) -> Self {
        Self::InitVectorAvm2Item(Box::new(item))
    }
}
impl From<Box<InitVectorAvm2Item>> for GraphItem {
    fn from(item: Box<InitVectorAvm2Item>) -> Self {
        Self::InitVectorAvm2Item(item)
    }
}
impl From<InstanceOfActionItem> for GraphItem {
    fn from(item: InstanceOfActionItem) -> Self {
        Self::InstanceOfActionItem(Box::new(item))
    }
}
impl From<Box<InstanceOfActionItem>> for GraphItem {
    fn from(item: Box<InstanceOfActionItem>) -> Self {
        Self::InstanceOfActionItem(item)
    }
}
impl From<InstanceOfAvm2Item> for GraphItem {
    fn from(item: InstanceOfAvm2Item) -> Self {
        Self::InstanceOfAvm2Item(Box::new(item))
    }
}
impl From<Box<InstanceOfAvm2Item>> for GraphItem {
    fn from(item: Box<InstanceOfAvm2Item>) -> Self {
        Self::InstanceOfAvm2Item(item)
    }
}
impl From<IntegerValueAvm2Item> for GraphItem {
    fn from(item: IntegerValueAvm2Item) -> Self {
        Self::IntegerValueAvm2Item(Box::new(item))
    }
}
impl From<Box<IntegerValueAvm2Item>> for GraphItem {
    fn from(item: Box<IntegerValueAvm2Item>) -> Self {
        Self::IntegerValueAvm2Item(item)
    }
}
impl From<IntegerValueItem> for GraphItem {
    fn from(item: IntegerValueItem) -> Self {
        Self::IntegerValueItem(Box::new(item))
    }
}
impl From<Box<IntegerValueItem>> for GraphItem {
    fn from(item: Box<IntegerValueItem>) -> Self {
        Self::IntegerValueItem(item)
    }
}
impl From<InterfaceActionItem> for GraphItem {
    fn from(item: InterfaceActionItem) -> Self {
        Self::InterfaceActionItem(Box::new(item))
    }
}
impl From<Box<InterfaceActionItem>> for GraphItem {
    fn from(item: Box<InterfaceActionItem>) -> Self {
        Self::InterfaceActionItem(item)
    }
}
impl From<InvalidAvm2Item> for GraphItem {
    fn from(item: InvalidAvm2Item) -> Self {
        Self::InvalidAvm2Item(Box::new(item))
    }
}
impl From<Box<InvalidAvm2Item>> for GraphItem {
    fn from(item: Box<InvalidAvm2Item>) -> Self {
        Self::InvalidAvm2Item(item)
    }
}
impl From<IrOnlyItem> for GraphItem {
    fn from(item: IrOnlyItem) -> Self {
        Self::IrOnlyItem(Box::new(item))
    }
}
impl From<Box<IrOnlyItem>> for GraphItem {
    fn from(item: Box<IrOnlyItem>) -> Self {
        Self::IrOnlyItem(item)
    }
}
impl From<IsTypeAvm2Item> for GraphItem {
    fn from(item: IsTypeAvm2Item) -> Self {
        Self::IsTypeAvm2Item(Box::new(item))
    }
}
impl From<Box<IsTypeAvm2Item>> for GraphItem {
    fn from(item: Box<IsTypeAvm2Item>) -> Self {
        Self::IsTypeAvm2Item(item)
    }
}
impl From<LShiftActionItem> for GraphItem {
    fn from(item: LShiftActionItem) -> Self {
        Self::LShiftActionItem(Box::new(item))
    }
}
impl From<Box<LShiftActionItem>> for GraphItem {
    fn from(item: Box<LShiftActionItem>) -> Self {
        Self::LShiftActionItem(item)
    }
}
impl From<LShiftAvm2Item> for GraphItem {
    fn from(item: LShiftAvm2Item) -> Self {
        Self::LShiftAvm2Item(Box::new(item))
    }
}
impl From<Box<LShiftAvm2Item>> for GraphItem {
    fn from(item: Box<LShiftAvm2Item>) -> Self {
        Self::LShiftAvm2Item(item)
    }
}
impl From<LabelItem> for GraphItem {
    fn from(item: LabelItem) -> Self {
        Self::LabelItem(Box::new(item))
    }
}
impl From<Box<LabelItem>> for GraphItem {
    fn from(item: Box<LabelItem>) -> Self {
        Self::LabelItem(item)
    }
}
impl From<LeActionItem> for GraphItem {
    fn from(item: LeActionItem) -> Self {
        Self::LeActionItem(Box::new(item))
    }
}
impl From<Box<LeActionItem>> for GraphItem {
    fn from(item: Box<LeActionItem>) -> Self {
        Self::LeActionItem(item)
    }
}
impl From<LeAvm2Item> for GraphItem {
    fn from(item: LeAvm2Item) -> Self {
        Self::LeAvm2Item(Box::new(item))
    }
}
impl From<Box<LeAvm2Item>> for GraphItem {
    fn from(item: Box<LeAvm2Item>) -> Self {
        Self::LeAvm2Item(item)
    }
}
impl From<LoadMovieActionItem> for GraphItem {
    fn from(item: LoadMovieActionItem) -> Self {
        Self::LoadMovieActionItem(Box::new(item))
    }
}
impl From<Box<LoadMovieActionItem>> for GraphItem {
    fn from(item: Box<LoadMovieActionItem>) -> Self {
        Self::LoadMovieActionItem(item)
    }
}
impl From<LoadMovieNumActionItem> for GraphItem {
    fn from(item: LoadMovieNumActionItem) -> Self {
        Self::LoadMovieNumActionItem(Box::new(item))
    }
}
impl From<Box<LoadMovieNumActionItem>> for GraphItem {
    fn from(item: Box<LoadMovieNumActionItem>) -> Self {
        Self::LoadMovieNumActionItem(item)
    }
}
impl From<LoadVariablesActionItem> for GraphItem {
    fn from(item: LoadVariablesActionItem) -> Self {
        Self::LoadVariablesActionItem(Box::new(item))
    }
}
impl From<Box<LoadVariablesActionItem>> for GraphItem {
    fn from(item: Box<LoadVariablesActionItem>) -> Self {
        Self::LoadVariablesActionItem(item)
    }
}
impl From<LoadVariablesNumActionItem> for GraphItem {
    fn from(item: LoadVariablesNumActionItem) -> Self {
        Self::LoadVariablesNumActionItem(Box::new(item))
    }
}
impl From<Box<LoadVariablesNumActionItem>> for GraphItem {
    fn from(item: Box<LoadVariablesNumActionItem>) -> Self {
        Self::LoadVariablesNumActionItem(item)
    }
}
impl From<LocalRegAvm2Item> for GraphItem {
    fn from(item: LocalRegAvm2Item) -> Self {
        Self::LocalRegAvm2Item(Box::new(item))
    }
}
impl From<Box<LocalRegAvm2Item>> for GraphItem {
    fn from(item: Box<LocalRegAvm2Item>) -> Self {
        Self::LocalRegAvm2Item(item)
    }
}
impl From<LtActionItem> for GraphItem {
    fn from(item: LtActionItem) -> Self {
        Self::LtActionItem(Box::new(item))
    }
}
impl From<Box<LtActionItem>> for GraphItem {
    fn from(item: Box<LtActionItem>) -> Self {
        Self::LtActionItem(item)
    }
}
impl From<LtAvm2Item> for GraphItem {
    fn from(item: LtAvm2Item) -> Self {
        Self::LtAvm2Item(Box::new(item))
    }
}
impl From<Box<LtAvm2Item>> for GraphItem {
    fn from(item: Box<LtAvm2Item>) -> Self {
        Self::LtAvm2Item(item)
    }
}
impl From<MBAsciiToCharActionItem> for GraphItem {
    fn from(item: MBAsciiToCharActionItem) -> Self {
        Self::MBAsciiToCharActionItem(Box::new(item))
    }
}
impl From<Box<MBAsciiToCharActionItem>> for GraphItem {
    fn from(item: Box<MBAsciiToCharActionItem>) -> Self {
        Self::MBAsciiToCharActionItem(item)
    }
}
impl From<MBCharToAsciiActionItem> for GraphItem {
    fn from(item: MBCharToAsciiActionItem) -> Self {
        Self::MBCharToAsciiActionItem(Box::new(item))
    }
}
impl From<Box<MBCharToAsciiActionItem>> for GraphItem {
    fn from(item: Box<MBCharToAsciiActionItem>) -> Self {
        Self::MBCharToAsciiActionItem(item)
    }
}
impl From<MBStringExtractActionItem> for GraphItem {
    fn from(item: MBStringExtractActionItem) -> Self {
        Self::MBStringExtractActionItem(Box::new(item))
    }
}
impl From<Box<MBStringExtractActionItem>> for GraphItem {
    fn from(item: Box<MBStringExtractActionItem>) -> Self {
        Self::MBStringExtractActionItem(item)
    }
}
impl From<MBStringLengthActionItem> for GraphItem {
    fn from(item: MBStringLengthActionItem) -> Self {
        Self::MBStringLengthActionItem(Box::new(item))
    }
}
impl From<Box<MBStringLengthActionItem>> for GraphItem {
    fn from(item: Box<MBStringLengthActionItem>) -> Self {
        Self::MBStringLengthActionItem(item)
    }
}
impl From<MarkItem> for GraphItem {
    fn from(item: MarkItem) -> Self {
        Self::MarkItem(Box::new(item))
    }
}
impl From<Box<MarkItem>> for GraphItem {
    fn from(item: Box<MarkItem>) -> Self {
        Self::MarkItem(item)
    }
}
impl From<ModelInAvm2Item> for GraphItem {
    fn from(item: ModelInAvm2Item) -> Self {
        Self::ModelInAvm2Item(Box::new(item))
    }
}
impl From<Box<ModelInAvm2Item>> for GraphItem {
    fn from(item: Box<ModelInAvm2Item>) -> Self {
        Self::ModelInAvm2Item(item)
    }
}
impl From<ModuloActionItem> for GraphItem {
    fn from(item: ModuloActionItem) -> Self {
        Self::ModuloActionItem(Box::new(item))
    }
}
impl From<Box<ModuloActionItem>> for GraphItem {
    fn from(item: Box<ModuloActionItem>) -> Self {
        Self::ModuloActionItem(item)
    }
}
impl From<ModuloAvm2Item> for GraphItem {
    fn from(item: ModuloAvm2Item) -> Self {
        Self::ModuloAvm2Item(Box::new(item))
    }
}
impl From<Box<ModuloAvm2Item>> for GraphItem {
    fn from(item: Box<ModuloAvm2Item>) -> Self {
        Self::ModuloAvm2Item(item)
    }
}
impl From<MultiplyActionItem> for GraphItem {
    fn from(item: MultiplyActionItem) -> Self {
        Self::MultiplyActionItem(Box::new(item))
    }
}
impl From<Box<MultiplyActionItem>> for GraphItem {
    fn from(item: Box<MultiplyActionItem>) -> Self {
        Self::MultiplyActionItem(item)
    }
}
impl From<MultiplyAvm2Item> for GraphItem {
    fn from(item: MultiplyAvm2Item) -> Self {
        Self::MultiplyAvm2Item(Box::new(item))
    }
}
impl From<Box<MultiplyAvm2Item>> for GraphItem {
    fn from(item: Box<MultiplyAvm2Item>) -> Self {
        Self::MultiplyAvm2Item(item)
    }
}
impl From<NameSpaceAvm2Item> for GraphItem {
    fn from(item: NameSpaceAvm2Item) -> Self {
        Self::NameSpaceAvm2Item(Box::new(item))
    }
}
impl From<Box<NameSpaceAvm2Item>> for GraphItem {
    fn from(item: Box<NameSpaceAvm2Item>) -> Self {
        Self::NameSpaceAvm2Item(item)
    }
}
impl From<NameValuePair> for GraphItem {
    fn from(item: NameValuePair) -> Self {
        Self::NameValuePair(Box::new(item))
    }
}
impl From<Box<NameValuePair>> for GraphItem {
    fn from(item: Box<NameValuePair>) -> Self {
        Self::NameValuePair(item)
    }
}
impl From<NanAvm2Item> for GraphItem {
    fn from(item: NanAvm2Item) -> Self {
        Self::NanAvm2Item(Box::new(item))
    }
}
impl From<Box<NanAvm2Item>> for GraphItem {
    fn from(item: Box<NanAvm2Item>) -> Self {
        Self::NanAvm2Item(item)
    }
}
impl From<NegAvm2Item> for GraphItem {
    fn from(item: NegAvm2Item) -> Self {
        Self::NegAvm2Item(Box::new(item))
    }
}
impl From<Box<NegAvm2Item>> for GraphItem {
    fn from(item: Box<NegAvm2Item>) -> Self {
        Self::NegAvm2Item(item)
    }
}
impl From<NeqActionItem> for GraphItem {
    fn from(item: NeqActionItem) -> Self {
        Self::NeqActionItem(Box::new(item))
    }
}
impl From<Box<NeqActionItem>> for GraphItem {
    fn from(item: Box<NeqActionItem>) -> Self {
        Self::NeqActionItem(item)
    }
}
impl From<NeqAvm2Item> for GraphItem {
    fn from(item: NeqAvm2Item) -> Self {
        Self::NeqAvm2Item(Box::new(item))
    }
}
impl From<Box<NeqAvm2Item>> for GraphItem {
    fn from(item: Box<NeqAvm2Item>) -> Self {
        Self::NeqAvm2Item(item)
    }
}
impl From<NewActivationAvm2Item> for GraphItem {
    fn from(item: NewActivationAvm2Item) -> Self {
        Self::NewActivationAvm2Item(Box::new(item))
    }
}
impl From<Box<NewActivationAvm2Item>> for GraphItem {
    fn from(item: Box<NewActivationAvm2Item>) -> Self {
        Self::NewActivationAvm2Item(item)
    }
}
impl From<NewArrayAvm2Item> for GraphItem {
    fn from(item: NewArrayAvm2Item) -> Self {
        Self::NewArrayAvm2Item(Box::new(item))
    }
}
impl From<Box<NewArrayAvm2Item>> for GraphItem {
    fn from(item: Box<NewArrayAvm2Item>) -> Self {
        Self::NewArrayAvm2Item(item)
    }
}
impl From<NewFunctionAvm2Item> for GraphItem {
    fn from(item: NewFunctionAvm2Item) -> Self {
        Self::NewFunctionAvm2Item(Box::new(item))
    }
}
impl From<Box<NewFunctionAvm2Item>> for GraphItem {
    fn from(item: Box<NewFunctionAvm2Item>) -> Self {
        Self::NewFunctionAvm2Item(item)
    }
}
