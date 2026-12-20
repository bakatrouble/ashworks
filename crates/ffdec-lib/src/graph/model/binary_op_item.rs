// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.BinaryOpItem`
//! (abstract in Java; here the shared base struct
//! [`BinaryOpItemBase`] that concrete operator items embed as
//! their first field, plus a direct `GraphTargetItem`/`BinaryOp`
//! impl usable where a bare binary operation is needed).
//!
//! Java `getNeededSources` is ported (6e-90, via
//! [`BinaryOpItemBase::needed_sources`]); `simplify`
//! lands with the `GraphTargetItem` simplification
//! slice (it needs `simplifySomething` coercion
//! rules); `appendTo` parenthesis rules are ported
//! as written (`operand.toString(writer, localData,
//! "", false)` is `append_to` here — the
//! implicit-coerce parameter has no effect without
//! the simplification pass).

use std::any::Any;
use std::rc::Rc;

use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::{
    GraphTargetItem, NOPRECEDENCE, TargetBase, objects_value_equals,
};
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;

/// Shared binary-operation state (Java `BinaryOpItem` fields).
#[derive(Debug)]
pub struct BinaryOpItemBase {
    base: TargetBase,
    /// Left side (Java `leftSide`).
    pub left_side: Box<dyn GraphTargetItem>,
    /// Right side (Java `rightSide`).
    pub right_side: Box<dyn GraphTargetItem>,
    /// Operator text (Java `operator`).
    pub operator: String,
    /// Coerce left side to this type (Java `coerceLeft`).
    pub coerce_left: Option<String>,
    /// Coerce right side to this type (Java `coerceRight`).
    pub coerce_right: Option<String>,
}

impl Clone for BinaryOpItemBase {
    fn clone(&self) -> Self {
        Self {
            base: self.base.clone(),
            left_side: self.left_side.clone_box(),
            right_side: self.right_side.clone_box(),
            operator: self.operator.clone(),
            coerce_left: self.coerce_left.clone(),
            coerce_right: self.coerce_right.clone(),
        }
    }
}

impl BinaryOpItemBase {
    /// Constructs the shared binary-operation state (Java
    /// `BinaryOpItem` constructor).
    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors the 9-argument Java BinaryOpItem constructor"
    )]
    pub fn new(
        dialect: Option<Rc<dyn crate::graph::graph_target_dialect::GraphTargetDialect>>,
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_item: Option<Rc<dyn GraphSourceItem>>,
        precedence: i32,
        left_side: Box<dyn GraphTargetItem>,
        right_side: Box<dyn GraphTargetItem>,
        operator: impl Into<String>,
        coerce_left: Option<String>,
        coerce_right: Option<String>,
    ) -> Self {
        Self {
            base: TargetBase::new(dialect, instruction, line_start_item, precedence, None),
            left_side,
            right_side,
            operator: operator.into(),
            coerce_left,
            coerce_right,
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

    /// Java `BinaryOpItem.getNeededSources`: the
    /// base item's needed sources plus both sides'.
    #[must_use]
    pub fn needed_sources(
        &self,
        item: &dyn GraphTargetItem,
    ) -> Vec<crate::graph::graph_source_item_pos::GraphSourceItemPos> {
        let mut ret = crate::graph::graph_target_item::default_needed_sources(item);
        ret.extend(self.left_side.get_needed_sources());
        ret.extend(self.right_side.get_needed_sources());
        ret
    }

    /// Token-tree form of [`Self::append_binary_to`] (Java
    /// `BinaryOpItem.appendTo` parenthesis rules).
    #[must_use]
    pub fn tokens_binary(&self, local_data: &LocalData) -> crate::graph::item_tokens::ItemTokens {
        use crate::graph::item_tokens::ItemTokens;
        let precedence = self.base.precedence;
        let mut acc = ItemTokens::empty(local_data.is_as3());
        let left_precedence = self.left_side.get_precedence();
        if left_precedence > precedence && left_precedence != NOPRECEDENCE {
            acc.push_literal("(");
            acc = acc.concat(self.left_side.tokens(local_data));
            acc.push_literal(")");
        } else {
            acc = acc.concat(self.left_side.tokens(local_data));
        }
        acc.push_literal(" ");
        acc.push_literal(&self.operator);
        acc.push_literal(" ");
        let right_precedence = self.right_side.get_precedence();
        if right_precedence >= precedence && right_precedence != NOPRECEDENCE {
            acc.push_literal("(");
            acc = acc.concat(self.right_side.tokens(local_data));
            acc.push_literal(")");
        } else {
            acc = acc.concat(self.right_side.tokens(local_data));
        }
        acc
    }

    /// Java `appendTo` parenthesis rules (left: `>` wraps, right:
    /// `>=` wraps, `NOPRECEDENCE` never wraps).
    pub fn append_binary_to(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        let precedence = self.base.precedence;
        let left_precedence = self.left_side.get_precedence();
        if left_precedence > precedence && left_precedence != NOPRECEDENCE {
            writer.append("(");
            self.left_side.append_to(writer, local_data);
            writer.append(")");
        } else {
            self.left_side.append_to(writer, local_data);
        }
        writer.append(" ");
        writer.append(&self.operator);
        writer.append(" ");
        let right_precedence = self.right_side.get_precedence();
        if right_precedence >= precedence && right_precedence != NOPRECEDENCE {
            writer.append("(");
            self.right_side.append_to(writer, local_data);
            writer.append(")");
        } else {
            self.right_side.append_to(writer, local_data);
        }
    }

    /// Left-most item (Java `getLeftMostItem()`): descends through
    /// nested `BinaryOpItemBase` left sides. Subclass nesting is
    /// handled by subclass overrides using their own base field.
    #[must_use]
    pub fn left_most(&self) -> &dyn GraphTargetItem {
        match self.left_side.as_any().downcast_ref::<BinaryOpItemBase>() {
            Some(inner) => inner.left_most(),
            None => self.left_side.as_ref(),
        }
    }

    /// Java `equals` for the base shape (same concrete type check
    /// is the caller's downcast; here: left/right/operator equal
    /// under `item_equals`).
    #[must_use]
    pub fn base_equals(&self, other: &BinaryOpItemBase) -> bool {
        self.left_side.item_equals(other.left_side.as_ref())
            && self.right_side.item_equals(other.right_side.as_ref())
            && self.operator == other.operator
    }

    /// Java `valueEquals` for the base shape.
    #[must_use]
    pub fn base_value_equals(&self, other: &BinaryOpItemBase) -> bool {
        objects_value_equals(self.left_side.as_ref(), other.left_side.as_ref())
            && objects_value_equals(self.right_side.as_ref(), other.right_side.as_ref())
            && self.operator == other.operator
    }

    /// Java `hashCode()` shape (`71`-based over sides/operator;
    /// side hashes are their Java `hashCode()`s where defined —
    /// approximated by precedence/operator length here and noted
    /// as parity-only, not used for Rust hashing).
    #[must_use]
    pub fn hash_code(&self) -> i32 {
        let mut hash = 7;
        hash = 71 * hash + crate::graph::dotted_chain::java_string_hash(&self.operator);
        hash
    }
}

impl SimpleValue for BinaryOpItemBase {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl GraphTargetItem for BinaryOpItemBase {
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

    // Java BinaryOpItem.visit: left side, then right side.
    fn visit_children(
        &self,
        visitor: &mut dyn crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface,
    ) {
        visitor.visit(self.left_side.as_ref());
        visitor.visit(self.right_side.as_ref());
    }

    fn append_to(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        self.append_binary_to(writer, local_data);
    }

    fn is_compile_time(&self) -> bool {
        // Java tracks a dependency identity set to break cycles;
        // Rust box-tree ownership cannot cycle, so the structural
        // recursion is equivalent (see trait doc in file map).
        self.left_side.is_converted_compile_time() && self.right_side.is_converted_compile_time()
    }

    fn is_variable_computed(&self) -> bool {
        self.left_side.is_variable_computed() || self.right_side.is_variable_computed()
    }

    fn has_side_effect(&self) -> bool {
        self.left_side.has_side_effect() || self.right_side.has_side_effect()
    }

    fn get_first_part(&self) -> Option<GraphPartRef> {
        // Java: leftSide.getFirstPart(), else super's firstPart.
        self.left_side
            .get_first_part()
            .or_else(|| self.base.first_part.clone())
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
        // Java BinaryOpItem.simplify: clone, simplify sides with
        // the operand coerces, keep `this` when unchanged, then
        // simplifySomething. Rust ownership cannot return `self`
        // by reference; the clone is behavior-equal except object
        // identity (documented in the file header).
        let mut cloned = self.clone();
        cloned.left_side = self
            .left_side
            .simplify(self.coerce_left.as_deref().unwrap_or(""));
        cloned.right_side = self
            .right_side
            .simplify(self.coerce_right.as_deref().unwrap_or(""));
        crate::graph::graph_target_item::simplify_something(&cloned, implicit_coerce)
    }

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<BinaryOpItemBase>() {
            Some(other_base) => self.base_equals(other_base),
            None => false,
        }
    }

    fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<BinaryOpItemBase>() {
            Some(other_base) => self.base_value_equals(other_base),
            None => false,
        }
    }
}

impl BinaryOp for BinaryOpItemBase {
    fn get_left_side(&self) -> &dyn GraphTargetItem {
        self.left_side.as_ref()
    }

    fn get_right_side(&self) -> &dyn GraphTargetItem {
        self.right_side.as_ref()
    }

    fn set_left_side(&mut self, value: Box<dyn GraphTargetItem>) {
        self.left_side = value;
    }

    fn set_right_side(&mut self, value: Box<dyn GraphTargetItem>) {
        self.right_side = value;
    }

    fn get_precedence(&self) -> i32 {
        self.base.precedence
    }

    fn get_all_sub_items(&self) -> Vec<Box<dyn GraphTargetItem>> {
        vec![self.left_side.clone_box(), self.right_side.clone_box()]
    }

    fn get_operator(&self) -> &str {
        &self.operator
    }

    fn get_operator_instruction(&self) -> Vec<Rc<dyn GraphSourceItem>> {
        // Java: BinaryOpItem does not override this; the GraphTargetItem
        // default returns the needed sources' items. Deferred with
        // getNeededSources (simplification slice).
        Vec::new()
    }
}
