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
use crate::graph::graph_target_item::{
    GraphTargetItem, NOPRECEDENCE, PRECEDENCE_CONDITIONAL, TargetBase,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Ternary operator item (Java `TernarOpItem`).
#[derive(Debug)]
pub struct TernarOpItem {
    base: TargetBase,
    /// Expression (Java `expression`).
    pub expression: Box<dyn GraphTargetItem>,
    /// On true (Java `onTrue`).
    pub on_true: Box<dyn GraphTargetItem>,
    /// On false (Java `onFalse`).
    pub on_false: Box<dyn GraphTargetItem>,
}

impl Clone for TernarOpItem {
    fn clone(&self) -> Self {
        Self {
            base: self.base.clone(),
            expression: self.expression.clone_box(),
            on_true: self.on_true.clone_box(),
            on_false: self.on_false.clone_box(),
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
        expression: Box<dyn GraphTargetItem>,
        on_true: Box<dyn GraphTargetItem>,
        on_false: Box<dyn GraphTargetItem>,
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
        hash = 61 * hash + self.expression.get_precedence();
        hash = 61 * hash + self.on_true.get_precedence();
        hash = 61 * hash + self.on_false.get_precedence();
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
        visitor.visit(self.expression.as_ref());
        visitor.visit(self.on_true.as_ref());
        visitor.visit(self.on_false.as_ref());
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut acc = ItemTokens::empty(crate::graph::item_tokens::shared_is_as3(
            self.base().dialect.as_deref(),
            local_data,
        ));
        let precedence = self.base.precedence;
        if self.expression.get_precedence() >= precedence {
            acc.push_literal("(");
        }
        // Java TernarOpItem: expression.toString(.., "Boolean", true).
        acc = acc.concat(
            self.expression
                .tokens_try_coerce(local_data, "Boolean", true),
        );
        if self.expression.get_precedence() >= precedence {
            acc.push_literal(")");
        }
        acc.push_literal(" ? ");
        acc = acc.concat(self.branch_tokens(local_data, self.on_true.as_ref()));
        acc.push_literal(" : ");
        acc = acc.concat(self.branch_tokens(local_data, self.on_false.as_ref()));
        acc
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        let on_true_type = self.on_true.return_type();
        let on_false_type = self.on_false.return_type();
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
                self.expression.item_equals(other_item.expression.as_ref())
                    && self.on_true.item_equals(other_item.on_true.as_ref())
                    && self.on_false.item_equals(other_item.on_false.as_ref())
            }
            None => false,
        }
    }
}

impl TernarOpItem {
    fn branch_tokens(
        &self,
        local_data: &LocalData,
        branch: &dyn GraphTargetItem,
    ) -> crate::graph::item_tokens::ItemTokens {
        let precedence = self.base.precedence;
        let branch_precedence = branch.get_precedence();
        let wrap = branch_precedence >= precedence && branch_precedence != NOPRECEDENCE;
        let mut acc = crate::graph::item_tokens::ItemTokens::empty(
            crate::graph::item_tokens::shared_is_as3(self.base().dialect.as_deref(), local_data),
        );
        if wrap {
            acc.push_literal("(");
        }
        // Java TernarOpItem: branch.toString(.., "", true).
        acc = acc.concat(branch.tokens_try_coerce(local_data, "", true));
        if wrap {
            acc.push_literal(")");
        }
        acc
    }
}
