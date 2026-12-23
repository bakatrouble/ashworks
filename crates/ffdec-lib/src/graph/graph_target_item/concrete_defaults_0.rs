// SPDX-License-Identifier: LGPL-3.0-or-later
//! Inherent default-method shims for concrete item types
//! that relied on the former `GraphTargetItem` trait
//! defaults when called on the concrete type (Java
//! `GraphTargetItem` default bodies).

use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::SourceId;
use crate::graph::unit_arena::must_source_rc;

use crate::flash::abc::avm2::model::call_method_avm2_item::CallMethodAvm2Item;
use crate::flash::abc::avm2::model::call_static_avm2_item::CallStaticAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::action::model::call_function_action_item::CallFunctionActionItem;
use crate::flash::action::model::call_method_action_item::CallMethodActionItem;
use crate::flash::action::model::cast_op_action_item::CastOpActionItem;
use crate::flash::action::model::define_local_action_item::DefineLocalActionItem;
use crate::flash::action::model::delete_action_item::DeleteActionItem;
use crate::flash::action::model::enumerate_action_item::EnumerateActionItem;
use crate::flash::action::model::function_action_item::FunctionActionItem;
use crate::flash::action::model::get_member_action_item::GetMemberActionItem;
use crate::flash::action::model::get_property_action_item::GetPropertyActionItem;
use crate::flash::action::model::get_variable_action_item::GetVariableActionItem;
use crate::flash::action::model::goto_frame2_action_item::GotoFrame2ActionItem;
use crate::flash::action::model::increment_action_item::DecrementActionItem;
use crate::flash::action::model::increment_action_item::IncrementActionItem;
use crate::flash::action::model::init_array_action_item::InitArrayActionItem;
use crate::flash::action::model::init_object_action_item::InitObjectActionItem;
use crate::flash::action::model::operations::comparisons::EqActionItem;
use crate::flash::action::model::operations::relational::GeActionItem;
use crate::flash::action::model::operations::relational::GtActionItem;
use crate::graph::model::binary_op_item::BinaryOpItemBase;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::dowhile_item::DoWhileItem;
use crate::graph::model::for_item::ForItem;

impl BinaryOpItemBase {
    /// Java default `get_precedence`.
    pub(crate) fn get_precedence(&self) -> i32 {
        self.base().precedence
    }
}

impl CallFunctionActionItem {
    /// Java default `get_pos`.
    pub(crate) fn get_pos(&self) -> i32 {
        self.base().pos
    }
    /// Java default `get_precedence`.
    pub(crate) fn get_precedence(&self) -> i32 {
        self.base().precedence
    }
}

impl CallMethodActionItem {
    /// Java default `get_pos`.
    pub(crate) fn get_pos(&self) -> i32 {
        self.base().pos
    }
    /// Java default `get_precedence`.
    pub(crate) fn get_precedence(&self) -> i32 {
        self.base().precedence
    }
}

impl CallMethodAvm2Item {
    /// Java default `get_line`.
    pub(crate) fn get_line(&self) -> i32 {
        self.base()
            .src
            .as_ref()
            .map_or(0, |src| must_source_rc(*src).get_line())
    }
}

impl CallStaticAvm2Item {
    /// Java default `get_line`.
    pub(crate) fn get_line(&self) -> i32 {
        self.base()
            .src
            .as_ref()
            .map_or(0, |src| must_source_rc(*src).get_line())
    }
}

impl CastOpActionItem {
    /// Java default `get_pos`.
    pub(crate) fn get_pos(&self) -> i32 {
        self.base().pos
    }
}

impl ContinueItem {
    /// Java default `get_src`.
    pub(crate) fn get_src(&self) -> Option<SourceId> {
        self.base().src
    }
    /// Java default `get_line_start_item`.
    pub(crate) fn get_line_start_item(&self) -> Option<SourceId> {
        self.base().line_start_item
    }
}

impl DecrementActionItem {
    /// Java default `get_pos`.
    pub(crate) fn get_pos(&self) -> i32 {
        self.base().pos
    }
}

impl DefineLocalActionItem {
    /// Java default `get_src`.
    pub(crate) fn get_src(&self) -> Option<SourceId> {
        self.base().src
    }
    /// Java default `get_line_start_item`.
    pub(crate) fn get_line_start_item(&self) -> Option<SourceId> {
        self.base().line_start_item
    }
    /// Java default `get_pos`.
    pub(crate) fn get_pos(&self) -> i32 {
        self.base().pos
    }
}

impl DeleteActionItem {
    /// Java default `get_pos`.
    pub(crate) fn get_pos(&self) -> i32 {
        self.base().pos
    }
    /// Java default `get_precedence`.
    pub(crate) fn get_precedence(&self) -> i32 {
        self.base().precedence
    }
}

impl DoWhileItem {
    /// Java default `get_line`.
    pub(crate) fn get_line(&self) -> i32 {
        self.base()
            .src
            .as_ref()
            .map_or(0, |src| must_source_rc(*src).get_line())
    }
}

impl EnumerateActionItem {
    /// Java default `get_pos`.
    pub(crate) fn get_pos(&self) -> i32 {
        self.base().pos
    }
}

impl EqActionItem {
    /// Java default `get_src`.
    pub(crate) fn get_src(&self) -> Option<SourceId> {
        self.base().src
    }
    /// Java default `get_line_start_item`.
    pub(crate) fn get_line_start_item(&self) -> Option<SourceId> {
        self.base().line_start_item
    }
}

impl ForItem {
    /// Java default `get_line`.
    pub(crate) fn get_line(&self) -> i32 {
        self.base()
            .src
            .as_ref()
            .map_or(0, |src| must_source_rc(*src).get_line())
    }
}

impl FunctionActionItem {
    /// Java default `get_pos`.
    pub(crate) fn get_pos(&self) -> i32 {
        self.base().pos
    }
}

impl GeActionItem {
    /// Java default `get_src`.
    pub(crate) fn get_src(&self) -> Option<SourceId> {
        self.base().src
    }
    /// Java default `get_line_start_item`.
    pub(crate) fn get_line_start_item(&self) -> Option<SourceId> {
        self.base().line_start_item
    }
}

impl GetMemberActionItem {
    /// Java default `get_pos`.
    pub(crate) fn get_pos(&self) -> i32 {
        self.base().pos
    }
}

impl GetPropertyActionItem {
    /// Java default `get_pos`.
    pub(crate) fn get_pos(&self) -> i32 {
        self.base().pos
    }
}

impl GetVariableActionItem {
    /// Java default `get_pos`.
    pub(crate) fn get_pos(&self) -> i32 {
        self.base().pos
    }
}

impl GotoFrame2ActionItem {
    /// Java default `get_pos`.
    pub(crate) fn get_pos(&self) -> i32 {
        self.base().pos
    }
}

impl GtActionItem {
    /// Java default `get_src`.
    pub(crate) fn get_src(&self) -> Option<SourceId> {
        self.base().src
    }
    /// Java default `get_line_start_item`.
    pub(crate) fn get_line_start_item(&self) -> Option<SourceId> {
        self.base().line_start_item
    }
}

impl IncrementActionItem {
    /// Java default `get_pos`.
    pub(crate) fn get_pos(&self) -> i32 {
        self.base().pos
    }
}

impl InitArrayActionItem {
    /// Java default `get_pos`.
    pub(crate) fn get_pos(&self) -> i32 {
        self.base().pos
    }
}

impl InitObjectActionItem {
    /// Java default `get_pos`.
    pub(crate) fn get_pos(&self) -> i32 {
        self.base().pos
    }
}

impl IntegerValueAvm2Item {
    /// Java default `get_precedence`.
    pub(crate) fn get_precedence(&self) -> i32 {
        self.base().precedence
    }
}
