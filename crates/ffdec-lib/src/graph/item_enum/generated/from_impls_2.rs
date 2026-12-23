// SPDX-License-Identifier: LGPL-3.0-or-later
//! `From` conversions into `GraphItem` (one per item type).

use crate::flash::abc::avm2::model::clauses::for_each_in_avm2_item::ForEachInAvm2Item;
use crate::flash::abc::avm2::model::clauses::for_in_avm2_item::ForInAvm2Item;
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
use crate::flash::abc::avm2::model::inc_local_avm2_item::IncLocalAvm2Item;
use crate::flash::abc::avm2::model::increment_avm2_item::IncrementAvm2Item;
use crate::flash::abc::avm2::model::init_property_avm2_item::InitPropertyAvm2Item;
use crate::flash::abc::avm2::model::operations::ge_avm2_item::GeAvm2Item;
use crate::flash::abc::avm2::model::operations::gt_avm2_item::GtAvm2Item;
use crate::flash::action::model::clauses::for_in_action_item::ForInActionItem;
use crate::flash::action::model::clauses::if_frame_loaded_action_item::IfFrameLoadedActionItem;
use crate::flash::action::model::extends_implements_items::ImplementsOpActionItem;
use crate::flash::action::model::function_action_item::FunctionActionItem;
use crate::flash::action::model::get_member_action_item::GetMemberActionItem;
use crate::flash::action::model::get_property_action_item::GetPropertyActionItem;
use crate::flash::action::model::get_variable_action_item::GetVariableActionItem;
use crate::flash::action::model::goto_frame2_action_item::GotoFrame2ActionItem;
use crate::flash::action::model::increment_action_item::IncrementActionItem;
use crate::flash::action::model::init_array_action_item::InitArrayActionItem;
use crate::flash::action::model::init_object_action_item::InitObjectActionItem;
use crate::flash::action::model::load_items::GetURL2ActionItem;
use crate::flash::action::model::operations::relational::GeActionItem;
use crate::flash::action::model::operations::relational::GtActionItem;
use crate::flash::action::model::operations::string_comparisons::InActionItem;
use crate::flash::action::model::string_items::GetURLActionItem;
use crate::flash::action::model::string_items::GotoFrameActionItem;
use crate::flash::action::model::string_items::GotoLabelActionItem;
use crate::flash::action::model::timer_items::GetTimeActionItem;
use crate::flash::action::model::timer_items::GetVersionActionItem;
use crate::graph::model::for_item::ForItem;
use crate::graph::model::goto_item::GotoItem;
use crate::graph::model::if_item::IfItem;

use super::GraphItem;

impl From<Float4ValueAvm2Item> for GraphItem {
    fn from(item: Float4ValueAvm2Item) -> Self {
        Self::Float4ValueAvm2Item(Box::new(item))
    }
}
impl From<Box<Float4ValueAvm2Item>> for GraphItem {
    fn from(item: Box<Float4ValueAvm2Item>) -> Self {
        Self::Float4ValueAvm2Item(item)
    }
}
impl From<FloatValueAvm2Item> for GraphItem {
    fn from(item: FloatValueAvm2Item) -> Self {
        Self::FloatValueAvm2Item(Box::new(item))
    }
}
impl From<Box<FloatValueAvm2Item>> for GraphItem {
    fn from(item: Box<FloatValueAvm2Item>) -> Self {
        Self::FloatValueAvm2Item(item)
    }
}
impl From<ForEachInAvm2Item> for GraphItem {
    fn from(item: ForEachInAvm2Item) -> Self {
        Self::ForEachInAvm2Item(Box::new(item))
    }
}
impl From<Box<ForEachInAvm2Item>> for GraphItem {
    fn from(item: Box<ForEachInAvm2Item>) -> Self {
        Self::ForEachInAvm2Item(item)
    }
}
impl From<ForInActionItem> for GraphItem {
    fn from(item: ForInActionItem) -> Self {
        Self::ForInActionItem(Box::new(item))
    }
}
impl From<Box<ForInActionItem>> for GraphItem {
    fn from(item: Box<ForInActionItem>) -> Self {
        Self::ForInActionItem(item)
    }
}
impl From<ForInAvm2Item> for GraphItem {
    fn from(item: ForInAvm2Item) -> Self {
        Self::ForInAvm2Item(Box::new(item))
    }
}
impl From<Box<ForInAvm2Item>> for GraphItem {
    fn from(item: Box<ForInAvm2Item>) -> Self {
        Self::ForInAvm2Item(item)
    }
}
impl From<ForItem> for GraphItem {
    fn from(item: ForItem) -> Self {
        Self::ForItem(Box::new(item))
    }
}
impl From<Box<ForItem>> for GraphItem {
    fn from(item: Box<ForItem>) -> Self {
        Self::ForItem(item)
    }
}
impl From<FullMultinameAvm2Item> for GraphItem {
    fn from(item: FullMultinameAvm2Item) -> Self {
        Self::FullMultinameAvm2Item(Box::new(item))
    }
}
impl From<Box<FullMultinameAvm2Item>> for GraphItem {
    fn from(item: Box<FullMultinameAvm2Item>) -> Self {
        Self::FullMultinameAvm2Item(item)
    }
}
impl From<FunctionActionItem> for GraphItem {
    fn from(item: FunctionActionItem) -> Self {
        Self::FunctionActionItem(Box::new(item))
    }
}
impl From<Box<FunctionActionItem>> for GraphItem {
    fn from(item: Box<FunctionActionItem>) -> Self {
        Self::FunctionActionItem(item)
    }
}
impl From<GeActionItem> for GraphItem {
    fn from(item: GeActionItem) -> Self {
        Self::GeActionItem(Box::new(item))
    }
}
impl From<Box<GeActionItem>> for GraphItem {
    fn from(item: Box<GeActionItem>) -> Self {
        Self::GeActionItem(item)
    }
}
impl From<GeAvm2Item> for GraphItem {
    fn from(item: GeAvm2Item) -> Self {
        Self::GeAvm2Item(Box::new(item))
    }
}
impl From<Box<GeAvm2Item>> for GraphItem {
    fn from(item: Box<GeAvm2Item>) -> Self {
        Self::GeAvm2Item(item)
    }
}
impl From<GetDescendantsAvm2Item> for GraphItem {
    fn from(item: GetDescendantsAvm2Item) -> Self {
        Self::GetDescendantsAvm2Item(Box::new(item))
    }
}
impl From<Box<GetDescendantsAvm2Item>> for GraphItem {
    fn from(item: Box<GetDescendantsAvm2Item>) -> Self {
        Self::GetDescendantsAvm2Item(item)
    }
}
impl From<GetLexAvm2Item> for GraphItem {
    fn from(item: GetLexAvm2Item) -> Self {
        Self::GetLexAvm2Item(Box::new(item))
    }
}
impl From<Box<GetLexAvm2Item>> for GraphItem {
    fn from(item: Box<GetLexAvm2Item>) -> Self {
        Self::GetLexAvm2Item(item)
    }
}
impl From<GetMemberActionItem> for GraphItem {
    fn from(item: GetMemberActionItem) -> Self {
        Self::GetMemberActionItem(Box::new(item))
    }
}
impl From<Box<GetMemberActionItem>> for GraphItem {
    fn from(item: Box<GetMemberActionItem>) -> Self {
        Self::GetMemberActionItem(item)
    }
}
impl From<GetPropertyActionItem> for GraphItem {
    fn from(item: GetPropertyActionItem) -> Self {
        Self::GetPropertyActionItem(Box::new(item))
    }
}
impl From<Box<GetPropertyActionItem>> for GraphItem {
    fn from(item: Box<GetPropertyActionItem>) -> Self {
        Self::GetPropertyActionItem(item)
    }
}
impl From<GetPropertyAvm2Item> for GraphItem {
    fn from(item: GetPropertyAvm2Item) -> Self {
        Self::GetPropertyAvm2Item(Box::new(item))
    }
}
impl From<Box<GetPropertyAvm2Item>> for GraphItem {
    fn from(item: Box<GetPropertyAvm2Item>) -> Self {
        Self::GetPropertyAvm2Item(item)
    }
}
impl From<GetSlotAvm2Item> for GraphItem {
    fn from(item: GetSlotAvm2Item) -> Self {
        Self::GetSlotAvm2Item(Box::new(item))
    }
}
impl From<Box<GetSlotAvm2Item>> for GraphItem {
    fn from(item: Box<GetSlotAvm2Item>) -> Self {
        Self::GetSlotAvm2Item(item)
    }
}
impl From<GetSuperAvm2Item> for GraphItem {
    fn from(item: GetSuperAvm2Item) -> Self {
        Self::GetSuperAvm2Item(Box::new(item))
    }
}
impl From<Box<GetSuperAvm2Item>> for GraphItem {
    fn from(item: Box<GetSuperAvm2Item>) -> Self {
        Self::GetSuperAvm2Item(item)
    }
}
impl From<GetTimeActionItem> for GraphItem {
    fn from(item: GetTimeActionItem) -> Self {
        Self::GetTimeActionItem(Box::new(item))
    }
}
impl From<Box<GetTimeActionItem>> for GraphItem {
    fn from(item: Box<GetTimeActionItem>) -> Self {
        Self::GetTimeActionItem(item)
    }
}
impl From<GetURL2ActionItem> for GraphItem {
    fn from(item: GetURL2ActionItem) -> Self {
        Self::GetURL2ActionItem(Box::new(item))
    }
}
impl From<Box<GetURL2ActionItem>> for GraphItem {
    fn from(item: Box<GetURL2ActionItem>) -> Self {
        Self::GetURL2ActionItem(item)
    }
}
impl From<GetURLActionItem> for GraphItem {
    fn from(item: GetURLActionItem) -> Self {
        Self::GetURLActionItem(Box::new(item))
    }
}
impl From<Box<GetURLActionItem>> for GraphItem {
    fn from(item: Box<GetURLActionItem>) -> Self {
        Self::GetURLActionItem(item)
    }
}
impl From<GetVariableActionItem> for GraphItem {
    fn from(item: GetVariableActionItem) -> Self {
        Self::GetVariableActionItem(Box::new(item))
    }
}
impl From<Box<GetVariableActionItem>> for GraphItem {
    fn from(item: Box<GetVariableActionItem>) -> Self {
        Self::GetVariableActionItem(item)
    }
}
impl From<GetVersionActionItem> for GraphItem {
    fn from(item: GetVersionActionItem) -> Self {
        Self::GetVersionActionItem(Box::new(item))
    }
}
impl From<Box<GetVersionActionItem>> for GraphItem {
    fn from(item: Box<GetVersionActionItem>) -> Self {
        Self::GetVersionActionItem(item)
    }
}
impl From<GlobalAvm2Item> for GraphItem {
    fn from(item: GlobalAvm2Item) -> Self {
        Self::GlobalAvm2Item(Box::new(item))
    }
}
impl From<Box<GlobalAvm2Item>> for GraphItem {
    fn from(item: Box<GlobalAvm2Item>) -> Self {
        Self::GlobalAvm2Item(item)
    }
}
impl From<GotoFrame2ActionItem> for GraphItem {
    fn from(item: GotoFrame2ActionItem) -> Self {
        Self::GotoFrame2ActionItem(Box::new(item))
    }
}
impl From<Box<GotoFrame2ActionItem>> for GraphItem {
    fn from(item: Box<GotoFrame2ActionItem>) -> Self {
        Self::GotoFrame2ActionItem(item)
    }
}
impl From<GotoFrameActionItem> for GraphItem {
    fn from(item: GotoFrameActionItem) -> Self {
        Self::GotoFrameActionItem(Box::new(item))
    }
}
impl From<Box<GotoFrameActionItem>> for GraphItem {
    fn from(item: Box<GotoFrameActionItem>) -> Self {
        Self::GotoFrameActionItem(item)
    }
}
impl From<GotoItem> for GraphItem {
    fn from(item: GotoItem) -> Self {
        Self::GotoItem(Box::new(item))
    }
}
impl From<Box<GotoItem>> for GraphItem {
    fn from(item: Box<GotoItem>) -> Self {
        Self::GotoItem(item)
    }
}
impl From<GotoLabelActionItem> for GraphItem {
    fn from(item: GotoLabelActionItem) -> Self {
        Self::GotoLabelActionItem(Box::new(item))
    }
}
impl From<Box<GotoLabelActionItem>> for GraphItem {
    fn from(item: Box<GotoLabelActionItem>) -> Self {
        Self::GotoLabelActionItem(item)
    }
}
impl From<GtActionItem> for GraphItem {
    fn from(item: GtActionItem) -> Self {
        Self::GtActionItem(Box::new(item))
    }
}
impl From<Box<GtActionItem>> for GraphItem {
    fn from(item: Box<GtActionItem>) -> Self {
        Self::GtActionItem(item)
    }
}
impl From<GtAvm2Item> for GraphItem {
    fn from(item: GtAvm2Item) -> Self {
        Self::GtAvm2Item(Box::new(item))
    }
}
impl From<Box<GtAvm2Item>> for GraphItem {
    fn from(item: Box<GtAvm2Item>) -> Self {
        Self::GtAvm2Item(item)
    }
}
impl From<HasNextAvm2Item> for GraphItem {
    fn from(item: HasNextAvm2Item) -> Self {
        Self::HasNextAvm2Item(Box::new(item))
    }
}
impl From<Box<HasNextAvm2Item>> for GraphItem {
    fn from(item: Box<HasNextAvm2Item>) -> Self {
        Self::HasNextAvm2Item(item)
    }
}
impl From<IfFrameLoadedActionItem> for GraphItem {
    fn from(item: IfFrameLoadedActionItem) -> Self {
        Self::IfFrameLoadedActionItem(Box::new(item))
    }
}
impl From<Box<IfFrameLoadedActionItem>> for GraphItem {
    fn from(item: Box<IfFrameLoadedActionItem>) -> Self {
        Self::IfFrameLoadedActionItem(item)
    }
}
impl From<IfItem> for GraphItem {
    fn from(item: IfItem) -> Self {
        Self::IfItem(Box::new(item))
    }
}
impl From<Box<IfItem>> for GraphItem {
    fn from(item: Box<IfItem>) -> Self {
        Self::IfItem(item)
    }
}
impl From<ImplementsOpActionItem> for GraphItem {
    fn from(item: ImplementsOpActionItem) -> Self {
        Self::ImplementsOpActionItem(Box::new(item))
    }
}
impl From<Box<ImplementsOpActionItem>> for GraphItem {
    fn from(item: Box<ImplementsOpActionItem>) -> Self {
        Self::ImplementsOpActionItem(item)
    }
}
impl From<InActionItem> for GraphItem {
    fn from(item: InActionItem) -> Self {
        Self::InActionItem(Box::new(item))
    }
}
impl From<Box<InActionItem>> for GraphItem {
    fn from(item: Box<InActionItem>) -> Self {
        Self::InActionItem(item)
    }
}
impl From<IncLocalAvm2Item> for GraphItem {
    fn from(item: IncLocalAvm2Item) -> Self {
        Self::IncLocalAvm2Item(Box::new(item))
    }
}
impl From<Box<IncLocalAvm2Item>> for GraphItem {
    fn from(item: Box<IncLocalAvm2Item>) -> Self {
        Self::IncLocalAvm2Item(item)
    }
}
impl From<IncrementActionItem> for GraphItem {
    fn from(item: IncrementActionItem) -> Self {
        Self::IncrementActionItem(Box::new(item))
    }
}
impl From<Box<IncrementActionItem>> for GraphItem {
    fn from(item: Box<IncrementActionItem>) -> Self {
        Self::IncrementActionItem(item)
    }
}
impl From<IncrementAvm2Item> for GraphItem {
    fn from(item: IncrementAvm2Item) -> Self {
        Self::IncrementAvm2Item(Box::new(item))
    }
}
impl From<Box<IncrementAvm2Item>> for GraphItem {
    fn from(item: Box<IncrementAvm2Item>) -> Self {
        Self::IncrementAvm2Item(item)
    }
}
impl From<InitArrayActionItem> for GraphItem {
    fn from(item: InitArrayActionItem) -> Self {
        Self::InitArrayActionItem(Box::new(item))
    }
}
impl From<Box<InitArrayActionItem>> for GraphItem {
    fn from(item: Box<InitArrayActionItem>) -> Self {
        Self::InitArrayActionItem(item)
    }
}
impl From<InitObjectActionItem> for GraphItem {
    fn from(item: InitObjectActionItem) -> Self {
        Self::InitObjectActionItem(Box::new(item))
    }
}
impl From<Box<InitObjectActionItem>> for GraphItem {
    fn from(item: Box<InitObjectActionItem>) -> Self {
        Self::InitObjectActionItem(item)
    }
}
impl From<InitPropertyAvm2Item> for GraphItem {
    fn from(item: InitPropertyAvm2Item) -> Self {
        Self::InitPropertyAvm2Item(Box::new(item))
    }
}
impl From<Box<InitPropertyAvm2Item>> for GraphItem {
    fn from(item: Box<InitPropertyAvm2Item>) -> Self {
        Self::InitPropertyAvm2Item(item)
    }
}
