// SPDX-License-Identifier: LGPL-3.0-or-later
//! `GraphTargetItem`/`SimpleValue` delegation for
//! `SharedItem` (split for the <400-line layout limit):
//! trait operations delegate to the effective item;
//! the remaining inherent operations (carrier queries
//! and enum-level fallbacks) stay inherent.

use crate::graph::eval_value::EcmaValue;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::graph_target_item::TargetBase;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;

use super::SharedItem;
use crate::graph::compilation_exception::CompilationException;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_recursive_visitor_interface::GraphTargetRecursiveVisitorInterface;
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::source_generator::SourceGenerator;
use crate::graph::source_generator_local_data::SourceGeneratorLocalData;

impl SharedItem {
    pub(crate) fn is_shared_carrier() -> bool {
        true
    }

    pub(crate) fn shared_inner_rc(&self) -> Option<ItemRc> {
        if self.spare.is_none() {
            Some(self.inner.clone())
        } else {
            None
        }
    }

    pub(crate) fn get_precedence(&self) -> i32 {
        self.effective().get_precedence()
    }

    pub(crate) fn needs_new_line(&self) -> bool {
        self.effective().needs_new_line()
    }

    pub(crate) fn has_single_new_line_around(&self) -> bool {
        self.effective().has_single_new_line_around()
    }

    pub(crate) fn get_src(&self) -> Option<SourceId> {
        self.effective().get_src()
    }

    pub(crate) fn get_line_start_item(&self) -> Option<SourceId> {
        self.effective().get_line_start_item()
    }

    pub(crate) fn get_pos(&self) -> i32 {
        self.effective().get_pos()
    }

    pub(crate) fn set_pos(&mut self, pos: i32) {
        self.effective_mut().set_pos(pos);
    }

    pub(crate) fn get_more_src(&mut self) -> &mut Vec<GraphSourceItemPos> {
        self.effective_mut().get_more_src()
    }

    pub(crate) fn get_line(&self) -> i32 {
        self.effective().get_line()
    }

    pub(crate) fn get_file(&self) -> Option<String> {
        self.effective().get_file()
    }

    pub(crate) fn tokens_no_parenthesis(
        &self,
        shared: &SharedContext,
        state: &RenderState,
    ) -> ItemTokens {
        self.effective().tokens_no_parenthesis(shared, state)
    }

    pub(crate) fn tokens_bool(
        &self,
        self_id: ItemId,
        shared: &SharedContext,
        state: &RenderState,
    ) -> ItemTokens {
        self.effective().tokens_bool(self_id, shared, state)
    }

    pub(crate) fn to_source_binary(&self, op: &dyn BinaryOp, action: SourceId) -> Vec<SourceId> {
        self.effective().to_source_binary(op, action)
    }

    pub(crate) fn visit_recursively(
        &self,
        self_id: ItemId,
        visitor: &mut dyn GraphTargetVisitorInterface,
    ) {
        self.effective().visit_recursively(self_id, visitor);
    }

    pub(crate) fn visit_recursively_no_block(
        &self,
        self_id: ItemId,
        visitor: &mut dyn GraphTargetRecursiveVisitorInterface,
    ) {
        self.effective()
            .visit_recursively_no_block(self_id, visitor);
    }

    pub(crate) fn get_all_sub_items(&self) -> Vec<ItemId> {
        self.effective().get_all_sub_items()
    }

    pub(crate) fn get_all_sub_items_recursively(&self) -> Vec<ItemId> {
        self.effective().get_all_sub_items_recursively()
    }

    pub(crate) fn to_source_ignore_return_value(
        &self,
        self_id: ItemId,
        local_data: &mut SourceGeneratorLocalData,
        generator: &mut dyn SourceGenerator,
    ) -> Result<Vec<SourceId>, CompilationException> {
        self.effective()
            .to_source_ignore_return_value(self_id, local_data, generator)
    }
}

impl GraphTargetItem for SharedItem {
    fn base(&self) -> &TargetBase {
        self.effective().base()
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        self.effective_mut().base_mut()
    }

    fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        self.effective().tokens(shared, state)
    }

    fn has_return_value(&self) -> bool {
        self.effective().has_return_value()
    }

    fn return_type(&self, self_id: ItemId) -> ItemId {
        self.effective().return_type(self_id)
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        self.effective().arena_deep_copy(arena)
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        let spare = self.spare.as_ref().map(|spare| {
            let id = spare.arena_shallow_copy(arena);
            arena.take_box(id)
        });
        arena.alloc(Box::new(Self {
            inner: self.inner.clone(),
            spare,
        }))
    }

    fn get_through_not_compilable(&self, self_id: ItemId) -> Option<ItemId> {
        self.effective().get_through_not_compilable(self_id)
    }

    fn has_side_effect(&self) -> bool {
        self.effective().has_side_effect()
    }

    fn get_first_part(&self) -> Option<GraphPartRef> {
        self.effective().get_first_part()
    }

    fn get_src(&self) -> Option<SourceId> {
        self.effective().get_src()
    }

    fn get_line_start_item(&self) -> Option<SourceId> {
        self.effective().get_line_start_item()
    }

    fn get_pos(&self) -> i32 {
        self.effective().get_pos()
    }

    fn get_precedence(&self) -> i32 {
        self.effective().get_precedence()
    }

    fn get_line(&self) -> i32 {
        self.effective().get_line()
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        self.effective().item_equals(other)
    }

    fn value_equals(&self, other: &ItemRc) -> bool {
        self.effective().value_equals(other)
    }

    fn is_empty(&self) -> bool {
        self.effective().is_empty()
    }

    fn is_compile_time(&self) -> bool {
        self.effective().is_compile_time()
    }

    fn is_converted_compile_time(&self) -> bool {
        self.effective().is_converted_compile_time()
    }

    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        self.effective().get_needed_sources()
    }

    fn needs_semicolon(&self) -> bool {
        self.effective().needs_semicolon()
    }

    fn handles_new_line(&self) -> bool {
        self.effective().handles_new_line()
    }

    fn is_variable_computed(&self) -> bool {
        self.effective().is_variable_computed()
    }

    fn get_result(&self) -> Option<EcmaValue> {
        self.effective().get_result()
    }

    fn get_result_as_boolean(&self) -> bool {
        self.effective().get_result_as_boolean()
    }

    fn get_result_as_string(&self) -> String {
        self.effective().get_result_as_string()
    }

    fn get_as_long(&self) -> i64 {
        self.effective().get_as_long()
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        self.effective().visit_children(visitor);
    }

    fn visit_children_no_block(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        self.effective().visit_children_no_block(visitor);
    }

    fn get_not_coerced(&self, self_id: ItemId) -> ItemId {
        self.effective().get_not_coerced(self_id)
    }

    fn get_not_coerced_no_dup(&self, self_id: ItemId) -> ItemId {
        self.effective().get_not_coerced_no_dup(self_id)
    }

    fn get_through_register(&self, self_id: ItemId) -> ItemId {
        self.effective().get_through_register(self_id)
    }

    fn get_through_duplicate(&self, self_id: ItemId) -> ItemId {
        self.effective().get_through_duplicate(self_id)
    }

    fn tokens_try_with(
        &self,
        self_id: ItemId,
        shared: &SharedContext,
        state: &RenderState,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) -> ItemTokens {
        self.effective()
            .tokens_try_with(self_id, shared, state, implicit_coerce, no_parenthesis)
    }

    fn tokens_try_coerce(
        &self,
        self_id: ItemId,
        shared: &SharedContext,
        state: &RenderState,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) -> ItemTokens {
        self.effective()
            .tokens_try_coerce(self_id, shared, state, implicit_coerce, no_parenthesis)
    }

    fn to_source(
        &self,
        local_data: &mut SourceGeneratorLocalData,
        generator: &mut dyn SourceGenerator,
    ) -> Result<Vec<SourceId>, CompilationException> {
        self.effective().to_source(local_data, generator)
    }

    fn invert(&self, src: Option<SourceId>, self_id: ItemId) -> ItemId {
        self.effective().invert(src, self_id)
    }

    fn simplify(&self, implicit_coerce: &str, self_id: ItemId) -> ItemId {
        self.effective().simplify(implicit_coerce, self_id)
    }
}

impl SimpleValue for SharedItem {
    fn is_simple_value(&self) -> bool {
        self.effective().is_simple_value()
    }
}
