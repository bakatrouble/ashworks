// SPDX-License-Identifier: LGPL-3.0-or-later
//! `GraphItem` operations whose fallback is expressed
//! on the enum (or its base) rather than per item
//! type: the `SharedItem` carrier delegates to its
//! effective item, everything else uses the shared
//! helper on the enum itself.

use crate::flash::action::model::function_action_item::FunctionActionItem;
use crate::flash::action::model::operations::pre_increment_action_item::PreDecrementActionItem;
use crate::flash::action::model::operations::pre_increment_action_item::PreIncrementActionItem;
use crate::flash::source_generator_local_data::SourceGeneratorLocalData;
use crate::graph::compilation_exception::CompilationException;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::defaults;
use crate::graph::graph_target_item::helpers;
use crate::graph::graph_target_recursive_visitor_interface::GraphTargetRecursiveVisitorInterface;
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::and_or_items::AndItem;
use crate::graph::model::and_or_items::OrItem;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::model::local_data::RenderState;
use crate::graph::model::local_data::SharedContext;
use crate::graph::model::shared_item::SharedItem;
use crate::graph::model::unary_op::UnaryOp;
use crate::graph::source_generator::SourceGenerator;
use crate::graph::unit_arena::must_source_rc;

use super::GraphItem;

impl GraphItem {
    /// Java `is_shared_carrier`: only the `SharedItem`
    /// carrier reports true.
    #[must_use]
    pub fn is_shared_carrier(&self) -> bool {
        match self {
            Self::SharedItem(_) => <SharedItem>::is_shared_carrier(),
            _ => false,
        }
    }
    /// Java `shared_inner_rc` dispatch.
    #[must_use]
    pub fn shared_inner_rc(&self) -> Option<ItemRc> {
        match self {
            Self::SharedItem(b) => b.shared_inner_rc(),
            _ => None,
        }
    }
    /// Java `needsNewLine` dispatch.
    #[must_use]
    pub fn needs_new_line(&self) -> bool {
        match self {
            Self::FunctionActionItem(_) => <FunctionActionItem>::needs_new_line(),
            Self::SharedItem(b) => b.needs_new_line(),
            _ => false,
        }
    }
    /// Java `hasSingleNewLineAround` dispatch.
    #[must_use]
    pub fn has_single_new_line_around(&self) -> bool {
        match self {
            Self::SharedItem(b) => b.has_single_new_line_around(),
            _ => false,
        }
    }
    /// Java `getPrecedence` dispatch.
    #[must_use]
    pub fn get_precedence(&self) -> i32 {
        match self {
            Self::AndItem(b) => <AndItem as BinaryOp>::get_precedence(b),
            Self::OrItem(b) => <OrItem as BinaryOp>::get_precedence(b),
            Self::PreDecrementActionItem(b) => {
                <PreDecrementActionItem as UnaryOp>::get_precedence(b)
            }
            Self::PreIncrementActionItem(b) => {
                <PreIncrementActionItem as UnaryOp>::get_precedence(b)
            }
            Self::SetLocalAvm2Item(b) => b.get_precedence(),
            Self::SharedItem(b) => b.get_precedence(),
            _ => self.base().precedence,
        }
    }
    /// Java `getSrc` dispatch.
    #[must_use]
    pub fn get_src(&self) -> Option<SourceId> {
        match self {
            Self::SharedItem(b) => b.get_src(),
            _ => self.base().src,
        }
    }
    /// Java `getLineStartItem` dispatch.
    #[must_use]
    pub fn get_line_start_item(&self) -> Option<SourceId> {
        match self {
            Self::SharedItem(b) => b.get_line_start_item(),
            _ => self.base().line_start_item,
        }
    }
    /// Java `getPos` dispatch.
    #[must_use]
    pub fn get_pos(&self) -> i32 {
        match self {
            Self::SharedItem(b) => b.get_pos(),
            _ => self.base().pos,
        }
    }
    /// Java `setPos` dispatch.
    pub fn set_pos(&mut self, pos: i32) {
        match self {
            Self::SharedItem(b) => b.set_pos(pos),
            _ => {
                self.base_mut().pos = pos;
            }
        }
    }
    /// Java `getMoreSrc` dispatch.
    #[must_use]
    pub fn get_more_src(&mut self) -> &mut Vec<GraphSourceItemPos> {
        match self {
            Self::SharedItem(b) => b.get_more_src(),
            _ => &mut self.base_mut().more_src,
        }
    }
    /// Java `getLine` dispatch.
    #[must_use]
    pub fn get_line(&self) -> i32 {
        match self {
            Self::SharedItem(b) => b.get_line(),
            _ => self
                .base()
                .src
                .as_ref()
                .map_or(0, |src| must_source_rc(*src).get_line()),
        }
    }
    /// Java `getFile` dispatch.
    #[must_use]
    pub fn get_file(&self) -> Option<String> {
        match self {
            Self::SharedItem(b) => b.get_file(),
            _ => self
                .base()
                .src
                .as_ref()
                .map(|src| must_source_rc(*src).get_file()),
        }
    }
    /// Java `tokensNoParenthesis` dispatch.
    #[must_use]
    pub fn tokens_no_parenthesis(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        match self {
            Self::SharedItem(b) => b.tokens_no_parenthesis(shared, state),
            _ => self.tokens(shared, state),
        }
    }
    /// Java `tokensBool` dispatch.
    #[must_use]
    pub fn tokens_bool(
        &self,
        self_id: ItemId,
        shared: &SharedContext,
        state: &RenderState,
    ) -> ItemTokens {
        match self {
            Self::SharedItem(b) => b.tokens_bool(self_id, shared, state),
            _ => self.tokens_try_coerce(self_id, shared, state, "Boolean", false),
        }
    }
    /// Java `to_source_ignore_return_value` dispatch.
    pub fn to_source_ignore_return_value(
        &self,
        self_id: ItemId,
        local_data: &mut SourceGeneratorLocalData,
        generator: &mut dyn SourceGenerator,
    ) -> Result<Vec<SourceId>, CompilationException> {
        match self {
            Self::SharedItem(b) => b.to_source_ignore_return_value(self_id, local_data, generator),
            _ => defaults::to_source_ignore_return_value(self_id, local_data, generator),
        }
    }
    /// Java `to_source_binary` dispatch.
    #[must_use]
    pub fn to_source_binary(&self, op: &dyn BinaryOp, action: SourceId) -> Vec<SourceId> {
        match self {
            Self::SharedItem(b) => b.to_source_binary(op, action),
            _ => Vec::new(),
        }
    }
    /// Java `visitRecursively` dispatch.
    pub fn visit_recursively(
        &self,
        self_id: ItemId,
        visitor: &mut dyn GraphTargetVisitorInterface,
    ) {
        match self {
            Self::SharedItem(b) => b.visit_recursively(self_id, visitor),
            _ => helpers::visit_recursively(self, visitor),
        }
    }
    /// Java `visitRecursivelyNoBlock` dispatch.
    pub fn visit_recursively_no_block(
        &self,
        self_id: ItemId,
        visitor: &mut dyn GraphTargetRecursiveVisitorInterface,
    ) {
        match self {
            Self::SharedItem(b) => b.visit_recursively_no_block(self_id, visitor),
            _ => helpers::visit_recursively_no_block(self_id, visitor),
        }
    }
    /// Java `getAllSubItems` dispatch.
    #[must_use]
    pub fn get_all_sub_items(&self) -> Vec<ItemId> {
        match self {
            Self::AndItem(b) => <AndItem as BinaryOp>::get_all_sub_items(b),
            Self::OrItem(b) => <OrItem as BinaryOp>::get_all_sub_items(b),
            Self::SharedItem(b) => b.get_all_sub_items(),
            _ => helpers::get_all_sub_items(self),
        }
    }
    /// Java `getAllSubItemsRecursively` dispatch.
    #[must_use]
    pub fn get_all_sub_items_recursively(&self) -> Vec<ItemId> {
        match self {
            Self::SharedItem(b) => b.get_all_sub_items_recursively(),
            _ => helpers::get_all_sub_items_recursively(self),
        }
    }
}
