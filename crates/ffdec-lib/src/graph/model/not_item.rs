// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.NotItem`: logical NOT.
//!
//! Java `toString(..., implicitCoerce, noParenthesis)` override
//! (Boolean coerce + nested NotItem elision) landed with the
//! `append_try_coerce` trait hook in 6e-106 and fires under
//! both entry names (`append_try_coerce` + the
//! span-funnel `append_try_with`); the plain
//! `appendTo` (operator + value) is ported via
//! `UnaryOpItemBase`. `getResultAsBoolean` in Java uses
//! `value.getResultAsBoolean()` (EcmaScript.toBoolean of the raw
//! result); here `get_result()` of the value converted with
//! `EcmaValue::to_boolean`, `None` treated as Java `null` ->
//! `toBoolean(null)` is false in EcmaScript.as2 semantics used by
//! FFDec's `EcmaScript.toBoolean(null)`.

use std::any::Any;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::action::model::operations::inverted::Inverted;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_UNARY, TargetBase};
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::logical_op_item::LogicalOpItem;
use crate::graph::model::unary_op::UnaryOp;
use crate::graph::model::unary_op_item::UnaryOpItemBase;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Logical NOT (Java `NotItem`).
#[derive(Debug)]
pub struct NotItem {
    unary: UnaryOpItemBase,
}

impl NotItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            unary: self.unary.arena_copy_mapped(arena),
        }
    }
}

impl NotItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            unary: self.unary.arena_copy(),
        }
    }
}

impl NotItem {
    /// Constructs a NOT item (Java constructor).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        value: crate::graph::item_arena::ItemId,
    ) -> Self {
        Self {
            unary: UnaryOpItemBase::new(
                dialect,
                instruction,
                line_start_ins,
                PRECEDENCE_UNARY,
                Some(value),
                "!",
                Some("Boolean".to_string()),
            ),
        }
    }

    /// Shared unary-operation state.
    #[must_use]
    pub fn unary_base(&self) -> &UnaryOpItemBase {
        &self.unary
    }

    /// The original value (Java `getOriginal()`).
    #[must_use]
    pub fn get_original(&self) -> Option<crate::graph::item_arena::ItemId> {
        self.unary.value()
    }

    /// Inner value when elision applies (Java NotItem.toString:
    /// Boolean context + nested NotItem -> its value).
    fn elided_value(&self) -> Option<crate::graph::item_arena::ItemId> {
        let inner = self.get_original()?;
        let rc = crate::graph::item_arena::item_rc(inner)?;
        let not_inner = rc.as_any().downcast_ref::<NotItem>()?;
        not_inner.get_original()
    }

    /// Java static `NotItem.getResult(Object)`: negated ECMAScript
    /// truthiness of the given value.
    pub fn result_of(value: Option<&EcmaValue>) -> EcmaValue {
        EcmaValue::Bool(!value.is_some_and(EcmaValue::to_boolean))
    }
}

impl SimpleValue for NotItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl LogicalOpItem for NotItem {
    fn invert(
        &self,
        _src: Option<crate::graph::item_arena::SourceId>,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        // Java invert(src):
        // - value is NotItem -> return the inner item (!!x -> !x is
        //   handled by returning value.value through the inner Not)
        // - value's return type is not Boolean and value is not a
        //   DuplicateItem -> !!this (put !! for toBoolean conversion)
        // - else return value itself.
        let value = self.unary.value();
        if let Some(value_id) = value {
            let value_item = crate::graph::unit_arena::must_rc(value_id);
            if value_item.as_any().downcast_ref::<NotItem>().is_some() {
                // Java: `return value;` — the inner NotItem itself
                // (!!x inverted is !x).
                return value_id;
            }
            let is_duplicate = value_item
                .as_any()
                .downcast_ref::<DuplicateItem>()
                .is_some();
            if !crate::graph::item_arena::with_item(value_item.return_type(value_id), |item| {
                item.item_equals(&crate::graph::unit_arena::must_rc(
                    crate::graph::item_arena::alloc_current(Box::new(TypeItem::boolean())),
                ))
            })
            .unwrap_or_default()
                && !is_duplicate
            {
                return crate::graph::item_arena::alloc_current(Box::new(NotItem::new(
                    self.unary.base().dialect.clone(),
                    None,
                    None,
                    self_id,
                )));
            }
            return value_id;
        }
        self_id
    }
}

impl Inverted for NotItem {
    fn invert(
        &self,
        src: Option<crate::graph::item_arena::SourceId>,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        <Self as LogicalOpItem>::invert(self, src, self_id)
    }
}

impl GraphTargetItem for NotItem {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        self.unary.base()
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        self.unary.base_mut()
    }

    fn tokens(&self, local_data: &LocalData) -> crate::graph::item_tokens::ItemTokens {
        self.unary.tokens_unary(local_data)
    }

    fn is_compile_time(&self) -> bool {
        self.unary.value().is_some_and(|__value_id| {
            crate::graph::item_arena::with_item(__value_id, |item| {
                super::super::graph_target_item::GraphTargetItem::is_compile_time(item)
            })
            .unwrap_or(false)
        })
    }

    /// Token funnel entry (same Java `toString` override
    /// as `tokens_try_coerce` below): Boolean-coerce nested
    /// NOT elision, else the defaults funnel.
    fn tokens_try_with(
        &self,
        self_id: crate::graph::item_arena::ItemId,
        local_data: &LocalData,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) -> crate::graph::item_tokens::ItemTokens {
        if implicit_coerce == "Boolean"
            && let Some(value_id) = self.elided_value()
            && let Some(value) = crate::graph::item_arena::item_rc(value_id)
        {
            return value.tokens_bool(value_id, local_data);
        }
        crate::graph::graph_target_item::defaults::try_with_tokens(
            self_id,
            local_data,
            implicit_coerce,
            no_parenthesis,
        )
    }

    fn tokens_try_coerce(
        &self,
        self_id: crate::graph::item_arena::ItemId,
        local_data: &LocalData,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) -> crate::graph::item_tokens::ItemTokens {
        // Java NotItem.toString: in a Boolean context a nested
        // NotItem elides (the explicit boolean conversion is
        // implicit) — print the inner value as Boolean.
        if implicit_coerce == "Boolean"
            && let Some(value_id) = self.elided_value()
            && let Some(value) = crate::graph::item_arena::item_rc(value_id)
        {
            return value.tokens_bool(value_id, local_data);
        }
        // Trait-default body (no trait-super call exists;
        // delegate to the free fn as other port helpers do).
        crate::graph::graph_target_item::defaults::try_with_tokens(
            self_id,
            local_data,
            implicit_coerce,
            no_parenthesis,
        )
    }

    fn get_result(&self) -> Option<EcmaValue> {
        // Java: !value.getResultAsBoolean() (via the
        // trait hook since 6e-104, so Class/This values
        // negate correctly).
        Some(EcmaValue::Bool(self.get_result_as_boolean()))
    }

    fn get_result_as_boolean(&self) -> bool {
        // Java NotItem.getResultAsBoolean (:54).
        !self.unary.value().is_some_and(|__value_id| {
            crate::graph::item_arena::with_item(__value_id, |item| {
                GraphTargetItem::get_result_as_boolean(item)
            })
            .unwrap_or(false)
        })
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(TypeItem::boolean()))
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn invert(
        &self,
        src: Option<crate::graph::item_arena::SourceId>,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        <Self as LogicalOpItem>::invert(self, src, self_id)
    }

    fn arena_deep_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl UnaryOp for NotItem {
    fn get_value(&self) -> Option<crate::graph::item_arena::ItemId> {
        self.unary.value()
    }

    fn get_precedence(&self) -> i32 {
        UnaryOp::get_precedence(&self.unary)
    }
}
