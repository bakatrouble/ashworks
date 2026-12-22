// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.UnaryOpItem`
//! (abstract in Java; here the shared base struct
//! [`UnaryOpItemBase`] embedding the Java `value` in
//! `TargetBase.value`, exactly as Java's `super(..., value)` does).
//!
//! `getNeededSources` needs no override: the value
//! rides in the base slot, so the trait default
//! already extends it (Java `UnaryOpItem` adds
//! `value` after `super`). `simplify` lands with
//! the simplification slice (see `binary_op_item.rs`
//! note).

use std::any::Any;
use std::rc::Rc;

use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::model::local_data::LocalData;
use crate::graph::model::unary_op::UnaryOp;
use crate::graph::simple_value::SimpleValue;

/// Shared unary-operation state (Java `UnaryOpItem` fields).
#[derive(Debug, Clone)]
pub struct UnaryOpItemBase {
    base: TargetBase,
    /// Operator text (Java `operator`).
    pub operator: String,
    /// Coerce value to this type (Java `coerce`).
    pub coerce: Option<String>,
}

impl UnaryOpItemBase {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            base: self.base.clone(),
            operator: self.operator.clone(),
            coerce: self.coerce.clone(),
        }
    }
}

impl UnaryOpItemBase {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
            operator: self.operator.clone(),
            coerce: self.coerce.clone(),
        }
    }
}

impl UnaryOpItemBase {
    /// Constructs the shared unary-operation state (Java
    /// `UnaryOpItem` constructor; `value` goes into the base).
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_item: Option<crate::graph::item_arena::SourceId>,
        precedence: i32,
        value: Option<crate::graph::item_arena::ItemId>,
        operator: impl Into<String>,
        coerce: Option<String>,
    ) -> Self {
        Self {
            base: TargetBase::new(dialect, instruction, line_start_item, precedence, value),
            operator: operator.into(),
            coerce,
        }
    }

    /// Shared base state.
    #[must_use]
    pub fn base(&self) -> &TargetBase {
        &self.base
    }

    /// Mutable shared base state.
    pub fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    /// The value item, if any (Java `value` field).
    #[must_use]
    pub fn value(&self) -> Option<crate::graph::item_arena::ItemId> {
        self.base.value
    }

    /// Java `appendTo`: operator, then the value parenthesized
    /// when its precedence exceeds this item's; `"null"` when no
    /// value.
    /// Unary-operation tokens.
    #[must_use]
    pub fn tokens_unary(&self, local_data: &LocalData) -> crate::graph::item_tokens::ItemTokens {
        crate::graph::item_tokens::ItemTokens::shared(
            self.tokens_unary_text(local_data),
            local_data.is_as3(),
        )
    }

    /// Unary-operation text.
    #[must_use]
    pub fn tokens_unary_text(&self, local_data: &LocalData) -> String {
        let value_toks =
            if let Some(value) = self.base.value.and_then(crate::graph::item_arena::item_rc) {
                let inner = value.tokens(local_data).into_as3();
                if value.get_precedence() > self.base.precedence {
                    format!("({inner})")
                } else {
                    inner
                }
            } else {
                "null".to_string()
            };
        format!("{}{value_toks}", self.operator)
    }

    /// Java `equals` for the base shape (value equality under
    /// `item_equals`; Java compares the raw `value` fields).
    #[must_use]
    pub fn base_equals(&self, other: &UnaryOpItemBase) -> bool {
        match (
            self.base.value.and_then(crate::graph::item_arena::item_rc),
            other.base.value.and_then(crate::graph::item_arena::item_rc),
        ) {
            (Some(a), Some(b)) => a.item_equals(&b),
            (None, None) => true,
            _ => false,
        }
    }

    /// Java `valueEquals` for the base shape.
    #[must_use]
    pub fn base_value_equals(&self, other: &UnaryOpItemBase) -> bool {
        match (
            self.base.value.and_then(crate::graph::item_arena::item_rc),
            other.base.value.and_then(crate::graph::item_arena::item_rc),
        ) {
            (Some(a), Some(b)) => {
                crate::graph::graph_target_item::helpers::objects_value_equals_rc(&a, &b)
            }
            (None, None) => true,
            _ => false,
        }
    }

    /// Java `hashCode()` = 3.
    #[must_use]
    pub fn hash_code(&self) -> i32 {
        3
    }
}

impl SimpleValue for UnaryOpItemBase {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl GraphTargetItem for UnaryOpItemBase {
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
        &self.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    fn tokens(&self, local_data: &LocalData) -> crate::graph::item_tokens::ItemTokens {
        self.tokens_unary(local_data)
    }

    fn is_compile_time(&self) -> bool {
        // Java: value.isConvertedCompileTime(dependencies) after
        // adding value; structural recursion here (see binary_op_item).
        self.base.value.is_some_and(|__value_id| {
            crate::graph::item_arena::with_item(__value_id, |value| {
                value.is_converted_compile_time()
            })
            .unwrap_or(false)
        })
    }

    fn is_variable_computed(&self) -> bool {
        self.base.value.is_some_and(|__value_id| {
            crate::graph::item_arena::with_item(__value_id, |value| value.is_variable_computed())
                .unwrap_or(false)
        })
    }

    fn has_side_effect(&self) -> bool {
        self.base.value.is_some_and(|__value_id| {
            crate::graph::item_arena::with_item(__value_id, |value| value.has_side_effect())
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
        crate::graph::item_arena::alloc_current(crate::graph::type_item::TypeItem::unbounded_boxed())
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn simplify(
        &self,
        implicit_coerce: &str,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        // Java UnaryOpItem.simplify (see BinaryOpItemBase note).
        let mut cloned = self.arena_copy();
        if let Some(value_id) = self.base.value
            && let Some(rc) = crate::graph::item_arena::item_rc(value_id)
        {
            cloned.base.value = Some(rc.simplify(self.coerce.as_deref().unwrap_or(""), value_id));
        }
        let cloned_id = crate::graph::item_arena::alloc_current(Box::new(cloned));
        crate::graph::graph_target_item::simplify_something(cloned_id, implicit_coerce)
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<UnaryOpItemBase>() {
            Some(other_base) => self.base_equals(other_base),
            None => false,
        }
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<UnaryOpItemBase>() {
            Some(other_base) => self.base_value_equals(other_base),
            None => false,
        }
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

impl UnaryOp for UnaryOpItemBase {
    fn get_value(&self) -> Option<crate::graph::item_arena::ItemId> {
        self.base.value
    }

    fn get_precedence(&self) -> i32 {
        self.base.precedence
    }
}
