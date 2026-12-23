// SPDX-License-Identifier: LGPL-3.0-or-later
//! Inherent default-method shims for concrete item types
//! that relied on the former `GraphTargetItem` trait
//! defaults when called on the concrete type (Java
//! `GraphTargetItem` default bodies).

use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::SourceId;
use crate::graph::unit_arena::must_source_rc;

use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::new_array_avm2_item::NewArrayAvm2Item;
use crate::flash::abc::avm2::model::new_object_avm2_item::NewObjectAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::action::model::new_method_action_item::NewMethodActionItem;
use crate::flash::action::model::new_object_action_item::NewObjectActionItem;
use crate::flash::action::model::operations::comparisons::NeqActionItem;
use crate::flash::action::model::operations::comparisons::StrictEqActionItem;
use crate::flash::action::model::operations::comparisons::StrictNeqActionItem;
use crate::flash::action::model::operations::relational::LeActionItem;
use crate::flash::action::model::operations::relational::LtActionItem;
use crate::flash::action::model::operations::string_comparisons::StringEqActionItem;
use crate::flash::action::model::operations::string_comparisons::StringGeActionItem;
use crate::flash::action::model::operations::string_comparisons::StringGtActionItem;
use crate::flash::action::model::operations::string_comparisons::StringLeActionItem;
use crate::flash::action::model::operations::string_comparisons::StringLtActionItem;
use crate::flash::action::model::operations::string_comparisons::StringNeActionItem;
use crate::flash::action::model::profile::castlecrashers::ToBooleanActionItem;
use crate::flash::action::model::set_member_action_item::SetMemberActionItem;
use crate::flash::action::model::set_property_action_item::SetPropertyActionItem;
use crate::flash::action::model::set_variable_action_item::SetVariableActionItem;
use crate::flash::action::model::start_drag_action_item::StartDragActionItem;
use crate::flash::action::model::store_register_action_item::StoreRegisterActionItem;
use crate::flash::action::model::string_extract_action_item::MBStringExtractActionItem;
use crate::flash::action::model::string_extract_action_item::StringExtractActionItem;

impl LeActionItem {
    /// Java default `get_src`.
    pub(crate) fn get_src(&self) -> Option<SourceId> {
        self.base().src
    }
    /// Java default `get_line_start_item`.
    pub(crate) fn get_line_start_item(&self) -> Option<SourceId> {
        self.base().line_start_item
    }
}

impl LocalRegAvm2Item {
    /// Java default `get_src`.
    pub(crate) fn get_src(&self) -> Option<SourceId> {
        self.base().src
    }
    /// Java default `get_line`.
    pub(crate) fn get_line(&self) -> i32 {
        self.base()
            .src
            .as_ref()
            .map_or(0, |src| must_source_rc(*src).get_line())
    }
}

impl LtActionItem {
    /// Java default `get_src`.
    pub(crate) fn get_src(&self) -> Option<SourceId> {
        self.base().src
    }
    /// Java default `get_line_start_item`.
    pub(crate) fn get_line_start_item(&self) -> Option<SourceId> {
        self.base().line_start_item
    }
}

impl MBStringExtractActionItem {
    /// Java default `get_pos`.
    pub(crate) fn get_pos(&self) -> i32 {
        self.base().pos
    }
}

impl NeqActionItem {
    /// Java default `get_src`.
    pub(crate) fn get_src(&self) -> Option<SourceId> {
        self.base().src
    }
    /// Java default `get_line_start_item`.
    pub(crate) fn get_line_start_item(&self) -> Option<SourceId> {
        self.base().line_start_item
    }
}

impl NewArrayAvm2Item {
    /// Java default `get_line`.
    pub(crate) fn get_line(&self) -> i32 {
        self.base()
            .src
            .as_ref()
            .map_or(0, |src| must_source_rc(*src).get_line())
    }
}

impl NewMethodActionItem {
    /// Java default `get_pos`.
    pub(crate) fn get_pos(&self) -> i32 {
        self.base().pos
    }
}

impl NewObjectActionItem {
    /// Java default `get_pos`.
    pub(crate) fn get_pos(&self) -> i32 {
        self.base().pos
    }
}

impl NewObjectAvm2Item {
    /// Java default `get_line`.
    pub(crate) fn get_line(&self) -> i32 {
        self.base()
            .src
            .as_ref()
            .map_or(0, |src| must_source_rc(*src).get_line())
    }
}

impl SetLocalAvm2Item {
    /// Java default `get_src`.
    pub(crate) fn get_src(&self) -> Option<SourceId> {
        self.base().src
    }
}

impl SetMemberActionItem {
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

impl SetPropertyActionItem {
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

impl SetVariableActionItem {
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

impl StartDragActionItem {
    /// Java default `get_pos`.
    pub(crate) fn get_pos(&self) -> i32 {
        self.base().pos
    }
}

impl StoreRegisterActionItem {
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

impl StrictEqActionItem {
    /// Java default `get_src`.
    pub(crate) fn get_src(&self) -> Option<SourceId> {
        self.base().src
    }
    /// Java default `get_line_start_item`.
    pub(crate) fn get_line_start_item(&self) -> Option<SourceId> {
        self.base().line_start_item
    }
}

impl StrictNeqActionItem {
    /// Java default `get_src`.
    pub(crate) fn get_src(&self) -> Option<SourceId> {
        self.base().src
    }
    /// Java default `get_line_start_item`.
    pub(crate) fn get_line_start_item(&self) -> Option<SourceId> {
        self.base().line_start_item
    }
}

impl StringEqActionItem {
    /// Java default `get_src`.
    pub(crate) fn get_src(&self) -> Option<SourceId> {
        self.base().src
    }
    /// Java default `get_line_start_item`.
    pub(crate) fn get_line_start_item(&self) -> Option<SourceId> {
        self.base().line_start_item
    }
}

impl StringExtractActionItem {
    /// Java default `get_pos`.
    pub(crate) fn get_pos(&self) -> i32 {
        self.base().pos
    }
}

impl StringGeActionItem {
    /// Java default `get_src`.
    pub(crate) fn get_src(&self) -> Option<SourceId> {
        self.base().src
    }
    /// Java default `get_line_start_item`.
    pub(crate) fn get_line_start_item(&self) -> Option<SourceId> {
        self.base().line_start_item
    }
}

impl StringGtActionItem {
    /// Java default `get_src`.
    pub(crate) fn get_src(&self) -> Option<SourceId> {
        self.base().src
    }
    /// Java default `get_line_start_item`.
    pub(crate) fn get_line_start_item(&self) -> Option<SourceId> {
        self.base().line_start_item
    }
}

impl StringLeActionItem {
    /// Java default `get_src`.
    pub(crate) fn get_src(&self) -> Option<SourceId> {
        self.base().src
    }
    /// Java default `get_line_start_item`.
    pub(crate) fn get_line_start_item(&self) -> Option<SourceId> {
        self.base().line_start_item
    }
}

impl StringLtActionItem {
    /// Java default `get_src`.
    pub(crate) fn get_src(&self) -> Option<SourceId> {
        self.base().src
    }
    /// Java default `get_line_start_item`.
    pub(crate) fn get_line_start_item(&self) -> Option<SourceId> {
        self.base().line_start_item
    }
}

impl StringNeActionItem {
    /// Java default `get_src`.
    pub(crate) fn get_src(&self) -> Option<SourceId> {
        self.base().src
    }
    /// Java default `get_line_start_item`.
    pub(crate) fn get_line_start_item(&self) -> Option<SourceId> {
        self.base().line_start_item
    }
}

impl ToBooleanActionItem {
    /// Java default `get_pos`.
    pub(crate) fn get_pos(&self) -> i32 {
        self.base().pos
    }
}
