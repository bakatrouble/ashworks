// SPDX-License-Identifier: LGPL-3.0-or-later
//! `GraphTargetItem` trait (Java `GraphTargetItem`):
//! every closed-enum item type implements it, and
//! `enum_dispatch` forwards each method on `GraphItem`
//! to the boxed concrete item. Default bodies are the
//! former generated-dispatch fallbacks (Java trait
//! defaults): types without an override get exactly
//! the behavior the dispatch tables gave them.

use std::any::Any;

use enum_dispatch::enum_dispatch;

use crate::flash::source_generator_local_data::SourceGeneratorLocalData;
use crate::graph::compilation_exception::CompilationException;
use crate::graph::eval_value::EcmaValue;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::TargetBase;
use crate::graph::graph_target_item::default_needed_sources;
use crate::graph::graph_target_item::defaults;
use crate::graph::graph_target_item::simplify_something;
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::RenderState;
use crate::graph::model::local_data::SharedContext;
use crate::graph::source_generator::SourceGenerator;
use crate::graph::unit_arena::must_source_rc;

/// Closed-enum item operations (Java `GraphTargetItem`).
#[enum_dispatch]
pub trait GraphTargetItem {
    /// Shared base state (Java base-class fields).
    fn base(&self) -> &TargetBase;
    /// Mutable shared base state.
    fn base_mut(&mut self) -> &mut TargetBase;

    /// Token-tree rendering (Java `tokens`).
    fn tokens(&self, _shared: &SharedContext, _state: &RenderState) -> ItemTokens {
        ItemTokens::empty(true)
    }
    /// Java `tokensTryWith` default (`appendTry` funnel).
    fn tokens_try_with(
        &self,
        self_id: ItemId,
        shared: &SharedContext,
        state: &RenderState,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) -> ItemTokens {
        defaults::try_with_tokens(self_id, shared, state, implicit_coerce, no_parenthesis)
    }
    /// Java `tokensTryCoerce` default.
    fn tokens_try_coerce(
        &self,
        self_id: ItemId,
        shared: &SharedContext,
        state: &RenderState,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) -> ItemTokens {
        self.tokens_try_with(self_id, shared, state, implicit_coerce, no_parenthesis)
    }

    /// Visit child items (Java `visitChildren` default:
    /// the base value only).
    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        defaults::visit_children(self.base(), visitor);
    }
    /// Java `visitChildrenNoBlock` default.
    fn visit_children_no_block(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        self.visit_children(visitor);
    }

    /// Needed source items (Java `getNeededSources` default).
    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        default_needed_sources(self.base())
    }
    /// First graph part (Java `getFirstPart` default).
    fn get_first_part(&self) -> Option<GraphPartRef> {
        defaults::first_part(self.base())
    }
    /// Java `getSrc` default: the source instruction.
    fn get_src(&self) -> Option<SourceId> {
        self.base().src
    }
    /// Java `getLineStartItem` default.
    fn get_line_start_item(&self) -> Option<SourceId> {
        self.base().line_start_item
    }
    /// Java `getPos` default: the output position.
    fn get_pos(&self) -> i32 {
        self.base().pos
    }
    /// Java `getPrecedence` default.
    fn get_precedence(&self) -> i32 {
        self.base().precedence
    }
    /// Java `getLine` default: the source instruction's line.
    fn get_line(&self) -> i32 {
        self.base()
            .src
            .as_ref()
            .map_or(0, |src| must_source_rc(*src).get_line())
    }

    /// Deep arena copy (Java `arenaDeepCopy` engine).
    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId;
    /// Shallow arena copy (Java `arenaShallowCopy`).
    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId;

    /// Whether the item produces a value (Java `hasReturnValue`).
    fn has_return_value(&self) -> bool;
    /// Return-type item (Java `returnType`).
    fn return_type(&self, self_id: ItemId) -> ItemId;

    /// Java `hasSideEffect` default: no side effect.
    fn has_side_effect(&self) -> bool {
        false
    }
    /// Java `isCompileTime` default.
    fn is_compile_time(&self) -> bool {
        false
    }
    /// Java `isVariableComputed` default.
    fn is_variable_computed(&self) -> bool {
        false
    }
    /// Java `isConvertedCompileTime` default.
    fn is_converted_compile_time(&self) -> bool {
        self.is_compile_time()
    }
    /// Java `isEmpty` default.
    fn is_empty(&self) -> bool {
        false
    }
    /// Java `needsSemicolon` default.
    fn needs_semicolon(&self) -> bool {
        true
    }
    /// Java `handlesNewLine` default.
    fn handles_new_line(&self) -> bool {
        false
    }

    /// Static evaluation result (Java `getResult` default: none).
    fn get_result(&self) -> Option<EcmaValue> {
        None
    }
    /// Java `getResultAsBoolean` default
    /// (GraphTargetItem.java:760-762 via `getResult`).
    fn get_result_as_boolean(&self) -> bool {
        self.get_result().is_some_and(|value| value.to_boolean())
    }
    /// Java `getResultAsString` default
    /// (GraphTargetItem.java:751-753 via `getResult`).
    fn get_result_as_string(&self) -> String {
        self.get_result()
            .map_or_else(|| "null".to_string(), |value| value.to_string_value())
    }
    /// Java `getAsLong` default.
    fn get_as_long(&self) -> i64 {
        0
    }

    /// Structural equality (Java `itemEquals` default: false,
    /// except where a type overrides).
    fn item_equals(&self, _other: &ItemRc) -> bool {
        false
    }
    /// Java `valueEquals` default: structural equality.
    fn value_equals(&self, other: &ItemRc) -> bool {
        self.item_equals(other)
    }

    /// Java `getNotCoerced` default: the item itself.
    fn get_not_coerced(&self, self_id: ItemId) -> ItemId {
        self_id
    }
    /// Java `getNotCoercedNoDup` default: the item itself.
    fn get_not_coerced_no_dup(&self, self_id: ItemId) -> ItemId {
        self_id
    }
    /// Java `getThroughRegister` default: the item itself.
    fn get_through_register(&self, self_id: ItemId) -> ItemId {
        self_id
    }
    /// Java `getThroughDuplicate` default: the item itself.
    fn get_through_duplicate(&self, self_id: ItemId) -> ItemId {
        self_id
    }
    /// Java `getThroughNotCompilable` default: the item itself.
    fn get_through_not_compilable(&self, self_id: ItemId) -> Option<ItemId> {
        Some(self_id)
    }

    /// Java `invert` default (wrap in `NotItem`).
    fn invert(&self, src: Option<SourceId>, self_id: ItemId) -> ItemId {
        defaults::invert(self_id, src)
    }
    /// Java `simplify` default (coerce-aware simplification).
    fn simplify(&self, implicit_coerce: &str, self_id: ItemId) -> ItemId {
        simplify_something(self_id, implicit_coerce)
    }

    /// Java `toSource` default: no source generated (the
    /// `SourceGenerator` backends are out of ffdec-lib scope).
    fn to_source(
        &self,
        _local_data: &mut SourceGeneratorLocalData,
        _generator: &mut dyn SourceGenerator,
    ) -> Result<Vec<SourceId>, CompilationException> {
        Ok(Vec::new())
    }

    /// The item as `Any` (engine of `GraphItem::as_item`).
    fn item_as_any(&self) -> &dyn Any
    where
        Self: 'static + Sized,
    {
        self
    }
    /// The item as `Any` mutably (engine of
    /// `GraphItem::downcast_mut`).
    fn item_as_any_mut(&mut self) -> &mut dyn Any
    where
        Self: 'static + Sized,
    {
        self
    }
}
