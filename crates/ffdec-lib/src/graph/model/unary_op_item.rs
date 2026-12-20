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

use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase, objects_value_equals};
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
    /// Constructs the shared unary-operation state (Java
    /// `UnaryOpItem` constructor; `value` goes into the base).
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_item: Option<Rc<dyn GraphSourceItem>>,
        precedence: i32,
        value: Option<Box<dyn GraphTargetItem>>,
        operator: impl Into<String>,
        coerce: Option<String>,
    ) -> Self {
        Self {
            base: TargetBase::new(
                dialect,
                instruction,
                line_start_item,
                precedence,
                value.map(Rc::from),
            ),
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
    pub fn value(&self) -> Option<&dyn GraphTargetItem> {
        self.base.value.as_deref()
    }

    /// Java `appendTo`: operator, then the value parenthesized
    /// when its precedence exceeds this item's; `"null"` when no
    /// value.
    /// Token-tree form of [`Self::append_unary_to`].
    #[must_use]
    pub fn tokens_unary(&self, local_data: &LocalData) -> crate::graph::item_tokens::ItemTokens {
        use crate::graph::item_tokens::ItemTokens;
        let mut acc = ItemTokens::empty(local_data.is_as3());
        acc.push_literal(&self.operator);
        match &self.base.value {
            Some(value) => {
                if value.get_precedence() > self.base.precedence {
                    acc.push_literal("(");
                    acc = acc.concat(value.tokens(local_data));
                    acc.push_literal(")");
                } else {
                    acc = acc.concat(value.tokens(local_data));
                }
            }
            None => acc.push_literal("null"),
        }
        acc
    }

    pub fn append_unary_to(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        writer.append(&self.operator);
        match &self.base.value {
            Some(value) => {
                if value.get_precedence() > self.base.precedence {
                    writer.append("(");
                    value.append_to(writer, local_data);
                    writer.append(")");
                } else {
                    value.append_to(writer, local_data);
                }
            }
            None => {
                writer.append("null");
            }
        }
    }

    /// Java `equals` for the base shape (value equality under
    /// `item_equals`; Java compares the raw `value` fields).
    #[must_use]
    pub fn base_equals(&self, other: &UnaryOpItemBase) -> bool {
        match (&self.base.value, &other.base.value) {
            (Some(a), Some(b)) => a.item_equals(b.as_ref()),
            (None, None) => true,
            _ => false,
        }
    }

    /// Java `valueEquals` for the base shape.
    #[must_use]
    pub fn base_value_equals(&self, other: &UnaryOpItemBase) -> bool {
        match (&self.base.value, &other.base.value) {
            (Some(a), Some(b)) => objects_value_equals(a.as_ref(), b.as_ref()),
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

    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
        Some(self)
    }

    fn base(&self) -> &TargetBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    fn append_to(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        self.append_unary_to(writer, local_data);
    }

    fn is_compile_time(&self) -> bool {
        // Java: value.isConvertedCompileTime(dependencies) after
        // adding value; structural recursion here (see binary_op_item).
        self.base
            .value
            .as_ref()
            .is_some_and(|value| value.is_converted_compile_time())
    }

    fn is_variable_computed(&self) -> bool {
        self.base
            .value
            .as_ref()
            .is_some_and(|value| value.is_variable_computed())
    }

    fn has_side_effect(&self) -> bool {
        self.base
            .value
            .as_ref()
            .is_some_and(|value| value.has_side_effect())
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        crate::graph::type_item::TypeItem::unbounded_boxed()
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn simplify(&self, implicit_coerce: &str) -> Box<dyn GraphTargetItem> {
        // Java UnaryOpItem.simplify (see BinaryOpItemBase note).
        let mut cloned = self.clone();
        if let Some(value) = &self.base.value {
            cloned.base.value = Some(Rc::from(
                value.simplify(self.coerce.as_deref().unwrap_or("")),
            ));
        }
        crate::graph::graph_target_item::simplify_something(&cloned, implicit_coerce)
    }

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<UnaryOpItemBase>() {
            Some(other_base) => self.base_equals(other_base),
            None => false,
        }
    }

    fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<UnaryOpItemBase>() {
            Some(other_base) => self.base_value_equals(other_base),
            None => false,
        }
    }
}

impl UnaryOp for UnaryOpItemBase {
    fn get_value(&self) -> Option<&dyn GraphTargetItem> {
        self.base.value.as_deref()
    }

    fn get_precedence(&self) -> i32 {
        self.base.precedence
    }
}
