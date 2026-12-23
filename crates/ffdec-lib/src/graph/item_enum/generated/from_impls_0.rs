// SPDX-License-Identifier: LGPL-3.0-or-later
//! `From` conversions into `GraphItem` (one per item type).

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
use crate::flash::abc::avm2::model::coerce_avm2_item::CoerceAvm2Item;
use crate::flash::abc::avm2::model::construct_avm2_item::ConstructAvm2Item;
use crate::flash::abc::avm2::model::construct_prop_avm2_item::ConstructPropAvm2Item;
use crate::flash::abc::avm2::model::operations::add_avm2_item::AddAvm2Item;
use crate::flash::abc::avm2::model::operations::as_type_avm2_item::AsTypeAvm2Item;
use crate::flash::abc::avm2::model::operations::bit_and_avm2_item::BitAndAvm2Item;
use crate::flash::abc::avm2::model::operations::bit_not_avm2_item::BitNotAvm2Item;
use crate::flash::abc::avm2::model::operations::bit_or_avm2_item::BitOrAvm2Item;
use crate::flash::abc::avm2::model::operations::bit_xor_avm2_item::BitXorAvm2Item;
use crate::flash::action::model::call_function_action_item::CallFunctionActionItem;
use crate::flash::action::model::call_method_action_item::CallMethodActionItem;
use crate::flash::action::model::cast_op_action_item::CastOpActionItem;
use crate::flash::action::model::clauses::class_action_item::ClassActionItem;
use crate::flash::action::model::operand_items::CallActionItem;
use crate::flash::action::model::operations::add_action_item::AddActionItem;
use crate::flash::action::model::operations::arithmetic::AndActionItem;
use crate::flash::action::model::operations::bit_xor_action_item::BitXorActionItem;
use crate::flash::action::model::operations::bitwise::BitAndActionItem;
use crate::flash::action::model::operations::bitwise::BitOrActionItem;
use crate::flash::action::model::print_items::CloneSpriteActionItem;
use crate::flash::action::model::unary_action_items::AsciiToCharActionItem;
use crate::flash::action::model::unary_action_items::CharToAsciiActionItem;
use crate::graph::model::and_or_items::AndItem;
use crate::graph::model::any_item::AnyItem;
use crate::graph::model::binary_op_item::BinaryOpItemBase;
use crate::graph::model::block_item::BlockItem;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::comma_expression_item::CommaExpressionItem;
use crate::graph::model::comment_item::CommentItem;

use super::GraphItem;

impl From<AddActionItem> for GraphItem {
    fn from(item: AddActionItem) -> Self {
        Self::AddActionItem(Box::new(item))
    }
}
impl From<Box<AddActionItem>> for GraphItem {
    fn from(item: Box<AddActionItem>) -> Self {
        Self::AddActionItem(item)
    }
}
impl From<AddAvm2Item> for GraphItem {
    fn from(item: AddAvm2Item) -> Self {
        Self::AddAvm2Item(Box::new(item))
    }
}
impl From<Box<AddAvm2Item>> for GraphItem {
    fn from(item: Box<AddAvm2Item>) -> Self {
        Self::AddAvm2Item(item)
    }
}
impl From<AlchemyLoadAvm2Item> for GraphItem {
    fn from(item: AlchemyLoadAvm2Item) -> Self {
        Self::AlchemyLoadAvm2Item(Box::new(item))
    }
}
impl From<Box<AlchemyLoadAvm2Item>> for GraphItem {
    fn from(item: Box<AlchemyLoadAvm2Item>) -> Self {
        Self::AlchemyLoadAvm2Item(item)
    }
}
impl From<AlchemySignExtendAvm2Item> for GraphItem {
    fn from(item: AlchemySignExtendAvm2Item) -> Self {
        Self::AlchemySignExtendAvm2Item(Box::new(item))
    }
}
impl From<Box<AlchemySignExtendAvm2Item>> for GraphItem {
    fn from(item: Box<AlchemySignExtendAvm2Item>) -> Self {
        Self::AlchemySignExtendAvm2Item(item)
    }
}
impl From<AlchemyStoreAvm2Item> for GraphItem {
    fn from(item: AlchemyStoreAvm2Item) -> Self {
        Self::AlchemyStoreAvm2Item(Box::new(item))
    }
}
impl From<Box<AlchemyStoreAvm2Item>> for GraphItem {
    fn from(item: Box<AlchemyStoreAvm2Item>) -> Self {
        Self::AlchemyStoreAvm2Item(item)
    }
}
impl From<AndActionItem> for GraphItem {
    fn from(item: AndActionItem) -> Self {
        Self::AndActionItem(Box::new(item))
    }
}
impl From<Box<AndActionItem>> for GraphItem {
    fn from(item: Box<AndActionItem>) -> Self {
        Self::AndActionItem(item)
    }
}
impl From<AndItem> for GraphItem {
    fn from(item: AndItem) -> Self {
        Self::AndItem(Box::new(item))
    }
}
impl From<Box<AndItem>> for GraphItem {
    fn from(item: Box<AndItem>) -> Self {
        Self::AndItem(item)
    }
}
impl From<AnyItem> for GraphItem {
    fn from(item: AnyItem) -> Self {
        Self::AnyItem(Box::new(item))
    }
}
impl From<Box<AnyItem>> for GraphItem {
    fn from(item: Box<AnyItem>) -> Self {
        Self::AnyItem(item)
    }
}
impl From<ApplyTypeAvm2Item> for GraphItem {
    fn from(item: ApplyTypeAvm2Item) -> Self {
        Self::ApplyTypeAvm2Item(Box::new(item))
    }
}
impl From<Box<ApplyTypeAvm2Item>> for GraphItem {
    fn from(item: Box<ApplyTypeAvm2Item>) -> Self {
        Self::ApplyTypeAvm2Item(item)
    }
}
impl From<AsTypeAvm2Item> for GraphItem {
    fn from(item: AsTypeAvm2Item) -> Self {
        Self::AsTypeAvm2Item(Box::new(item))
    }
}
impl From<Box<AsTypeAvm2Item>> for GraphItem {
    fn from(item: Box<AsTypeAvm2Item>) -> Self {
        Self::AsTypeAvm2Item(item)
    }
}
impl From<AsciiToCharActionItem> for GraphItem {
    fn from(item: AsciiToCharActionItem) -> Self {
        Self::AsciiToCharActionItem(Box::new(item))
    }
}
impl From<Box<AsciiToCharActionItem>> for GraphItem {
    fn from(item: Box<AsciiToCharActionItem>) -> Self {
        Self::AsciiToCharActionItem(item)
    }
}
impl From<BinaryOpItemBase> for GraphItem {
    fn from(item: BinaryOpItemBase) -> Self {
        Self::BinaryOpItemBase(Box::new(item))
    }
}
impl From<Box<BinaryOpItemBase>> for GraphItem {
    fn from(item: Box<BinaryOpItemBase>) -> Self {
        Self::BinaryOpItemBase(item)
    }
}
impl From<BitAndActionItem> for GraphItem {
    fn from(item: BitAndActionItem) -> Self {
        Self::BitAndActionItem(Box::new(item))
    }
}
impl From<Box<BitAndActionItem>> for GraphItem {
    fn from(item: Box<BitAndActionItem>) -> Self {
        Self::BitAndActionItem(item)
    }
}
impl From<BitAndAvm2Item> for GraphItem {
    fn from(item: BitAndAvm2Item) -> Self {
        Self::BitAndAvm2Item(Box::new(item))
    }
}
impl From<Box<BitAndAvm2Item>> for GraphItem {
    fn from(item: Box<BitAndAvm2Item>) -> Self {
        Self::BitAndAvm2Item(item)
    }
}
impl From<BitNotAvm2Item> for GraphItem {
    fn from(item: BitNotAvm2Item) -> Self {
        Self::BitNotAvm2Item(Box::new(item))
    }
}
impl From<Box<BitNotAvm2Item>> for GraphItem {
    fn from(item: Box<BitNotAvm2Item>) -> Self {
        Self::BitNotAvm2Item(item)
    }
}
impl From<BitOrActionItem> for GraphItem {
    fn from(item: BitOrActionItem) -> Self {
        Self::BitOrActionItem(Box::new(item))
    }
}
impl From<Box<BitOrActionItem>> for GraphItem {
    fn from(item: Box<BitOrActionItem>) -> Self {
        Self::BitOrActionItem(item)
    }
}
impl From<BitOrAvm2Item> for GraphItem {
    fn from(item: BitOrAvm2Item) -> Self {
        Self::BitOrAvm2Item(Box::new(item))
    }
}
impl From<Box<BitOrAvm2Item>> for GraphItem {
    fn from(item: Box<BitOrAvm2Item>) -> Self {
        Self::BitOrAvm2Item(item)
    }
}
impl From<BitXorActionItem> for GraphItem {
    fn from(item: BitXorActionItem) -> Self {
        Self::BitXorActionItem(Box::new(item))
    }
}
impl From<Box<BitXorActionItem>> for GraphItem {
    fn from(item: Box<BitXorActionItem>) -> Self {
        Self::BitXorActionItem(item)
    }
}
impl From<BitXorAvm2Item> for GraphItem {
    fn from(item: BitXorAvm2Item) -> Self {
        Self::BitXorAvm2Item(Box::new(item))
    }
}
impl From<Box<BitXorAvm2Item>> for GraphItem {
    fn from(item: Box<BitXorAvm2Item>) -> Self {
        Self::BitXorAvm2Item(item)
    }
}
impl From<BlockItem> for GraphItem {
    fn from(item: BlockItem) -> Self {
        Self::BlockItem(Box::new(item))
    }
}
impl From<Box<BlockItem>> for GraphItem {
    fn from(item: Box<BlockItem>) -> Self {
        Self::BlockItem(item)
    }
}
impl From<BooleanAvm2Item> for GraphItem {
    fn from(item: BooleanAvm2Item) -> Self {
        Self::BooleanAvm2Item(Box::new(item))
    }
}
impl From<Box<BooleanAvm2Item>> for GraphItem {
    fn from(item: Box<BooleanAvm2Item>) -> Self {
        Self::BooleanAvm2Item(item)
    }
}
impl From<BreakItem> for GraphItem {
    fn from(item: BreakItem) -> Self {
        Self::BreakItem(Box::new(item))
    }
}
impl From<Box<BreakItem>> for GraphItem {
    fn from(item: Box<BreakItem>) -> Self {
        Self::BreakItem(item)
    }
}
impl From<CallActionItem> for GraphItem {
    fn from(item: CallActionItem) -> Self {
        Self::CallActionItem(Box::new(item))
    }
}
impl From<Box<CallActionItem>> for GraphItem {
    fn from(item: Box<CallActionItem>) -> Self {
        Self::CallActionItem(item)
    }
}
impl From<CallAvm2Item> for GraphItem {
    fn from(item: CallAvm2Item) -> Self {
        Self::CallAvm2Item(Box::new(item))
    }
}
impl From<Box<CallAvm2Item>> for GraphItem {
    fn from(item: Box<CallAvm2Item>) -> Self {
        Self::CallAvm2Item(item)
    }
}
impl From<CallFunctionActionItem> for GraphItem {
    fn from(item: CallFunctionActionItem) -> Self {
        Self::CallFunctionActionItem(Box::new(item))
    }
}
impl From<Box<CallFunctionActionItem>> for GraphItem {
    fn from(item: Box<CallFunctionActionItem>) -> Self {
        Self::CallFunctionActionItem(item)
    }
}
impl From<CallMethodActionItem> for GraphItem {
    fn from(item: CallMethodActionItem) -> Self {
        Self::CallMethodActionItem(Box::new(item))
    }
}
impl From<Box<CallMethodActionItem>> for GraphItem {
    fn from(item: Box<CallMethodActionItem>) -> Self {
        Self::CallMethodActionItem(item)
    }
}
impl From<CallMethodAvm2Item> for GraphItem {
    fn from(item: CallMethodAvm2Item) -> Self {
        Self::CallMethodAvm2Item(Box::new(item))
    }
}
impl From<Box<CallMethodAvm2Item>> for GraphItem {
    fn from(item: Box<CallMethodAvm2Item>) -> Self {
        Self::CallMethodAvm2Item(item)
    }
}
impl From<CallPropertyAvm2Item> for GraphItem {
    fn from(item: CallPropertyAvm2Item) -> Self {
        Self::CallPropertyAvm2Item(Box::new(item))
    }
}
impl From<Box<CallPropertyAvm2Item>> for GraphItem {
    fn from(item: Box<CallPropertyAvm2Item>) -> Self {
        Self::CallPropertyAvm2Item(item)
    }
}
impl From<CallStaticAvm2Item> for GraphItem {
    fn from(item: CallStaticAvm2Item) -> Self {
        Self::CallStaticAvm2Item(Box::new(item))
    }
}
impl From<Box<CallStaticAvm2Item>> for GraphItem {
    fn from(item: Box<CallStaticAvm2Item>) -> Self {
        Self::CallStaticAvm2Item(item)
    }
}
impl From<CallSuperAvm2Item> for GraphItem {
    fn from(item: CallSuperAvm2Item) -> Self {
        Self::CallSuperAvm2Item(Box::new(item))
    }
}
impl From<Box<CallSuperAvm2Item>> for GraphItem {
    fn from(item: Box<CallSuperAvm2Item>) -> Self {
        Self::CallSuperAvm2Item(item)
    }
}
impl From<CastOpActionItem> for GraphItem {
    fn from(item: CastOpActionItem) -> Self {
        Self::CastOpActionItem(Box::new(item))
    }
}
impl From<Box<CastOpActionItem>> for GraphItem {
    fn from(item: Box<CastOpActionItem>) -> Self {
        Self::CastOpActionItem(item)
    }
}
impl From<CharToAsciiActionItem> for GraphItem {
    fn from(item: CharToAsciiActionItem) -> Self {
        Self::CharToAsciiActionItem(Box::new(item))
    }
}
impl From<Box<CharToAsciiActionItem>> for GraphItem {
    fn from(item: Box<CharToAsciiActionItem>) -> Self {
        Self::CharToAsciiActionItem(item)
    }
}
impl From<ClassActionItem> for GraphItem {
    fn from(item: ClassActionItem) -> Self {
        Self::ClassActionItem(Box::new(item))
    }
}
impl From<Box<ClassActionItem>> for GraphItem {
    fn from(item: Box<ClassActionItem>) -> Self {
        Self::ClassActionItem(item)
    }
}
impl From<ClassAvm2Item> for GraphItem {
    fn from(item: ClassAvm2Item) -> Self {
        Self::ClassAvm2Item(Box::new(item))
    }
}
impl From<Box<ClassAvm2Item>> for GraphItem {
    fn from(item: Box<ClassAvm2Item>) -> Self {
        Self::ClassAvm2Item(item)
    }
}
impl From<CloneSpriteActionItem> for GraphItem {
    fn from(item: CloneSpriteActionItem) -> Self {
        Self::CloneSpriteActionItem(Box::new(item))
    }
}
impl From<Box<CloneSpriteActionItem>> for GraphItem {
    fn from(item: Box<CloneSpriteActionItem>) -> Self {
        Self::CloneSpriteActionItem(item)
    }
}
impl From<CoerceAvm2Item> for GraphItem {
    fn from(item: CoerceAvm2Item) -> Self {
        Self::CoerceAvm2Item(Box::new(item))
    }
}
impl From<Box<CoerceAvm2Item>> for GraphItem {
    fn from(item: Box<CoerceAvm2Item>) -> Self {
        Self::CoerceAvm2Item(item)
    }
}
impl From<CommaExpressionItem> for GraphItem {
    fn from(item: CommaExpressionItem) -> Self {
        Self::CommaExpressionItem(Box::new(item))
    }
}
impl From<Box<CommaExpressionItem>> for GraphItem {
    fn from(item: Box<CommaExpressionItem>) -> Self {
        Self::CommaExpressionItem(item)
    }
}
impl From<CommentItem> for GraphItem {
    fn from(item: CommentItem) -> Self {
        Self::CommentItem(Box::new(item))
    }
}
impl From<Box<CommentItem>> for GraphItem {
    fn from(item: Box<CommentItem>) -> Self {
        Self::CommentItem(item)
    }
}
impl From<ConstructAvm2Item> for GraphItem {
    fn from(item: ConstructAvm2Item) -> Self {
        Self::ConstructAvm2Item(Box::new(item))
    }
}
impl From<Box<ConstructAvm2Item>> for GraphItem {
    fn from(item: Box<ConstructAvm2Item>) -> Self {
        Self::ConstructAvm2Item(item)
    }
}
impl From<ConstructPropAvm2Item> for GraphItem {
    fn from(item: ConstructPropAvm2Item) -> Self {
        Self::ConstructPropAvm2Item(Box::new(item))
    }
}
impl From<Box<ConstructPropAvm2Item>> for GraphItem {
    fn from(item: Box<ConstructPropAvm2Item>) -> Self {
        Self::ConstructPropAvm2Item(item)
    }
}
