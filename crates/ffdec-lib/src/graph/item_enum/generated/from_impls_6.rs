// SPDX-License-Identifier: LGPL-3.0-or-later
//! `From` conversions into `GraphItem` (one per item type).

use crate::flash::abc::avm2::model::clauses::try_avm2_item::TryAvm2Item;
use crate::flash::abc::avm2::model::operations::type_of_avm2_item::TypeOfAvm2Item;
use crate::flash::abc::avm2::model::operations::un_plus_avm2_item::UnPlusAvm2Item;
use crate::flash::abc::avm2::model::operations::urshift_avm2_item::URShiftAvm2Item;
use crate::flash::abc::avm2::model::this_avm2_item::ThisAvm2Item;
use crate::flash::abc::avm2::model::throw_avm2_item::ThrowAvm2Item;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::flash::abc::avm2::model::unparsed_avm2_item::UnparsedAvm2Item;
use crate::flash::abc::avm2::model::with_avm2_item::WithAvm2Item;
use crate::flash::abc::avm2::model::with_end_avm2_item::WithEndAvm2Item;
use crate::flash::abc::avm2::model::with_object_avm2_item::WithObjectAvm2Item;
use crate::flash::abc::avm2::model::xml_avm2_item::XmlAvm2Item;
use crate::flash::action::model::clauses::try_action_item::TryActionItem;
use crate::flash::action::model::clauses::with_action_item::WithActionItem;
use crate::flash::action::model::exit_items::ThrowActionItem;
use crate::flash::action::model::literal_commands::ToggleHighQualityActionItem;
use crate::flash::action::model::operand_items::TraceActionItem;
use crate::flash::action::model::operations::arithmetic::URShiftActionItem;
use crate::flash::action::model::profile::castlecrashers::ToBooleanActionItem;
use crate::flash::action::model::temporary_register_mark::TemporaryRegisterMark;
use crate::flash::action::model::type_of_action_item::TypeOfActionItem;
use crate::flash::action::model::unary_action_items::ToIntegerActionItem;
use crate::flash::action::model::unary_action_items::ToNumberActionItem;
use crate::flash::action::model::unary_action_items::ToStringActionItem;
use crate::flash::action::model::unload_items::UnLoadMovieActionItem;
use crate::flash::action::model::unload_items::UnLoadMovieNumActionItem;
use crate::flash::action::model::unresolved_constant_action_item::UnresolvedConstantActionItem;
use crate::flash::action::model::unsupported_action_item::UnsupportedActionItem;
use crate::flash::action::parser::script::variable_action_item::VariableActionItem;
use crate::graph::model::ternar_op_item::TernarOpItem;
use crate::graph::model::true_item::TrueItem;
use crate::graph::model::unary_op_item::UnaryOpItemBase;
use crate::graph::model::unbounded_type_item::UnboundedTypeItem;
use crate::graph::model::universal_loop_item::UniversalLoopItem;
use crate::graph::model::while_item::WhileItem;
use crate::graph::type_function_item::TypeFunctionItem;
use crate::graph::type_item::TypeItem;

use super::GraphItem;

impl From<TemporaryRegisterMark> for GraphItem {
    fn from(item: TemporaryRegisterMark) -> Self {
        Self::TemporaryRegisterMark(Box::new(item))
    }
}
impl From<Box<TemporaryRegisterMark>> for GraphItem {
    fn from(item: Box<TemporaryRegisterMark>) -> Self {
        Self::TemporaryRegisterMark(item)
    }
}
impl From<TernarOpItem> for GraphItem {
    fn from(item: TernarOpItem) -> Self {
        Self::TernarOpItem(Box::new(item))
    }
}
impl From<Box<TernarOpItem>> for GraphItem {
    fn from(item: Box<TernarOpItem>) -> Self {
        Self::TernarOpItem(item)
    }
}
impl From<ThisAvm2Item> for GraphItem {
    fn from(item: ThisAvm2Item) -> Self {
        Self::ThisAvm2Item(Box::new(item))
    }
}
impl From<Box<ThisAvm2Item>> for GraphItem {
    fn from(item: Box<ThisAvm2Item>) -> Self {
        Self::ThisAvm2Item(item)
    }
}
impl From<ThrowActionItem> for GraphItem {
    fn from(item: ThrowActionItem) -> Self {
        Self::ThrowActionItem(Box::new(item))
    }
}
impl From<Box<ThrowActionItem>> for GraphItem {
    fn from(item: Box<ThrowActionItem>) -> Self {
        Self::ThrowActionItem(item)
    }
}
impl From<ThrowAvm2Item> for GraphItem {
    fn from(item: ThrowAvm2Item) -> Self {
        Self::ThrowAvm2Item(Box::new(item))
    }
}
impl From<Box<ThrowAvm2Item>> for GraphItem {
    fn from(item: Box<ThrowAvm2Item>) -> Self {
        Self::ThrowAvm2Item(item)
    }
}
impl From<ToBooleanActionItem> for GraphItem {
    fn from(item: ToBooleanActionItem) -> Self {
        Self::ToBooleanActionItem(Box::new(item))
    }
}
impl From<Box<ToBooleanActionItem>> for GraphItem {
    fn from(item: Box<ToBooleanActionItem>) -> Self {
        Self::ToBooleanActionItem(item)
    }
}
impl From<ToIntegerActionItem> for GraphItem {
    fn from(item: ToIntegerActionItem) -> Self {
        Self::ToIntegerActionItem(Box::new(item))
    }
}
impl From<Box<ToIntegerActionItem>> for GraphItem {
    fn from(item: Box<ToIntegerActionItem>) -> Self {
        Self::ToIntegerActionItem(item)
    }
}
impl From<ToNumberActionItem> for GraphItem {
    fn from(item: ToNumberActionItem) -> Self {
        Self::ToNumberActionItem(Box::new(item))
    }
}
impl From<Box<ToNumberActionItem>> for GraphItem {
    fn from(item: Box<ToNumberActionItem>) -> Self {
        Self::ToNumberActionItem(item)
    }
}
impl From<ToStringActionItem> for GraphItem {
    fn from(item: ToStringActionItem) -> Self {
        Self::ToStringActionItem(Box::new(item))
    }
}
impl From<Box<ToStringActionItem>> for GraphItem {
    fn from(item: Box<ToStringActionItem>) -> Self {
        Self::ToStringActionItem(item)
    }
}
impl From<ToggleHighQualityActionItem> for GraphItem {
    fn from(item: ToggleHighQualityActionItem) -> Self {
        Self::ToggleHighQualityActionItem(Box::new(item))
    }
}
impl From<Box<ToggleHighQualityActionItem>> for GraphItem {
    fn from(item: Box<ToggleHighQualityActionItem>) -> Self {
        Self::ToggleHighQualityActionItem(item)
    }
}
impl From<TraceActionItem> for GraphItem {
    fn from(item: TraceActionItem) -> Self {
        Self::TraceActionItem(Box::new(item))
    }
}
impl From<Box<TraceActionItem>> for GraphItem {
    fn from(item: Box<TraceActionItem>) -> Self {
        Self::TraceActionItem(item)
    }
}
impl From<TrueItem> for GraphItem {
    fn from(item: TrueItem) -> Self {
        Self::TrueItem(Box::new(item))
    }
}
impl From<Box<TrueItem>> for GraphItem {
    fn from(item: Box<TrueItem>) -> Self {
        Self::TrueItem(item)
    }
}
impl From<TryActionItem> for GraphItem {
    fn from(item: TryActionItem) -> Self {
        Self::TryActionItem(Box::new(item))
    }
}
impl From<Box<TryActionItem>> for GraphItem {
    fn from(item: Box<TryActionItem>) -> Self {
        Self::TryActionItem(item)
    }
}
impl From<TryAvm2Item> for GraphItem {
    fn from(item: TryAvm2Item) -> Self {
        Self::TryAvm2Item(Box::new(item))
    }
}
impl From<Box<TryAvm2Item>> for GraphItem {
    fn from(item: Box<TryAvm2Item>) -> Self {
        Self::TryAvm2Item(item)
    }
}
impl From<TypeFunctionItem> for GraphItem {
    fn from(item: TypeFunctionItem) -> Self {
        Self::TypeFunctionItem(Box::new(item))
    }
}
impl From<Box<TypeFunctionItem>> for GraphItem {
    fn from(item: Box<TypeFunctionItem>) -> Self {
        Self::TypeFunctionItem(item)
    }
}
impl From<TypeItem> for GraphItem {
    fn from(item: TypeItem) -> Self {
        Self::TypeItem(Box::new(item))
    }
}
impl From<Box<TypeItem>> for GraphItem {
    fn from(item: Box<TypeItem>) -> Self {
        Self::TypeItem(item)
    }
}
impl From<TypeOfActionItem> for GraphItem {
    fn from(item: TypeOfActionItem) -> Self {
        Self::TypeOfActionItem(Box::new(item))
    }
}
impl From<Box<TypeOfActionItem>> for GraphItem {
    fn from(item: Box<TypeOfActionItem>) -> Self {
        Self::TypeOfActionItem(item)
    }
}
impl From<TypeOfAvm2Item> for GraphItem {
    fn from(item: TypeOfAvm2Item) -> Self {
        Self::TypeOfAvm2Item(Box::new(item))
    }
}
impl From<Box<TypeOfAvm2Item>> for GraphItem {
    fn from(item: Box<TypeOfAvm2Item>) -> Self {
        Self::TypeOfAvm2Item(item)
    }
}
impl From<URShiftActionItem> for GraphItem {
    fn from(item: URShiftActionItem) -> Self {
        Self::URShiftActionItem(Box::new(item))
    }
}
impl From<Box<URShiftActionItem>> for GraphItem {
    fn from(item: Box<URShiftActionItem>) -> Self {
        Self::URShiftActionItem(item)
    }
}
impl From<URShiftAvm2Item> for GraphItem {
    fn from(item: URShiftAvm2Item) -> Self {
        Self::URShiftAvm2Item(Box::new(item))
    }
}
impl From<Box<URShiftAvm2Item>> for GraphItem {
    fn from(item: Box<URShiftAvm2Item>) -> Self {
        Self::URShiftAvm2Item(item)
    }
}
impl From<UnLoadMovieActionItem> for GraphItem {
    fn from(item: UnLoadMovieActionItem) -> Self {
        Self::UnLoadMovieActionItem(Box::new(item))
    }
}
impl From<Box<UnLoadMovieActionItem>> for GraphItem {
    fn from(item: Box<UnLoadMovieActionItem>) -> Self {
        Self::UnLoadMovieActionItem(item)
    }
}
impl From<UnLoadMovieNumActionItem> for GraphItem {
    fn from(item: UnLoadMovieNumActionItem) -> Self {
        Self::UnLoadMovieNumActionItem(Box::new(item))
    }
}
impl From<Box<UnLoadMovieNumActionItem>> for GraphItem {
    fn from(item: Box<UnLoadMovieNumActionItem>) -> Self {
        Self::UnLoadMovieNumActionItem(item)
    }
}
impl From<UnPlusAvm2Item> for GraphItem {
    fn from(item: UnPlusAvm2Item) -> Self {
        Self::UnPlusAvm2Item(Box::new(item))
    }
}
impl From<Box<UnPlusAvm2Item>> for GraphItem {
    fn from(item: Box<UnPlusAvm2Item>) -> Self {
        Self::UnPlusAvm2Item(item)
    }
}
impl From<UnaryOpItemBase> for GraphItem {
    fn from(item: UnaryOpItemBase) -> Self {
        Self::UnaryOpItemBase(Box::new(item))
    }
}
impl From<Box<UnaryOpItemBase>> for GraphItem {
    fn from(item: Box<UnaryOpItemBase>) -> Self {
        Self::UnaryOpItemBase(item)
    }
}
impl From<UnboundedTypeItem> for GraphItem {
    fn from(item: UnboundedTypeItem) -> Self {
        Self::UnboundedTypeItem(Box::new(item))
    }
}
impl From<Box<UnboundedTypeItem>> for GraphItem {
    fn from(item: Box<UnboundedTypeItem>) -> Self {
        Self::UnboundedTypeItem(item)
    }
}
impl From<UndefinedAvm2Item> for GraphItem {
    fn from(item: UndefinedAvm2Item) -> Self {
        Self::UndefinedAvm2Item(Box::new(item))
    }
}
impl From<Box<UndefinedAvm2Item>> for GraphItem {
    fn from(item: Box<UndefinedAvm2Item>) -> Self {
        Self::UndefinedAvm2Item(item)
    }
}
impl From<UniversalLoopItem> for GraphItem {
    fn from(item: UniversalLoopItem) -> Self {
        Self::UniversalLoopItem(Box::new(item))
    }
}
impl From<Box<UniversalLoopItem>> for GraphItem {
    fn from(item: Box<UniversalLoopItem>) -> Self {
        Self::UniversalLoopItem(item)
    }
}
impl From<UnparsedAvm2Item> for GraphItem {
    fn from(item: UnparsedAvm2Item) -> Self {
        Self::UnparsedAvm2Item(Box::new(item))
    }
}
impl From<Box<UnparsedAvm2Item>> for GraphItem {
    fn from(item: Box<UnparsedAvm2Item>) -> Self {
        Self::UnparsedAvm2Item(item)
    }
}
impl From<UnresolvedConstantActionItem> for GraphItem {
    fn from(item: UnresolvedConstantActionItem) -> Self {
        Self::UnresolvedConstantActionItem(Box::new(item))
    }
}
impl From<Box<UnresolvedConstantActionItem>> for GraphItem {
    fn from(item: Box<UnresolvedConstantActionItem>) -> Self {
        Self::UnresolvedConstantActionItem(item)
    }
}
impl From<UnsupportedActionItem> for GraphItem {
    fn from(item: UnsupportedActionItem) -> Self {
        Self::UnsupportedActionItem(Box::new(item))
    }
}
impl From<Box<UnsupportedActionItem>> for GraphItem {
    fn from(item: Box<UnsupportedActionItem>) -> Self {
        Self::UnsupportedActionItem(item)
    }
}
impl From<VariableActionItem> for GraphItem {
    fn from(item: VariableActionItem) -> Self {
        Self::VariableActionItem(Box::new(item))
    }
}
impl From<Box<VariableActionItem>> for GraphItem {
    fn from(item: Box<VariableActionItem>) -> Self {
        Self::VariableActionItem(item)
    }
}
impl From<WhileItem> for GraphItem {
    fn from(item: WhileItem) -> Self {
        Self::WhileItem(Box::new(item))
    }
}
impl From<Box<WhileItem>> for GraphItem {
    fn from(item: Box<WhileItem>) -> Self {
        Self::WhileItem(item)
    }
}
impl From<WithActionItem> for GraphItem {
    fn from(item: WithActionItem) -> Self {
        Self::WithActionItem(Box::new(item))
    }
}
impl From<Box<WithActionItem>> for GraphItem {
    fn from(item: Box<WithActionItem>) -> Self {
        Self::WithActionItem(item)
    }
}
impl From<WithAvm2Item> for GraphItem {
    fn from(item: WithAvm2Item) -> Self {
        Self::WithAvm2Item(Box::new(item))
    }
}
impl From<Box<WithAvm2Item>> for GraphItem {
    fn from(item: Box<WithAvm2Item>) -> Self {
        Self::WithAvm2Item(item)
    }
}
impl From<WithEndAvm2Item> for GraphItem {
    fn from(item: WithEndAvm2Item) -> Self {
        Self::WithEndAvm2Item(Box::new(item))
    }
}
impl From<Box<WithEndAvm2Item>> for GraphItem {
    fn from(item: Box<WithEndAvm2Item>) -> Self {
        Self::WithEndAvm2Item(item)
    }
}
impl From<WithObjectAvm2Item> for GraphItem {
    fn from(item: WithObjectAvm2Item) -> Self {
        Self::WithObjectAvm2Item(Box::new(item))
    }
}
impl From<Box<WithObjectAvm2Item>> for GraphItem {
    fn from(item: Box<WithObjectAvm2Item>) -> Self {
        Self::WithObjectAvm2Item(item)
    }
}
impl From<XmlAvm2Item> for GraphItem {
    fn from(item: XmlAvm2Item) -> Self {
        Self::XmlAvm2Item(Box::new(item))
    }
}
impl From<Box<XmlAvm2Item>> for GraphItem {
    fn from(item: Box<XmlAvm2Item>) -> Self {
        Self::XmlAvm2Item(item)
    }
}
