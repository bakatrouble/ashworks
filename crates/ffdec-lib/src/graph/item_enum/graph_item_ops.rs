// SPDX-License-Identifier: LGPL-3.0-or-later
//! Inherent `GraphItem` API: thin wrappers over the
//! `enum_dispatch`-generated `GraphTargetItem`
//! forwarding, plus the generic downcasts. The
//! `SharedItem` carrier rule (downcasts see through
//! to the effective item unless `T` is `SharedItem`
//! itself) stays plain code here.

use std::any::TypeId;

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
use crate::graph::model::shared_item::SharedItem;
use crate::graph::source_generator::SourceGenerator;
use crate::graph::source_generator_local_data::SourceGeneratorLocalData;

use super::GraphItem;

impl GraphItem {
    /// Item as `T`, if present (Java `getClass()` downcast).
    #[must_use]
    pub fn as_item<T: 'static>(&self) -> Option<&T> {
        match self {
            Self::SharedItem(shared) if TypeId::of::<T>() != TypeId::of::<SharedItem>() => {
                return shared.effective().as_item::<T>();
            }
            _ => {}
        }
        self.item_as_any().downcast_ref::<T>()
    }

    /// Item as `T` mutably, if present (Java `getClass()`
    /// downcast).
    pub fn downcast_mut<T: 'static>(&mut self) -> Option<&mut T> {
        if TypeId::of::<T>() == TypeId::of::<SharedItem>() {
            return self.item_as_any_mut().downcast_mut::<T>();
        }
        match self {
            Self::SharedItem(shared) => shared.effective_mut().downcast_mut::<T>(),
            _ => self.item_as_any_mut().downcast_mut::<T>(),
        }
    }

    /// Shared base state (Java base-class fields).
    #[must_use]
    pub fn base(&self) -> &TargetBase {
        <Self as GraphTargetItem>::base(self)
    }
    /// Mutable shared base state.
    pub fn base_mut(&mut self) -> &mut TargetBase {
        <Self as GraphTargetItem>::base_mut(self)
    }
    /// Token-tree rendering (Java `tokens`).
    #[must_use]
    pub fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        <Self as GraphTargetItem>::tokens(self, shared, state)
    }
    /// Java `tokensTryWith`.
    #[must_use]
    pub fn tokens_try_with(
        &self,
        self_id: ItemId,
        shared: &SharedContext,
        state: &RenderState,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) -> ItemTokens {
        <Self as GraphTargetItem>::tokens_try_with(
            self,
            self_id,
            shared,
            state,
            implicit_coerce,
            no_parenthesis,
        )
    }
    /// Java `tokensTryCoerce`.
    #[must_use]
    pub fn tokens_try_coerce(
        &self,
        self_id: ItemId,
        shared: &SharedContext,
        state: &RenderState,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) -> ItemTokens {
        <Self as GraphTargetItem>::tokens_try_coerce(
            self,
            self_id,
            shared,
            state,
            implicit_coerce,
            no_parenthesis,
        )
    }
    /// Visit child items (Java `visitChildren`).
    pub fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        <Self as GraphTargetItem>::visit_children(self, visitor);
    }
    /// Java `visitChildrenNoBlock`.
    pub fn visit_children_no_block(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        <Self as GraphTargetItem>::visit_children_no_block(self, visitor);
    }
    /// Needed source items (Java `getNeededSources`).
    #[must_use]
    pub fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        <Self as GraphTargetItem>::get_needed_sources(self)
    }
    /// First graph part (Java `getFirstPart`).
    #[must_use]
    pub fn get_first_part(&self) -> Option<GraphPartRef> {
        <Self as GraphTargetItem>::get_first_part(self)
    }
    /// Deep arena copy (Java `arenaDeepCopy` dispatch).
    #[must_use]
    pub fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        <Self as GraphTargetItem>::arena_deep_copy(self, arena)
    }
    /// Shallow arena copy (Java `arenaShallowCopy` dispatch).
    #[must_use]
    pub fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        <Self as GraphTargetItem>::arena_shallow_copy(self, arena)
    }
    /// Whether the item produces a value (Java
    /// `hasReturnValue`).
    #[must_use]
    pub fn has_return_value(&self) -> bool {
        <Self as GraphTargetItem>::has_return_value(self)
    }
    /// Return-type item (Java `returnType` dispatch).
    #[must_use]
    pub fn return_type(&self, self_id: ItemId) -> ItemId {
        <Self as GraphTargetItem>::return_type(self, self_id)
    }
    /// Java `hasSideEffect`.
    #[must_use]
    pub fn has_side_effect(&self) -> bool {
        <Self as GraphTargetItem>::has_side_effect(self)
    }
    /// Java `isCompileTime`.
    #[must_use]
    pub fn is_compile_time(&self) -> bool {
        <Self as GraphTargetItem>::is_compile_time(self)
    }
    /// Java `isVariableComputed`.
    #[must_use]
    pub fn is_variable_computed(&self) -> bool {
        <Self as GraphTargetItem>::is_variable_computed(self)
    }
    /// Java `isConvertedCompileTime`.
    #[must_use]
    pub fn is_converted_compile_time(&self) -> bool {
        <Self as GraphTargetItem>::is_converted_compile_time(self)
    }
    /// Java `isEmpty`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        <Self as GraphTargetItem>::is_empty(self)
    }
    /// Java `needsSemicolon`.
    #[must_use]
    pub fn needs_semicolon(&self) -> bool {
        <Self as GraphTargetItem>::needs_semicolon(self)
    }
    /// Java `handlesNewLine`.
    #[must_use]
    pub fn handles_new_line(&self) -> bool {
        <Self as GraphTargetItem>::handles_new_line(self)
    }
    /// Static evaluation result (Java `getResult`).
    #[must_use]
    pub fn get_result(&self) -> Option<EcmaValue> {
        <Self as GraphTargetItem>::get_result(self)
    }
    /// Java `getResultAsBoolean`.
    #[must_use]
    pub fn get_result_as_boolean(&self) -> bool {
        <Self as GraphTargetItem>::get_result_as_boolean(self)
    }
    /// Java `getResultAsString`.
    #[must_use]
    pub fn get_result_as_string(&self) -> String {
        <Self as GraphTargetItem>::get_result_as_string(self)
    }
    /// Java `getAsLong`.
    #[must_use]
    pub fn get_as_long(&self) -> i64 {
        <Self as GraphTargetItem>::get_as_long(self)
    }
    /// Java `itemEquals`.
    #[must_use]
    pub fn item_equals(&self, other: &ItemRc) -> bool {
        <Self as GraphTargetItem>::item_equals(self, other)
    }
    /// Java `valueEquals`.
    #[must_use]
    pub fn value_equals(&self, other: &ItemRc) -> bool {
        <Self as GraphTargetItem>::value_equals(self, other)
    }
    /// Java `getNotCoerced`.
    #[must_use]
    pub fn get_not_coerced(&self, self_id: ItemId) -> ItemId {
        <Self as GraphTargetItem>::get_not_coerced(self, self_id)
    }
    /// Java `getNotCoercedNoDup`.
    #[must_use]
    pub fn get_not_coerced_no_dup(&self, self_id: ItemId) -> ItemId {
        <Self as GraphTargetItem>::get_not_coerced_no_dup(self, self_id)
    }
    /// Java `getThroughRegister`.
    #[must_use]
    pub fn get_through_register(&self, self_id: ItemId) -> ItemId {
        <Self as GraphTargetItem>::get_through_register(self, self_id)
    }
    /// Java `getThroughDuplicate`.
    #[must_use]
    pub fn get_through_duplicate(&self, self_id: ItemId) -> ItemId {
        <Self as GraphTargetItem>::get_through_duplicate(self, self_id)
    }
    /// Java `getThroughNotCompilable`.
    #[must_use]
    pub fn get_through_not_compilable(&self, self_id: ItemId) -> Option<ItemId> {
        <Self as GraphTargetItem>::get_through_not_compilable(self, self_id)
    }
    /// Java `invert`.
    #[must_use]
    pub fn invert(&self, src: Option<SourceId>, self_id: ItemId) -> ItemId {
        <Self as GraphTargetItem>::invert(self, src, self_id)
    }
    /// Java `simplify`.
    #[must_use]
    pub fn simplify(&self, implicit_coerce: &str, self_id: ItemId) -> ItemId {
        <Self as GraphTargetItem>::simplify(self, implicit_coerce, self_id)
    }
    /// Java `toSource` (only item types with a source
    /// override generate; the rest yield empty).
    pub fn to_source(
        &self,
        local_data: &mut SourceGeneratorLocalData,
        generator: &mut dyn SourceGenerator,
    ) -> Result<Vec<SourceId>, CompilationException> {
        <Self as GraphTargetItem>::to_source(self, local_data, generator)
    }
}
