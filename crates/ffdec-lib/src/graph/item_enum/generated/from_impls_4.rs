// SPDX-License-Identifier: LGPL-3.0-or-later
//! `From` conversions into `GraphItem` (one per item type).

use crate::flash::abc::avm2::model::new_object_avm2_item::NewObjectAvm2Item;
use crate::flash::abc::avm2::model::next_name_avm2_item::NextNameAvm2Item;
use crate::flash::abc::avm2::model::next_value_avm2_item::NextValueAvm2Item;
use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use crate::flash::abc::avm2::model::null_coalesce_avm2_item::NullCoalesceAvm2Item;
use crate::flash::abc::avm2::model::operations::in_avm2_item::InAvm2Item as OperationsInAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_decrement_avm2_item::PreDecrementAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_increment_avm2_item::PreIncrementAvm2Item;
use crate::flash::abc::avm2::model::operations::rshift_avm2_item::RShiftAvm2Item;
use crate::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item;
use crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
use crate::flash::abc::avm2::model::reg_exp_avm2_item::RegExpAvm2Item;
use crate::flash::abc::avm2::model::return_value_avm2_item::ReturnValueAvm2Item;
use crate::flash::abc::avm2::model::return_void_avm2_item::ReturnVoidAvm2Item;
use crate::flash::action::model::exit_items::ReturnActionItem;
use crate::flash::action::model::literal_commands::NextFrameActionItem;
use crate::flash::action::model::literal_commands::PlayActionItem;
use crate::flash::action::model::literal_commands::PrevFrameActionItem;
use crate::flash::action::model::new_method_action_item::NewMethodActionItem;
use crate::flash::action::model::new_object_action_item::NewObjectActionItem;
use crate::flash::action::model::operand_items::RemoveSpriteActionItem;
use crate::flash::action::model::operations::arithmetic::OrActionItem;
use crate::flash::action::model::operations::arithmetic::RShiftActionItem;
use crate::flash::action::model::operations::pre_increment_action_item::PreDecrementActionItem;
use crate::flash::action::model::operations::pre_increment_action_item::PreIncrementActionItem;
use crate::flash::action::model::post_increment_action_item::PostDecrementActionItem;
use crate::flash::action::model::post_increment_action_item::PostIncrementActionItem;
use crate::flash::action::model::print_items::PrintActionItem;
use crate::flash::action::model::print_items::PrintAsBitmapActionItem;
use crate::flash::action::model::print_items::PrintAsBitmapNumActionItem;
use crate::flash::action::model::print_items::PrintNumActionItem;
use crate::flash::action::model::random_number_action_item::RandomNumberActionItem;
use crate::flash::action::model::strict_pop_items::PopActionItem;
use crate::graph::model::and_or_items::OrItem;
use crate::graph::model::not_item::NotItem;
use crate::graph::model::parenthesis_item::ParenthesisItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::script_end_item::ScriptEndItem;
use crate::graph::not_compile_time_item::NotCompileTimeItem;

use super::GraphItem;

impl From<NewMethodActionItem> for GraphItem {
    fn from(item: NewMethodActionItem) -> Self {
        Self::NewMethodActionItem(Box::new(item))
    }
}
impl From<Box<NewMethodActionItem>> for GraphItem {
    fn from(item: Box<NewMethodActionItem>) -> Self {
        Self::NewMethodActionItem(item)
    }
}
impl From<NewObjectActionItem> for GraphItem {
    fn from(item: NewObjectActionItem) -> Self {
        Self::NewObjectActionItem(Box::new(item))
    }
}
impl From<Box<NewObjectActionItem>> for GraphItem {
    fn from(item: Box<NewObjectActionItem>) -> Self {
        Self::NewObjectActionItem(item)
    }
}
impl From<NewObjectAvm2Item> for GraphItem {
    fn from(item: NewObjectAvm2Item) -> Self {
        Self::NewObjectAvm2Item(Box::new(item))
    }
}
impl From<Box<NewObjectAvm2Item>> for GraphItem {
    fn from(item: Box<NewObjectAvm2Item>) -> Self {
        Self::NewObjectAvm2Item(item)
    }
}
impl From<NextFrameActionItem> for GraphItem {
    fn from(item: NextFrameActionItem) -> Self {
        Self::NextFrameActionItem(Box::new(item))
    }
}
impl From<Box<NextFrameActionItem>> for GraphItem {
    fn from(item: Box<NextFrameActionItem>) -> Self {
        Self::NextFrameActionItem(item)
    }
}
impl From<NextNameAvm2Item> for GraphItem {
    fn from(item: NextNameAvm2Item) -> Self {
        Self::NextNameAvm2Item(Box::new(item))
    }
}
impl From<Box<NextNameAvm2Item>> for GraphItem {
    fn from(item: Box<NextNameAvm2Item>) -> Self {
        Self::NextNameAvm2Item(item)
    }
}
impl From<NextValueAvm2Item> for GraphItem {
    fn from(item: NextValueAvm2Item) -> Self {
        Self::NextValueAvm2Item(Box::new(item))
    }
}
impl From<Box<NextValueAvm2Item>> for GraphItem {
    fn from(item: Box<NextValueAvm2Item>) -> Self {
        Self::NextValueAvm2Item(item)
    }
}
impl From<NotCompileTimeItem> for GraphItem {
    fn from(item: NotCompileTimeItem) -> Self {
        Self::NotCompileTimeItem(Box::new(item))
    }
}
impl From<Box<NotCompileTimeItem>> for GraphItem {
    fn from(item: Box<NotCompileTimeItem>) -> Self {
        Self::NotCompileTimeItem(item)
    }
}
impl From<NotItem> for GraphItem {
    fn from(item: NotItem) -> Self {
        Self::NotItem(Box::new(item))
    }
}
impl From<Box<NotItem>> for GraphItem {
    fn from(item: Box<NotItem>) -> Self {
        Self::NotItem(item)
    }
}
impl From<NullAvm2Item> for GraphItem {
    fn from(item: NullAvm2Item) -> Self {
        Self::NullAvm2Item(Box::new(item))
    }
}
impl From<Box<NullAvm2Item>> for GraphItem {
    fn from(item: Box<NullAvm2Item>) -> Self {
        Self::NullAvm2Item(item)
    }
}
impl From<NullCoalesceAvm2Item> for GraphItem {
    fn from(item: NullCoalesceAvm2Item) -> Self {
        Self::NullCoalesceAvm2Item(Box::new(item))
    }
}
impl From<Box<NullCoalesceAvm2Item>> for GraphItem {
    fn from(item: Box<NullCoalesceAvm2Item>) -> Self {
        Self::NullCoalesceAvm2Item(item)
    }
}
impl From<OperationsInAvm2Item> for GraphItem {
    fn from(item: OperationsInAvm2Item) -> Self {
        Self::OperationsInAvm2Item(Box::new(item))
    }
}
impl From<Box<OperationsInAvm2Item>> for GraphItem {
    fn from(item: Box<OperationsInAvm2Item>) -> Self {
        Self::OperationsInAvm2Item(item)
    }
}
impl From<OrActionItem> for GraphItem {
    fn from(item: OrActionItem) -> Self {
        Self::OrActionItem(Box::new(item))
    }
}
impl From<Box<OrActionItem>> for GraphItem {
    fn from(item: Box<OrActionItem>) -> Self {
        Self::OrActionItem(item)
    }
}
impl From<OrItem> for GraphItem {
    fn from(item: OrItem) -> Self {
        Self::OrItem(Box::new(item))
    }
}
impl From<Box<OrItem>> for GraphItem {
    fn from(item: Box<OrItem>) -> Self {
        Self::OrItem(item)
    }
}
impl From<ParenthesisItem> for GraphItem {
    fn from(item: ParenthesisItem) -> Self {
        Self::ParenthesisItem(Box::new(item))
    }
}
impl From<Box<ParenthesisItem>> for GraphItem {
    fn from(item: Box<ParenthesisItem>) -> Self {
        Self::ParenthesisItem(item)
    }
}
impl From<PlayActionItem> for GraphItem {
    fn from(item: PlayActionItem) -> Self {
        Self::PlayActionItem(Box::new(item))
    }
}
impl From<Box<PlayActionItem>> for GraphItem {
    fn from(item: Box<PlayActionItem>) -> Self {
        Self::PlayActionItem(item)
    }
}
impl From<PopActionItem> for GraphItem {
    fn from(item: PopActionItem) -> Self {
        Self::PopActionItem(Box::new(item))
    }
}
impl From<Box<PopActionItem>> for GraphItem {
    fn from(item: Box<PopActionItem>) -> Self {
        Self::PopActionItem(item)
    }
}
impl From<PopItem> for GraphItem {
    fn from(item: PopItem) -> Self {
        Self::PopItem(Box::new(item))
    }
}
impl From<Box<PopItem>> for GraphItem {
    fn from(item: Box<PopItem>) -> Self {
        Self::PopItem(item)
    }
}
impl From<PostDecrementActionItem> for GraphItem {
    fn from(item: PostDecrementActionItem) -> Self {
        Self::PostDecrementActionItem(Box::new(item))
    }
}
impl From<Box<PostDecrementActionItem>> for GraphItem {
    fn from(item: Box<PostDecrementActionItem>) -> Self {
        Self::PostDecrementActionItem(item)
    }
}
impl From<PostDecrementAvm2Item> for GraphItem {
    fn from(item: PostDecrementAvm2Item) -> Self {
        Self::PostDecrementAvm2Item(Box::new(item))
    }
}
impl From<Box<PostDecrementAvm2Item>> for GraphItem {
    fn from(item: Box<PostDecrementAvm2Item>) -> Self {
        Self::PostDecrementAvm2Item(item)
    }
}
impl From<PostIncrementActionItem> for GraphItem {
    fn from(item: PostIncrementActionItem) -> Self {
        Self::PostIncrementActionItem(Box::new(item))
    }
}
impl From<Box<PostIncrementActionItem>> for GraphItem {
    fn from(item: Box<PostIncrementActionItem>) -> Self {
        Self::PostIncrementActionItem(item)
    }
}
impl From<PostIncrementAvm2Item> for GraphItem {
    fn from(item: PostIncrementAvm2Item) -> Self {
        Self::PostIncrementAvm2Item(Box::new(item))
    }
}
impl From<Box<PostIncrementAvm2Item>> for GraphItem {
    fn from(item: Box<PostIncrementAvm2Item>) -> Self {
        Self::PostIncrementAvm2Item(item)
    }
}
impl From<PreDecrementActionItem> for GraphItem {
    fn from(item: PreDecrementActionItem) -> Self {
        Self::PreDecrementActionItem(Box::new(item))
    }
}
impl From<Box<PreDecrementActionItem>> for GraphItem {
    fn from(item: Box<PreDecrementActionItem>) -> Self {
        Self::PreDecrementActionItem(item)
    }
}
impl From<PreDecrementAvm2Item> for GraphItem {
    fn from(item: PreDecrementAvm2Item) -> Self {
        Self::PreDecrementAvm2Item(Box::new(item))
    }
}
impl From<Box<PreDecrementAvm2Item>> for GraphItem {
    fn from(item: Box<PreDecrementAvm2Item>) -> Self {
        Self::PreDecrementAvm2Item(item)
    }
}
impl From<PreIncrementActionItem> for GraphItem {
    fn from(item: PreIncrementActionItem) -> Self {
        Self::PreIncrementActionItem(Box::new(item))
    }
}
impl From<Box<PreIncrementActionItem>> for GraphItem {
    fn from(item: Box<PreIncrementActionItem>) -> Self {
        Self::PreIncrementActionItem(item)
    }
}
impl From<PreIncrementAvm2Item> for GraphItem {
    fn from(item: PreIncrementAvm2Item) -> Self {
        Self::PreIncrementAvm2Item(Box::new(item))
    }
}
impl From<Box<PreIncrementAvm2Item>> for GraphItem {
    fn from(item: Box<PreIncrementAvm2Item>) -> Self {
        Self::PreIncrementAvm2Item(item)
    }
}
impl From<PrevFrameActionItem> for GraphItem {
    fn from(item: PrevFrameActionItem) -> Self {
        Self::PrevFrameActionItem(Box::new(item))
    }
}
impl From<Box<PrevFrameActionItem>> for GraphItem {
    fn from(item: Box<PrevFrameActionItem>) -> Self {
        Self::PrevFrameActionItem(item)
    }
}
impl From<PrintActionItem> for GraphItem {
    fn from(item: PrintActionItem) -> Self {
        Self::PrintActionItem(Box::new(item))
    }
}
impl From<Box<PrintActionItem>> for GraphItem {
    fn from(item: Box<PrintActionItem>) -> Self {
        Self::PrintActionItem(item)
    }
}
impl From<PrintAsBitmapActionItem> for GraphItem {
    fn from(item: PrintAsBitmapActionItem) -> Self {
        Self::PrintAsBitmapActionItem(Box::new(item))
    }
}
impl From<Box<PrintAsBitmapActionItem>> for GraphItem {
    fn from(item: Box<PrintAsBitmapActionItem>) -> Self {
        Self::PrintAsBitmapActionItem(item)
    }
}
impl From<PrintAsBitmapNumActionItem> for GraphItem {
    fn from(item: PrintAsBitmapNumActionItem) -> Self {
        Self::PrintAsBitmapNumActionItem(Box::new(item))
    }
}
impl From<Box<PrintAsBitmapNumActionItem>> for GraphItem {
    fn from(item: Box<PrintAsBitmapNumActionItem>) -> Self {
        Self::PrintAsBitmapNumActionItem(item)
    }
}
impl From<PrintNumActionItem> for GraphItem {
    fn from(item: PrintNumActionItem) -> Self {
        Self::PrintNumActionItem(Box::new(item))
    }
}
impl From<Box<PrintNumActionItem>> for GraphItem {
    fn from(item: Box<PrintNumActionItem>) -> Self {
        Self::PrintNumActionItem(item)
    }
}
impl From<PushItem> for GraphItem {
    fn from(item: PushItem) -> Self {
        Self::PushItem(Box::new(item))
    }
}
impl From<Box<PushItem>> for GraphItem {
    fn from(item: Box<PushItem>) -> Self {
        Self::PushItem(item)
    }
}
impl From<RShiftActionItem> for GraphItem {
    fn from(item: RShiftActionItem) -> Self {
        Self::RShiftActionItem(Box::new(item))
    }
}
impl From<Box<RShiftActionItem>> for GraphItem {
    fn from(item: Box<RShiftActionItem>) -> Self {
        Self::RShiftActionItem(item)
    }
}
impl From<RShiftAvm2Item> for GraphItem {
    fn from(item: RShiftAvm2Item) -> Self {
        Self::RShiftAvm2Item(Box::new(item))
    }
}
impl From<Box<RShiftAvm2Item>> for GraphItem {
    fn from(item: Box<RShiftAvm2Item>) -> Self {
        Self::RShiftAvm2Item(item)
    }
}
impl From<RandomNumberActionItem> for GraphItem {
    fn from(item: RandomNumberActionItem) -> Self {
        Self::RandomNumberActionItem(Box::new(item))
    }
}
impl From<Box<RandomNumberActionItem>> for GraphItem {
    fn from(item: Box<RandomNumberActionItem>) -> Self {
        Self::RandomNumberActionItem(item)
    }
}
impl From<RegExpAvm2Item> for GraphItem {
    fn from(item: RegExpAvm2Item) -> Self {
        Self::RegExpAvm2Item(Box::new(item))
    }
}
impl From<Box<RegExpAvm2Item>> for GraphItem {
    fn from(item: Box<RegExpAvm2Item>) -> Self {
        Self::RegExpAvm2Item(item)
    }
}
impl From<RemoveSpriteActionItem> for GraphItem {
    fn from(item: RemoveSpriteActionItem) -> Self {
        Self::RemoveSpriteActionItem(Box::new(item))
    }
}
impl From<Box<RemoveSpriteActionItem>> for GraphItem {
    fn from(item: Box<RemoveSpriteActionItem>) -> Self {
        Self::RemoveSpriteActionItem(item)
    }
}
impl From<ReturnActionItem> for GraphItem {
    fn from(item: ReturnActionItem) -> Self {
        Self::ReturnActionItem(Box::new(item))
    }
}
impl From<Box<ReturnActionItem>> for GraphItem {
    fn from(item: Box<ReturnActionItem>) -> Self {
        Self::ReturnActionItem(item)
    }
}
impl From<ReturnValueAvm2Item> for GraphItem {
    fn from(item: ReturnValueAvm2Item) -> Self {
        Self::ReturnValueAvm2Item(Box::new(item))
    }
}
impl From<Box<ReturnValueAvm2Item>> for GraphItem {
    fn from(item: Box<ReturnValueAvm2Item>) -> Self {
        Self::ReturnValueAvm2Item(item)
    }
}
impl From<ReturnVoidAvm2Item> for GraphItem {
    fn from(item: ReturnVoidAvm2Item) -> Self {
        Self::ReturnVoidAvm2Item(Box::new(item))
    }
}
impl From<Box<ReturnVoidAvm2Item>> for GraphItem {
    fn from(item: Box<ReturnVoidAvm2Item>) -> Self {
        Self::ReturnVoidAvm2Item(item)
    }
}
impl From<ScriptEndItem> for GraphItem {
    fn from(item: ScriptEndItem) -> Self {
        Self::ScriptEndItem(Box::new(item))
    }
}
impl From<Box<ScriptEndItem>> for GraphItem {
    fn from(item: Box<ScriptEndItem>) -> Self {
        Self::ScriptEndItem(item)
    }
}
