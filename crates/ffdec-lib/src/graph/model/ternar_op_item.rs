// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.TernarOpItem`:
//! ternary operator `expr ? onTrue: onFalse`.
//!
//! Java prints operands via `toString(writer, localData, coerce,
//! noParenthesis=true)`; the coerce/noParenthesis machinery is
//! the deferred `appendTry` slice (see `GraphTargetItem` docs), so
//! operands print via `append_to` here with the Java parenthesis
//! rules preserved exactly.

use std::any::Any;
use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_CONDITIONAL, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Ternary operator item (Java `TernarOpItem`).
#[derive(Debug)]
pub struct TernarOpItem {
    base: TargetBase,
    /// Expression (Java `expression`).
    pub expression: crate::graph::item_arena::ItemId,
    /// On true (Java `onTrue`).
    pub on_true: crate::graph::item_arena::ItemId,
    /// On false (Java `onFalse`).
    pub on_false: crate::graph::item_arena::ItemId,
}

impl Clone for TernarOpItem {
    fn clone(&self) -> Self {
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
        src: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        expression: crate::graph::item_arena::ItemId,
        on_true: crate::graph::item_arena::ItemId,
        on_false: crate::graph::item_arena::ItemId,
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
            + crate::graph::item_arena::with_item(self.expression, |i| i.get_precedence())
                .unwrap_or(0);
        hash = 61 * hash
            + crate::graph::item_arena::with_item(self.on_true, |i| i.get_precedence())
                .unwrap_or(0);
        hash = 61 * hash
            + crate::graph::item_arena::with_item(self.on_false, |i| i.get_precedence())
                .unwrap_or(0);
        hash
    }
}

impl SimpleValue for TernarOpItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl GraphTargetItem for TernarOpItem {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
        Some(self)
    }

    fn base(&self) -> &TargetBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(rc) = crate::graph::item_arena::item_rc(self.expression) {
            visitor.visit(&**rc);
        }
        if let Some(rc) = crate::graph::item_arena::item_rc(self.on_true) {
            visitor.visit(&**rc);
        }
        if let Some(rc) = crate::graph::item_arena::item_rc(self.on_false) {
            visitor.visit(&**rc);
        }
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        let on_true_type = crate::graph::item_arena::with_item(self.on_true, |t| t.return_type())
            .unwrap_or_else(TypeItem::unbounded_boxed);
        let on_false_type = crate::graph::item_arena::with_item(self.on_false, |t| t.return_type())
            .unwrap_or_else(TypeItem::unbounded_boxed);
        if on_true_type.item_equals(on_false_type.as_ref()) {
            return on_true_type;
        }
        let numeric = |item: &dyn GraphTargetItem| {
            item.item_equals(&TypeItem::number())
                || item.item_equals(&TypeItem::int())
                || item.item_equals(&TypeItem::uint())
        };
        if numeric(on_true_type.as_ref()) && numeric(on_false_type.as_ref()) {
            return Box::new(TypeItem::number());
        }
        Box::new(TypeItem::unknown())
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<TernarOpItem>() {
            Some(other_item) => {
                let eq = |a: crate::graph::item_arena::ItemId,
                          b: crate::graph::item_arena::ItemId| {
                    crate::graph::item_arena::with_item(a, |ai| {
                        crate::graph::item_arena::with_item(b, |bi| ai.item_equals(bi))
                    })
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
}

impl TernarOpItem {}
