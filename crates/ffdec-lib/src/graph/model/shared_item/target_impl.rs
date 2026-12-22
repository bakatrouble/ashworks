// SPDX-License-Identifier: LGPL-3.0-or-later
//! `GraphTargetItem`/`SimpleValue` delegation for
//! `SharedItem` (split for the <400-line layout limit).

use std::any::Any;

use crate::flash::EcmaValue;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;

use super::SharedItem;

impl GraphTargetItem for SharedItem {
    fn is_shared_carrier(&self) -> bool {
        true
    }

    fn shared_inner_rc(&self) -> Option<crate::graph::item_arena::ItemRc> {
        if self.spare.is_none() {
            Some(self.inner.clone())
        } else {
            None
        }
    }

    fn as_any(&self) -> &dyn Any {
        self.effective().as_any()
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self.effective_mut().as_any_mut()
    }

    fn base(&self) -> &TargetBase {
        self.effective().base()
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        self.effective_mut().base_mut()
    }

    fn tokens(&self, local_data: &LocalData) -> crate::graph::item_tokens::ItemTokens {
        self.effective().tokens(local_data)
    }

    fn has_return_value(&self) -> bool {
        self.effective().has_return_value()
    }

    fn return_type(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self.effective().return_type(self_id)
    }

    fn arena_deep_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        self.effective().arena_deep_copy(arena)
    }

    fn arena_shallow_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        let spare = self.spare.as_ref().map(|spare| {
            let id = spare.as_ref().arena_shallow_copy(arena);
            arena.take_box(id)
        });
        arena.alloc(Box::new(Self {
            inner: self.inner.clone(),
            spare,
        }))
    }

    fn get_through_not_compilable<'a>(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
        self.effective().get_through_not_compilable(self_id)
    }

    fn has_side_effect(&self) -> bool {
        self.effective().has_side_effect()
    }

    fn get_first_part(&self) -> Option<crate::graph::graph_part::GraphPartRef> {
        self.effective().get_first_part()
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        self.effective().item_equals(other)
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        self.effective().value_equals(other)
    }

    fn get_precedence(&self) -> i32 {
        self.effective().get_precedence()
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

    fn get_src(&self) -> Option<crate::graph::item_arena::SourceId> {
        self.effective().get_src()
    }

    fn get_line_start_item(&self) -> Option<crate::graph::item_arena::SourceId> {
        self.effective().get_line_start_item()
    }

    fn get_pos(&self) -> i32 {
        self.effective().get_pos()
    }

    fn set_pos(&mut self, pos: i32) {
        self.effective_mut().set_pos(pos);
    }

    fn get_more_src(
        &mut self,
    ) -> &mut Vec<crate::graph::graph_source_item_pos::GraphSourceItemPos> {
        self.effective_mut().get_more_src()
    }

    fn get_needed_sources(&self) -> Vec<crate::graph::graph_source_item_pos::GraphSourceItemPos> {
        self.effective().get_needed_sources()
    }

    fn needs_semicolon(&self) -> bool {
        self.effective().needs_semicolon()
    }

    fn needs_new_line(&self) -> bool {
        self.effective().needs_new_line()
    }

    fn handles_new_line(&self) -> bool {
        self.effective().handles_new_line()
    }

    fn has_single_new_line_around(&self) -> bool {
        self.effective().has_single_new_line_around()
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

    fn get_line(&self) -> i32 {
        self.effective().get_line()
    }

    fn get_file(&self) -> Option<String> {
        self.effective().get_file()
    }

    fn visit_children(
        &self,
        visitor: &mut dyn crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface,
    ) {
        self.effective().visit_children(visitor);
    }

    fn visit_children_no_block(
        &self,
        visitor: &mut dyn crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface,
    ) {
        self.effective().visit_children_no_block(visitor);
    }

    fn get_not_coerced(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self.effective().get_not_coerced(self_id)
    }

    fn get_not_coerced_no_dup(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self.effective().get_not_coerced_no_dup(self_id)
    }

    fn get_through_register(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self.effective().get_through_register(self_id)
    }

    fn get_through_duplicate(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self.effective().get_through_duplicate(self_id)
    }

    fn tokens_no_parenthesis(
        &self,
        local_data: &LocalData,
    ) -> crate::graph::item_tokens::ItemTokens {
        self.effective().tokens_no_parenthesis(local_data)
    }

    fn tokens_try_with(
        &self,
        self_id: crate::graph::item_arena::ItemId,
        local_data: &LocalData,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) -> crate::graph::item_tokens::ItemTokens {
        self.effective()
            .tokens_try_with(self_id, local_data, implicit_coerce, no_parenthesis)
    }

    fn tokens_try_coerce(
        &self,
        self_id: crate::graph::item_arena::ItemId,
        local_data: &LocalData,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) -> crate::graph::item_tokens::ItemTokens {
        self.effective()
            .tokens_try_coerce(self_id, local_data, implicit_coerce, no_parenthesis)
    }

    fn tokens_bool(
        &self,
        self_id: crate::graph::item_arena::ItemId,
        local_data: &LocalData,
    ) -> crate::graph::item_tokens::ItemTokens {
        self.effective().tokens_bool(self_id, local_data)
    }

    fn to_source(
        &self,
        local_data: &mut crate::flash::source_generator_local_data::SourceGeneratorLocalData,
        generator: &mut dyn crate::graph::source_generator::SourceGenerator,
    ) -> Result<
        Vec<crate::graph::item_arena::SourceId>,
        crate::graph::compilation_exception::CompilationException,
    > {
        self.effective().to_source(local_data, generator)
    }

    fn to_source_binary(
        &self,
        op: &dyn crate::graph::model::binary_op::BinaryOp,
        action: crate::graph::item_arena::SourceId,
    ) -> Vec<crate::graph::item_arena::SourceId> {
        self.effective().to_source_binary(op, action)
    }

    fn invert(
        &self,
        src: Option<crate::graph::item_arena::SourceId>,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self.effective().invert(src, self_id)
    }

    fn simplify(
        &self,
        implicit_coerce: &str,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self.effective().simplify(implicit_coerce, self_id)
    }

    fn visit_recursively(
        &self,
        self_id: crate::graph::item_arena::ItemId,
        visitor: &mut dyn crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface,
    ) {
        self.effective().visit_recursively(self_id, visitor);
    }

    fn visit_recursively_no_block(
        &self,
        self_id: crate::graph::item_arena::ItemId,
        visitor: &mut dyn crate::graph::graph_target_recursive_visitor_interface::GraphTargetRecursiveVisitorInterface,
    ) {
        self.effective()
            .visit_recursively_no_block(self_id, visitor);
    }

    fn get_all_sub_items(&self) -> Vec<crate::graph::item_arena::ItemId> {
        self.effective().get_all_sub_items()
    }

    fn get_all_sub_items_recursively(&self) -> Vec<crate::graph::item_arena::ItemId> {
        self.effective().get_all_sub_items_recursively()
    }

    fn to_source_ignore_return_value(
        &self,
        self_id: crate::graph::item_arena::ItemId,
        local_data: &mut crate::flash::source_generator_local_data::SourceGeneratorLocalData,
        generator: &mut dyn crate::graph::source_generator::SourceGenerator,
    ) -> Result<
        Vec<crate::graph::item_arena::SourceId>,
        crate::graph::compilation_exception::CompilationException,
    > {
        self.effective()
            .to_source_ignore_return_value(self_id, local_data, generator)
    }
}

impl SimpleValue for SharedItem {
    fn is_simple_value(&self) -> bool {
        self.effective().is_simple_value()
    }
}
