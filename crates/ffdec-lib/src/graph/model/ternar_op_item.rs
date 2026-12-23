// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.TernarOpItem`:
//! ternary operator `expr ? onTrue: onFalse`.
//!
//! Java prints operands via `toString(writer, localData, coerce,
//! noParenthesis=true)`; the coerce/noParenthesis machinery is
//! the deferred `appendTry` slice (see `GraphTargetItem` docs), so
//! operands print via `append_to` here with the Java parenthesis
//! rules preserved exactly.

use std::rc::Rc;

use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{PRECEDENCE_CONDITIONAL, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::with_item;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;
use crate::graph::unit_arena::must_rc;

/// Ternary operator item (Java `TernarOpItem`).
#[derive(Debug)]
pub struct TernarOpItem {
    base: TargetBase,
    /// Expression (Java `expression`).
    pub expression: ItemId,
    /// On true (Java `onTrue`).
    pub on_true: ItemId,
    /// On false (Java `onFalse`).
    pub on_false: ItemId,
}

impl TernarOpItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            base: self.base.clone(),
            expression: arena.copy_subtree(self.expression),
            on_true: arena.copy_subtree(self.on_true),
            on_false: arena.copy_subtree(self.on_false),
        }
    }
}

impl TernarOpItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
            expression: self.expression,
            on_true: self.on_true,
            on_false: self.on_false,
        }
    }
}

impl TernarOpItem {
    /// Constructs a ternary item (Java constructor).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        expression: ItemId,
        on_true: ItemId,
        on_false: ItemId,
    ) -> Self {
        Self {
            base: TargetBase::new(dialect, src, line_start_ins, PRECEDENCE_CONDITIONAL, None),
            expression,
            on_true,
            on_false,
        }
    }

    /// Java `hashCode()` shape (`61`-based; operand hashes are
    /// their Java `hashCode()`s where defined — approximated by
    /// precedence here, parity-only).
    #[must_use]
    pub fn hash_code(&self) -> i32 {
        let mut hash = 5;
        hash = 61 * hash
            + with_item(
                self.expression,
                super::super::item_enum::GraphItem::get_precedence,
            )
            .unwrap_or(0);
        hash = 61 * hash
            + with_item(
                self.on_true,
                super::super::item_enum::GraphItem::get_precedence,
            )
            .unwrap_or(0);
        hash = 61 * hash
            + with_item(
                self.on_false,
                super::super::item_enum::GraphItem::get_precedence,
            )
            .unwrap_or(0);
        hash
    }
}

impl SimpleValue for TernarOpItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl TernarOpItem {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    pub(crate) fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.expression);
        visitor.visit(self.on_true);
        visitor.visit(self.on_false);
    }

    pub(crate) fn has_return_value() -> bool {
        true
    }

    pub(crate) fn return_type(&self, _self_id: ItemId) -> ItemId {
        let on_true_type = with_item(self.on_true, |t| t.return_type(self.on_true))
            .unwrap_or_else(TypeItem::unbounded_boxed);
        let on_false_type = with_item(self.on_false, |t| t.return_type(self.on_false))
            .unwrap_or_else(TypeItem::unbounded_boxed);
        if with_item(on_true_type, |item| {
            item.item_equals(&must_rc(on_false_type))
        })
        .unwrap_or_default()
        {
            return on_true_type;
        }
        let numeric = |id: ItemId| {
            with_item(id, |item| {
                item.item_equals(&must_rc(alloc_current(Box::new(TypeItem::number()))))
                    || item.item_equals(&must_rc(alloc_current(Box::new(TypeItem::int()))))
                    || item.item_equals(&must_rc(alloc_current(Box::new(TypeItem::uint()))))
            })
            .unwrap_or_default()
        };
        if numeric(on_true_type) && numeric(on_false_type) {
            return alloc_current(Box::new(TypeItem::number()));
        }
        alloc_current(Box::new(TypeItem::unknown()))
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        match other.as_item::<TernarOpItem>() {
            Some(other_item) => {
                let eq = |a: ItemId, b: ItemId| {
                    with_item(a, |ai| with_item(b, |_bi| ai.item_equals(&must_rc(b))))
                        .flatten()
                        .unwrap_or(false)
                };
                eq(self.expression, other_item.expression)
                    && eq(self.on_true, other_item.on_true)
                    && eq(self.on_false, other_item.on_false)
            }
            None => false,
        }
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl TernarOpItem {}
