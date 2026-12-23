// SPDX-License-Identifier: LGPL-3.0-or-later
//! `From` conversions into `GraphItem` (one per item type).

use crate::flash::abc::avm2::model::operations::strict_eq_avm2_item::StrictEqAvm2Item;
use crate::flash::abc::avm2::model::operations::strict_neq_avm2_item::StrictNeqAvm2Item;
use crate::flash::abc::avm2::model::operations::subtract_avm2_item::SubtractAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item;
use crate::flash::abc::avm2::model::set_super_avm2_item::SetSuperAvm2Item;
use crate::flash::abc::avm2::model::store_new_activation_avm2_item::StoreNewActivationAvm2Item;
use crate::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use crate::flash::action::model::clauses::tell_target_action_item::TellTargetActionItem;
use crate::flash::action::model::literal_commands::StopActionItem;
use crate::flash::action::model::literal_commands::StopAllSoundsActionItem;
use crate::flash::action::model::literal_commands::StopDragActionItem;
use crate::flash::action::model::operations::comparisons::StrictEqActionItem;
use crate::flash::action::model::operations::comparisons::StrictNeqActionItem;
use crate::flash::action::model::operations::string_add_action_item::StringAddActionItem;
use crate::flash::action::model::operations::string_comparisons::StringEqActionItem;
use crate::flash::action::model::operations::string_comparisons::StringGeActionItem;
use crate::flash::action::model::operations::string_comparisons::StringGtActionItem;
use crate::flash::action::model::operations::string_comparisons::StringLeActionItem;
use crate::flash::action::model::operations::string_comparisons::StringLtActionItem;
use crate::flash::action::model::operations::string_comparisons::StringNeActionItem;
use crate::flash::action::model::operations::subtract_action_item::SubtractActionItem;
use crate::flash::action::model::set_member_action_item::SetMemberActionItem;
use crate::flash::action::model::set_property_action_item::SetPropertyActionItem;
use crate::flash::action::model::set_variable_action_item::SetVariableActionItem;
use crate::flash::action::model::start_drag_action_item::StartDragActionItem;
use crate::flash::action::model::store_register_action_item::StoreRegisterActionItem;
use crate::flash::action::model::strict_pop_items::StrictModeActionItem;
use crate::flash::action::model::string_extract_action_item::StringExtractActionItem;
use crate::flash::action::model::string_items::SetTargetActionItem;
use crate::flash::action::model::temporary_register::TemporaryRegister;
use crate::flash::action::model::unary_action_items::StringLengthActionItem;
use crate::flash::action::model::unary_action_items::TargetPathActionItem;
use crate::flash::action::model::unload_items::SetTarget2ActionItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::model::shared_item::SharedItem;
use crate::graph::model::swap_item::SwapItem;
use crate::graph::model::switch_item::SwitchItem;
use crate::graph::model::temporary_item::TemporaryItem;

use super::GraphItem;

impl From<SetLocalAvm2Item> for GraphItem {
    fn from(item: SetLocalAvm2Item) -> Self {
        Self::SetLocalAvm2Item(Box::new(item))
    }
}
impl From<Box<SetLocalAvm2Item>> for GraphItem {
    fn from(item: Box<SetLocalAvm2Item>) -> Self {
        Self::SetLocalAvm2Item(item)
    }
}
impl From<SetMemberActionItem> for GraphItem {
    fn from(item: SetMemberActionItem) -> Self {
        Self::SetMemberActionItem(Box::new(item))
    }
}
impl From<Box<SetMemberActionItem>> for GraphItem {
    fn from(item: Box<SetMemberActionItem>) -> Self {
        Self::SetMemberActionItem(item)
    }
}
impl From<SetPropertyActionItem> for GraphItem {
    fn from(item: SetPropertyActionItem) -> Self {
        Self::SetPropertyActionItem(Box::new(item))
    }
}
impl From<Box<SetPropertyActionItem>> for GraphItem {
    fn from(item: Box<SetPropertyActionItem>) -> Self {
        Self::SetPropertyActionItem(item)
    }
}
impl From<SetPropertyAvm2Item> for GraphItem {
    fn from(item: SetPropertyAvm2Item) -> Self {
        Self::SetPropertyAvm2Item(Box::new(item))
    }
}
impl From<Box<SetPropertyAvm2Item>> for GraphItem {
    fn from(item: Box<SetPropertyAvm2Item>) -> Self {
        Self::SetPropertyAvm2Item(item)
    }
}
impl From<SetSlotAvm2Item> for GraphItem {
    fn from(item: SetSlotAvm2Item) -> Self {
        Self::SetSlotAvm2Item(Box::new(item))
    }
}
impl From<Box<SetSlotAvm2Item>> for GraphItem {
    fn from(item: Box<SetSlotAvm2Item>) -> Self {
        Self::SetSlotAvm2Item(item)
    }
}
impl From<SetSuperAvm2Item> for GraphItem {
    fn from(item: SetSuperAvm2Item) -> Self {
        Self::SetSuperAvm2Item(Box::new(item))
    }
}
impl From<Box<SetSuperAvm2Item>> for GraphItem {
    fn from(item: Box<SetSuperAvm2Item>) -> Self {
        Self::SetSuperAvm2Item(item)
    }
}
impl From<SetTarget2ActionItem> for GraphItem {
    fn from(item: SetTarget2ActionItem) -> Self {
        Self::SetTarget2ActionItem(Box::new(item))
    }
}
impl From<Box<SetTarget2ActionItem>> for GraphItem {
    fn from(item: Box<SetTarget2ActionItem>) -> Self {
        Self::SetTarget2ActionItem(item)
    }
}
impl From<SetTargetActionItem> for GraphItem {
    fn from(item: SetTargetActionItem) -> Self {
        Self::SetTargetActionItem(Box::new(item))
    }
}
impl From<Box<SetTargetActionItem>> for GraphItem {
    fn from(item: Box<SetTargetActionItem>) -> Self {
        Self::SetTargetActionItem(item)
    }
}
impl From<SetTemporaryItem> for GraphItem {
    fn from(item: SetTemporaryItem) -> Self {
        Self::SetTemporaryItem(Box::new(item))
    }
}
impl From<Box<SetTemporaryItem>> for GraphItem {
    fn from(item: Box<SetTemporaryItem>) -> Self {
        Self::SetTemporaryItem(item)
    }
}
impl From<SetVariableActionItem> for GraphItem {
    fn from(item: SetVariableActionItem) -> Self {
        Self::SetVariableActionItem(Box::new(item))
    }
}
impl From<Box<SetVariableActionItem>> for GraphItem {
    fn from(item: Box<SetVariableActionItem>) -> Self {
        Self::SetVariableActionItem(item)
    }
}
impl From<SharedItem> for GraphItem {
    fn from(item: SharedItem) -> Self {
        Self::SharedItem(Box::new(item))
    }
}
impl From<Box<SharedItem>> for GraphItem {
    fn from(item: Box<SharedItem>) -> Self {
        Self::SharedItem(item)
    }
}
impl From<StartDragActionItem> for GraphItem {
    fn from(item: StartDragActionItem) -> Self {
        Self::StartDragActionItem(Box::new(item))
    }
}
impl From<Box<StartDragActionItem>> for GraphItem {
    fn from(item: Box<StartDragActionItem>) -> Self {
        Self::StartDragActionItem(item)
    }
}
impl From<StopActionItem> for GraphItem {
    fn from(item: StopActionItem) -> Self {
        Self::StopActionItem(Box::new(item))
    }
}
impl From<Box<StopActionItem>> for GraphItem {
    fn from(item: Box<StopActionItem>) -> Self {
        Self::StopActionItem(item)
    }
}
impl From<StopAllSoundsActionItem> for GraphItem {
    fn from(item: StopAllSoundsActionItem) -> Self {
        Self::StopAllSoundsActionItem(Box::new(item))
    }
}
impl From<Box<StopAllSoundsActionItem>> for GraphItem {
    fn from(item: Box<StopAllSoundsActionItem>) -> Self {
        Self::StopAllSoundsActionItem(item)
    }
}
impl From<StopDragActionItem> for GraphItem {
    fn from(item: StopDragActionItem) -> Self {
        Self::StopDragActionItem(Box::new(item))
    }
}
impl From<Box<StopDragActionItem>> for GraphItem {
    fn from(item: Box<StopDragActionItem>) -> Self {
        Self::StopDragActionItem(item)
    }
}
impl From<StoreNewActivationAvm2Item> for GraphItem {
    fn from(item: StoreNewActivationAvm2Item) -> Self {
        Self::StoreNewActivationAvm2Item(Box::new(item))
    }
}
impl From<Box<StoreNewActivationAvm2Item>> for GraphItem {
    fn from(item: Box<StoreNewActivationAvm2Item>) -> Self {
        Self::StoreNewActivationAvm2Item(item)
    }
}
impl From<StoreRegisterActionItem> for GraphItem {
    fn from(item: StoreRegisterActionItem) -> Self {
        Self::StoreRegisterActionItem(Box::new(item))
    }
}
impl From<Box<StoreRegisterActionItem>> for GraphItem {
    fn from(item: Box<StoreRegisterActionItem>) -> Self {
        Self::StoreRegisterActionItem(item)
    }
}
impl From<StrictEqActionItem> for GraphItem {
    fn from(item: StrictEqActionItem) -> Self {
        Self::StrictEqActionItem(Box::new(item))
    }
}
impl From<Box<StrictEqActionItem>> for GraphItem {
    fn from(item: Box<StrictEqActionItem>) -> Self {
        Self::StrictEqActionItem(item)
    }
}
impl From<StrictEqAvm2Item> for GraphItem {
    fn from(item: StrictEqAvm2Item) -> Self {
        Self::StrictEqAvm2Item(Box::new(item))
    }
}
impl From<Box<StrictEqAvm2Item>> for GraphItem {
    fn from(item: Box<StrictEqAvm2Item>) -> Self {
        Self::StrictEqAvm2Item(item)
    }
}
impl From<StrictModeActionItem> for GraphItem {
    fn from(item: StrictModeActionItem) -> Self {
        Self::StrictModeActionItem(Box::new(item))
    }
}
impl From<Box<StrictModeActionItem>> for GraphItem {
    fn from(item: Box<StrictModeActionItem>) -> Self {
        Self::StrictModeActionItem(item)
    }
}
impl From<StrictNeqActionItem> for GraphItem {
    fn from(item: StrictNeqActionItem) -> Self {
        Self::StrictNeqActionItem(Box::new(item))
    }
}
impl From<Box<StrictNeqActionItem>> for GraphItem {
    fn from(item: Box<StrictNeqActionItem>) -> Self {
        Self::StrictNeqActionItem(item)
    }
}
impl From<StrictNeqAvm2Item> for GraphItem {
    fn from(item: StrictNeqAvm2Item) -> Self {
        Self::StrictNeqAvm2Item(Box::new(item))
    }
}
impl From<Box<StrictNeqAvm2Item>> for GraphItem {
    fn from(item: Box<StrictNeqAvm2Item>) -> Self {
        Self::StrictNeqAvm2Item(item)
    }
}
impl From<StringAddActionItem> for GraphItem {
    fn from(item: StringAddActionItem) -> Self {
        Self::StringAddActionItem(Box::new(item))
    }
}
impl From<Box<StringAddActionItem>> for GraphItem {
    fn from(item: Box<StringAddActionItem>) -> Self {
        Self::StringAddActionItem(item)
    }
}
impl From<StringAvm2Item> for GraphItem {
    fn from(item: StringAvm2Item) -> Self {
        Self::StringAvm2Item(Box::new(item))
    }
}
impl From<Box<StringAvm2Item>> for GraphItem {
    fn from(item: Box<StringAvm2Item>) -> Self {
        Self::StringAvm2Item(item)
    }
}
impl From<StringEqActionItem> for GraphItem {
    fn from(item: StringEqActionItem) -> Self {
        Self::StringEqActionItem(Box::new(item))
    }
}
impl From<Box<StringEqActionItem>> for GraphItem {
    fn from(item: Box<StringEqActionItem>) -> Self {
        Self::StringEqActionItem(item)
    }
}
impl From<StringExtractActionItem> for GraphItem {
    fn from(item: StringExtractActionItem) -> Self {
        Self::StringExtractActionItem(Box::new(item))
    }
}
impl From<Box<StringExtractActionItem>> for GraphItem {
    fn from(item: Box<StringExtractActionItem>) -> Self {
        Self::StringExtractActionItem(item)
    }
}
impl From<StringGeActionItem> for GraphItem {
    fn from(item: StringGeActionItem) -> Self {
        Self::StringGeActionItem(Box::new(item))
    }
}
impl From<Box<StringGeActionItem>> for GraphItem {
    fn from(item: Box<StringGeActionItem>) -> Self {
        Self::StringGeActionItem(item)
    }
}
impl From<StringGtActionItem> for GraphItem {
    fn from(item: StringGtActionItem) -> Self {
        Self::StringGtActionItem(Box::new(item))
    }
}
impl From<Box<StringGtActionItem>> for GraphItem {
    fn from(item: Box<StringGtActionItem>) -> Self {
        Self::StringGtActionItem(item)
    }
}
impl From<StringLeActionItem> for GraphItem {
    fn from(item: StringLeActionItem) -> Self {
        Self::StringLeActionItem(Box::new(item))
    }
}
impl From<Box<StringLeActionItem>> for GraphItem {
    fn from(item: Box<StringLeActionItem>) -> Self {
        Self::StringLeActionItem(item)
    }
}
impl From<StringLengthActionItem> for GraphItem {
    fn from(item: StringLengthActionItem) -> Self {
        Self::StringLengthActionItem(Box::new(item))
    }
}
impl From<Box<StringLengthActionItem>> for GraphItem {
    fn from(item: Box<StringLengthActionItem>) -> Self {
        Self::StringLengthActionItem(item)
    }
}
impl From<StringLtActionItem> for GraphItem {
    fn from(item: StringLtActionItem) -> Self {
        Self::StringLtActionItem(Box::new(item))
    }
}
impl From<Box<StringLtActionItem>> for GraphItem {
    fn from(item: Box<StringLtActionItem>) -> Self {
        Self::StringLtActionItem(item)
    }
}
impl From<StringNeActionItem> for GraphItem {
    fn from(item: StringNeActionItem) -> Self {
        Self::StringNeActionItem(Box::new(item))
    }
}
impl From<Box<StringNeActionItem>> for GraphItem {
    fn from(item: Box<StringNeActionItem>) -> Self {
        Self::StringNeActionItem(item)
    }
}
impl From<SubtractActionItem> for GraphItem {
    fn from(item: SubtractActionItem) -> Self {
        Self::SubtractActionItem(Box::new(item))
    }
}
impl From<Box<SubtractActionItem>> for GraphItem {
    fn from(item: Box<SubtractActionItem>) -> Self {
        Self::SubtractActionItem(item)
    }
}
impl From<SubtractAvm2Item> for GraphItem {
    fn from(item: SubtractAvm2Item) -> Self {
        Self::SubtractAvm2Item(Box::new(item))
    }
}
impl From<Box<SubtractAvm2Item>> for GraphItem {
    fn from(item: Box<SubtractAvm2Item>) -> Self {
        Self::SubtractAvm2Item(item)
    }
}
impl From<SwapItem> for GraphItem {
    fn from(item: SwapItem) -> Self {
        Self::SwapItem(Box::new(item))
    }
}
impl From<Box<SwapItem>> for GraphItem {
    fn from(item: Box<SwapItem>) -> Self {
        Self::SwapItem(item)
    }
}
impl From<SwitchItem> for GraphItem {
    fn from(item: SwitchItem) -> Self {
        Self::SwitchItem(Box::new(item))
    }
}
impl From<Box<SwitchItem>> for GraphItem {
    fn from(item: Box<SwitchItem>) -> Self {
        Self::SwitchItem(item)
    }
}
impl From<TargetPathActionItem> for GraphItem {
    fn from(item: TargetPathActionItem) -> Self {
        Self::TargetPathActionItem(Box::new(item))
    }
}
impl From<Box<TargetPathActionItem>> for GraphItem {
    fn from(item: Box<TargetPathActionItem>) -> Self {
        Self::TargetPathActionItem(item)
    }
}
impl From<TellTargetActionItem> for GraphItem {
    fn from(item: TellTargetActionItem) -> Self {
        Self::TellTargetActionItem(Box::new(item))
    }
}
impl From<Box<TellTargetActionItem>> for GraphItem {
    fn from(item: Box<TellTargetActionItem>) -> Self {
        Self::TellTargetActionItem(item)
    }
}
impl From<TemporaryItem> for GraphItem {
    fn from(item: TemporaryItem) -> Self {
        Self::TemporaryItem(Box::new(item))
    }
}
impl From<Box<TemporaryItem>> for GraphItem {
    fn from(item: Box<TemporaryItem>) -> Self {
        Self::TemporaryItem(item)
    }
}
impl From<TemporaryRegister> for GraphItem {
    fn from(item: TemporaryRegister) -> Self {
        Self::TemporaryRegister(Box::new(item))
    }
}
impl From<Box<TemporaryRegister>> for GraphItem {
    fn from(item: Box<TemporaryRegister>) -> Self {
        Self::TemporaryRegister(item)
    }
}
