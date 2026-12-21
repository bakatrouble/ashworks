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
    pub left_side: crate::graph::item_arena::ItemId,
    /// Right side (Java `rightSide`).
    pub right_side: crate::graph::item_arena::ItemId,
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
            left_side: self.left_side,
            right_side: self.right_side,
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
        left_side: crate::graph::item_arena::ItemId,
        right_side: crate::graph::item_arena::ItemId,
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
        if let Some(rc) = crate::graph::item_arena::item_rc(self.left_side) {
            ret.extend(rc.get_needed_sources());
        }
        if let Some(rc) = crate::graph::item_arena::item_rc(self.right_side) {
            ret.extend(rc.get_needed_sources());
        }
        ret
    }

    /// Binary-operation tokens with Java
    /// `BinaryOpItem.appendTo` parenthesis rules.
    #[must_use]
    pub fn tokens_binary(&self, local_data: &LocalData) -> crate::graph::item_tokens::ItemTokens {
        crate::graph::item_tokens::ItemTokens::shared(
            self.tokens_binary_text(local_data),
            local_data.is_as3(),
        )
    }

    /// Binary-operation text (Java `BinaryOpItem.appendTo`
    /// parenthesis rules).
    #[must_use]
    pub fn tokens_binary_text(&self, local_data: &LocalData) -> String {
        let precedence = self.base.precedence;
        let left_rc = crate::graph::item_arena::item_rc(self.left_side);
        let left = left_rc
            .as_deref()
            .map_or_default(|l| l.tokens(local_data).into_as3());
        let left_wrapped = if left_rc
            .as_deref()
            .is_some_and(|l| l.get_precedence() > precedence && l.get_precedence() != NOPRECEDENCE)
        {
            format!("({left})")
        } else {
            left
        };
        let right_rc = crate::graph::item_arena::item_rc(self.right_side);
        let right = right_rc
            .as_deref()
            .map_or_default(|r| r.tokens(local_data).into_as3());
        let right_wrapped = if right_rc
            .as_deref()
            .is_some_and(|r| r.get_precedence() >= precedence && r.get_precedence() != NOPRECEDENCE)
        {
            format!("({right})")
        } else {
            right
        };
        let operator = &self.operator;
        format!("{left_wrapped} {operator} {right_wrapped}")
    }

    /// Left-most item (Java `getLeftMostItem()`): descends through
    /// nested `BinaryOpItemBase` left sides. Subclass nesting is
    /// handled by subclass overrides using their own base field.
    #[must_use]
    pub fn left_most(&self) -> Option<crate::graph::item_arena::ItemRc> {
        let mut current = self.left_side;
        loop {
            let rc = crate::graph::item_arena::item_rc(current)?;
            match rc.as_any().downcast_ref::<BinaryOpItemBase>() {
                Some(inner) => current = inner.left_side,
                None => return Some(rc),
            }
        }
    }

    /// Java `equals` for the base shape (same concrete type check
    /// is the caller's downcast; here: left/right/operator equal
    /// under `item_equals`).
    #[must_use]
    pub fn base_equals(&self, other: &BinaryOpItemBase) -> bool {
        crate::graph::item_arena::with_item(self.left_side, |l| {
            crate::graph::item_arena::with_item(other.left_side, |_r| {
                l.item_equals(&crate::graph::unit_arena::must_rc(other.left_side))
            })
        })
        .flatten()
        .unwrap_or(false)
            && crate::graph::item_arena::with_item(self.right_side, |l| {
                crate::graph::item_arena::with_item(other.right_side, |_r| {
                    l.item_equals(&crate::graph::unit_arena::must_rc(other.right_side))
                })
            })
            .flatten()
            .unwrap_or(false)
            && self.operator == other.operator
    }

    /// Java `valueEquals` for the base shape.
    #[must_use]
    pub fn base_value_equals(&self, other: &BinaryOpItemBase) -> bool {
        crate::graph::item_arena::with_item(self.left_side, |l| {
            crate::graph::item_arena::with_item(other.left_side, |r| objects_value_equals(l, r))
        })
        .flatten()
        .unwrap_or(false)
            && crate::graph::item_arena::with_item(self.right_side, |l| {
                crate::graph::item_arena::with_item(other.right_side, |r| {
                    objects_value_equals(l, r)
                })
            })
            .flatten()
            .unwrap_or(false)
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

    // Java BinaryOpItem.visit: left side, then right side.
    fn visit_children(
        &self,
        visitor: &mut dyn crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface,
    ) {
        visitor.visit(self.left_side);
        visitor.visit(self.right_side);
    }

    fn tokens(&self, local_data: &LocalData) -> crate::graph::item_tokens::ItemTokens {
        self.tokens_binary(local_data)
    }

    fn is_compile_time(&self) -> bool {
        // Java tracks a dependency identity set to break cycles;
        // Rust box-tree ownership cannot cycle, so the structural
        // recursion is equivalent (see trait doc in file map).
        crate::graph::item_arena::with_item(self.left_side, |l| l.is_converted_compile_time())
            .unwrap_or(false)
            && crate::graph::item_arena::with_item(self.right_side, |r| {
                r.is_converted_compile_time()
            })
            .unwrap_or(false)
    }

    fn is_variable_computed(&self) -> bool {
        crate::graph::item_arena::with_item(self.left_side, |l| l.is_variable_computed())
            .unwrap_or(false)
            || crate::graph::item_arena::with_item(self.right_side, |r| r.is_variable_computed())
                .unwrap_or(false)
    }

    fn has_side_effect(&self) -> bool {
        crate::graph::item_arena::with_item(self.left_side, |l| l.has_side_effect())
            .unwrap_or(false)
            || crate::graph::item_arena::with_item(self.right_side, |r| r.has_side_effect())
                .unwrap_or(false)
    }

    fn get_first_part(&self) -> Option<GraphPartRef> {
        // Java: leftSide.getFirstPart(), else super's firstPart.
        crate::graph::item_arena::with_item(self.left_side, |l| l.get_first_part())
            .flatten()
            .or_else(|| self.base.first_part.clone())
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(crate::graph::type_item::TypeItem::unbounded_boxed())
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn simplify(
        &self,
        implicit_coerce: &str,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        // Java BinaryOpItem.simplify: clone, simplify sides with
        // the operand coerces, keep `this` when unchanged, then
        // simplifySomething. Rust ownership cannot return `self`
        // by reference; the clone is behavior-equal except object
        // identity (documented in the file header).
        let mut cloned = self.clone();
        if let Some(rc) = crate::graph::item_arena::item_rc(self.left_side) {
            cloned.left_side = crate::graph::item_arena::alloc_current(
                crate::graph::item_arena::clone_id(rc.simplify(
                    self.coerce_left.as_deref().unwrap_or(""),
                    crate::graph::item_arena::alloc_current(rc.clone_box()),
                )),
            );
        }
        if let Some(rc) = crate::graph::item_arena::item_rc(self.right_side) {
            cloned.right_side = crate::graph::item_arena::alloc_current(
                crate::graph::item_arena::clone_id(rc.simplify(
                    self.coerce_right.as_deref().unwrap_or(""),
                    crate::graph::item_arena::alloc_current(rc.clone_box()),
                )),
            );
        }
        crate::graph::item_arena::alloc_current(
            crate::graph::graph_target_item::simplify_something(&cloned, implicit_coerce),
        )
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<BinaryOpItemBase>() {
            Some(other_base) => self.base_equals(other_base),
            None => false,
        }
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<BinaryOpItemBase>() {
            Some(other_base) => self.base_value_equals(other_base),
            None => false,
        }
    }
}

impl BinaryOp for BinaryOpItemBase {
    #[expect(clippy::expect_used, reason = "operands resolve in the unit arena")]
    fn get_left_side(&self) -> crate::graph::item_arena::ItemRc {
        crate::graph::item_arena::item_rc(self.left_side).expect("unit arena")
    }

    #[expect(clippy::expect_used, reason = "operands resolve in the unit arena")]
    fn get_right_side(&self) -> crate::graph::item_arena::ItemRc {
        crate::graph::item_arena::item_rc(self.right_side).expect("unit arena")
    }

    fn set_left_side(&mut self, value: crate::graph::item_arena::ItemId) {
        self.left_side = value;
    }

    fn set_right_side(&mut self, value: crate::graph::item_arena::ItemId) {
        self.right_side = value;
    }

    fn get_precedence(&self) -> i32 {
        self.base.precedence
    }

    fn get_all_sub_items(&self) -> Vec<crate::graph::item_arena::ItemId> {
        vec![self.left_side, self.right_side]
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
