// SPDX-License-Identifier: LGPL-3.0-or-later
//! `Box<T>` forwarding for the dispatched traits:
//! `GraphItem` variants box their item type uniformly,
//! so the boxed payload forwards every operation to
//! the concrete item (one generic impl per trait).

use std::any::Any;

use crate::flash::source_generator_local_data::SourceGeneratorLocalData;
use crate::graph::compilation_exception::CompilationException;
use crate::graph::eval_value::EcmaValue;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::graph_target_item::TargetBase;
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::RenderState;
use crate::graph::model::local_data::SharedContext;
use crate::graph::simple_value::SimpleValue;
use crate::graph::source_generator::SourceGenerator;

impl<T: GraphTargetItem + 'static> GraphTargetItem for Box<T> {
    fn base(&self) -> &TargetBase {
        <T as GraphTargetItem>::base(&**self)
    }
    fn base_mut(&mut self) -> &mut TargetBase {
        <T as GraphTargetItem>::base_mut(&mut **self)
    }
    fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        <T as GraphTargetItem>::tokens(&**self, shared, state)
    }
    fn tokens_try_with(
        &self,
        self_id: ItemId,
        shared: &SharedContext,
        state: &RenderState,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) -> ItemTokens {
        <T as GraphTargetItem>::tokens_try_with(
            &**self,
            self_id,
            shared,
            state,
            implicit_coerce,
            no_parenthesis,
        )
    }
    fn tokens_try_coerce(
        &self,
        self_id: ItemId,
        shared: &SharedContext,
        state: &RenderState,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) -> ItemTokens {
        <T as GraphTargetItem>::tokens_try_coerce(
            &**self,
            self_id,
            shared,
            state,
            implicit_coerce,
            no_parenthesis,
        )
    }
    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        <T as GraphTargetItem>::visit_children(&**self, visitor);
    }
    fn visit_children_no_block(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        <T as GraphTargetItem>::visit_children_no_block(&**self, visitor);
    }
    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        <T as GraphTargetItem>::get_needed_sources(&**self)
    }
    fn get_first_part(&self) -> Option<GraphPartRef> {
        <T as GraphTargetItem>::get_first_part(&**self)
    }
    fn get_src(&self) -> Option<SourceId> {
        <T as GraphTargetItem>::get_src(&**self)
    }
    fn get_line_start_item(&self) -> Option<SourceId> {
        <T as GraphTargetItem>::get_line_start_item(&**self)
    }
    fn get_pos(&self) -> i32 {
        <T as GraphTargetItem>::get_pos(&**self)
    }
    fn get_precedence(&self) -> i32 {
        <T as GraphTargetItem>::get_precedence(&**self)
    }
    fn get_line(&self) -> i32 {
        <T as GraphTargetItem>::get_line(&**self)
    }
    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        <T as GraphTargetItem>::arena_deep_copy(&**self, arena)
    }
    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        <T as GraphTargetItem>::arena_shallow_copy(&**self, arena)
    }
    fn has_return_value(&self) -> bool {
        <T as GraphTargetItem>::has_return_value(&**self)
    }
    fn return_type(&self, self_id: ItemId) -> ItemId {
        <T as GraphTargetItem>::return_type(&**self, self_id)
    }
    fn has_side_effect(&self) -> bool {
        <T as GraphTargetItem>::has_side_effect(&**self)
    }
    fn is_compile_time(&self) -> bool {
        <T as GraphTargetItem>::is_compile_time(&**self)
    }
    fn is_variable_computed(&self) -> bool {
        <T as GraphTargetItem>::is_variable_computed(&**self)
    }
    fn is_converted_compile_time(&self) -> bool {
        <T as GraphTargetItem>::is_converted_compile_time(&**self)
    }
    fn is_empty(&self) -> bool {
        <T as GraphTargetItem>::is_empty(&**self)
    }
    fn needs_semicolon(&self) -> bool {
        <T as GraphTargetItem>::needs_semicolon(&**self)
    }
    fn handles_new_line(&self) -> bool {
        <T as GraphTargetItem>::handles_new_line(&**self)
    }
    fn get_result(&self) -> Option<EcmaValue> {
        <T as GraphTargetItem>::get_result(&**self)
    }
    fn get_result_as_boolean(&self) -> bool {
        <T as GraphTargetItem>::get_result_as_boolean(&**self)
    }
    fn get_result_as_string(&self) -> String {
        <T as GraphTargetItem>::get_result_as_string(&**self)
    }
    fn get_as_long(&self) -> i64 {
        <T as GraphTargetItem>::get_as_long(&**self)
    }
    fn item_equals(&self, other: &ItemRc) -> bool {
        <T as GraphTargetItem>::item_equals(&**self, other)
    }
    fn value_equals(&self, other: &ItemRc) -> bool {
        <T as GraphTargetItem>::value_equals(&**self, other)
    }
    fn get_not_coerced(&self, self_id: ItemId) -> ItemId {
        <T as GraphTargetItem>::get_not_coerced(&**self, self_id)
    }
    fn get_not_coerced_no_dup(&self, self_id: ItemId) -> ItemId {
        <T as GraphTargetItem>::get_not_coerced_no_dup(&**self, self_id)
    }
    fn get_through_register(&self, self_id: ItemId) -> ItemId {
        <T as GraphTargetItem>::get_through_register(&**self, self_id)
    }
    fn get_through_duplicate(&self, self_id: ItemId) -> ItemId {
        <T as GraphTargetItem>::get_through_duplicate(&**self, self_id)
    }
    fn get_through_not_compilable(&self, self_id: ItemId) -> Option<ItemId> {
        <T as GraphTargetItem>::get_through_not_compilable(&**self, self_id)
    }
    fn invert(&self, src: Option<SourceId>, self_id: ItemId) -> ItemId {
        <T as GraphTargetItem>::invert(&**self, src, self_id)
    }
    fn simplify(&self, implicit_coerce: &str, self_id: ItemId) -> ItemId {
        <T as GraphTargetItem>::simplify(&**self, implicit_coerce, self_id)
    }
    fn to_source(
        &self,
        local_data: &mut SourceGeneratorLocalData,
        generator: &mut dyn SourceGenerator,
    ) -> Result<Vec<SourceId>, CompilationException> {
        <T as GraphTargetItem>::to_source(&**self, local_data, generator)
    }
    fn item_as_any(&self) -> &dyn Any {
        &**self
    }
    fn item_as_any_mut(&mut self) -> &mut dyn Any {
        &mut **self
    }
}

impl<T: SimpleValue> SimpleValue for Box<T> {
    fn is_simple_value(&self) -> bool {
        <T as SimpleValue>::is_simple_value(&**self)
    }
}
