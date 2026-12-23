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

mod copy_impl;
mod node;

use node::{as3_binary_node, binary_side_as2, binary_side_as3};
use std::rc::Rc;

use ash_ast::as2::ast::{BinaryOperator, ExprKind as As2ExprKind};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::graph::dotted_chain::java_string_hash;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::default_needed_sources;
use crate::graph::graph_target_item::simplify_something;
use crate::graph::graph_target_item::{NOPRECEDENCE, TargetBase, objects_value_equals};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::item_rc;
use crate::graph::item_arena::with_item;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;
use crate::graph::unit_arena::must_rc;

/// Shared binary-operation state (Java `BinaryOpItem` fields).
#[derive(Debug)]
pub struct BinaryOpItemBase {
    base: TargetBase,
    /// Left side (Java `leftSide`).
    pub left_side: ItemId,
    /// Right side (Java `rightSide`).
    pub right_side: ItemId,
    /// Operator (Java `operator`).
    pub operator: BinaryOperator,
    /// Coerce left side to this type (Java `coerceLeft`).
    pub coerce_left: Option<String>,
    /// Coerce right side to this type (Java `coerceRight`).
    pub coerce_right: Option<String>,
}

/// Read-only inputs of [`new`].
pub struct BinaryOpItemBaseInputs {
    pub dialect: Option<Rc<dyn GraphTargetDialect>>,
    pub instruction: Option<SourceId>,
    pub line_start_item: Option<SourceId>,
    pub precedence: i32,
    pub left_side: ItemId,
    pub right_side: ItemId,
    pub operator: BinaryOperator,
    pub coerce_left: Option<String>,
}

impl BinaryOpItemBase {
    /// Constructs the shared binary-operation state (Java
    /// `BinaryOpItem` constructor).
    #[must_use]
    pub fn new(coerce_right: Option<String>, inputs: &BinaryOpItemBaseInputs) -> Self {
        let dialect = inputs.dialect.clone();
        let instruction = inputs.instruction;
        let line_start_item = inputs.line_start_item;
        let precedence = inputs.precedence;
        let left_side = inputs.left_side;
        let right_side = inputs.right_side;
        let operator = inputs.operator;
        let coerce_left = inputs.coerce_left.clone();

        Self {
            base: TargetBase::new(dialect, instruction, line_start_item, precedence, None),
            left_side,
            right_side,
            operator,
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
    pub fn needed_sources(&self, item: &TargetBase) -> Vec<GraphSourceItemPos> {
        let mut ret = default_needed_sources(item);
        if let Some(rc) = item_rc(self.left_side) {
            ret.extend(rc.get_needed_sources());
        }
        if let Some(rc) = item_rc(self.right_side) {
            ret.extend(rc.get_needed_sources());
        }
        ret
    }

    /// Binary-operation tokens with Java
    /// `BinaryOpItem.appendTo` parenthesis rules.
    #[must_use]
    pub fn tokens_binary(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        let precedence = self.base.precedence;
        let left_rc = item_rc(self.left_side);
        let left_wrap = left_rc
            .as_deref()
            .is_some_and(|l| l.get_precedence() > precedence && l.get_precedence() != NOPRECEDENCE);
        let right_rc = item_rc(self.right_side);
        let right_wrap = right_rc.as_deref().is_some_and(|r| {
            r.get_precedence() >= precedence && r.get_precedence() != NOPRECEDENCE
        });
        if shared.is_as3() {
            let left = binary_side_as3(left_rc.as_ref(), shared, state, left_wrap);
            let right = binary_side_as3(right_rc.as_ref(), shared, state, right_wrap);
            ItemTokens::as3_expr(as3_binary_node(self.operator, left, right))
        } else {
            let left = binary_side_as2(left_rc.as_ref(), shared, state, left_wrap);
            let right = binary_side_as2(right_rc.as_ref(), shared, state, right_wrap);
            ItemTokens::as2_expr(As2Spanned::new(
                As2Span::default(),
                As2ExprKind::BinaryOperator(self.operator, Box::new(left), Box::new(right)),
            ))
        }
    }

    /// Left-most item (Java `getLeftMostItem()`): descends through
    /// nested `BinaryOpItemBase` left sides. Subclass nesting is
    /// handled by subclass overrides using their own base field.
    #[must_use]
    pub fn left_most(&self) -> Option<ItemRc> {
        let mut current = self.left_side;
        loop {
            let rc = item_rc(current)?;
            match rc.as_item::<BinaryOpItemBase>() {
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
        with_item(self.left_side, |l| {
            with_item(other.left_side, |_r| {
                l.item_equals(&must_rc(other.left_side))
            })
        })
        .flatten()
        .unwrap_or(false)
            && with_item(self.right_side, |l| {
                with_item(other.right_side, |_r| {
                    l.item_equals(&must_rc(other.right_side))
                })
            })
            .flatten()
            .unwrap_or(false)
            && self.operator == other.operator
    }

    /// Java `valueEquals` for the base shape.
    #[must_use]
    pub fn base_value_equals(&self, other: &BinaryOpItemBase) -> bool {
        objects_value_equals(self.left_side, other.left_side)
            && objects_value_equals(self.right_side, other.right_side)
            && self.operator == other.operator
    }

    /// Java `hashCode()` shape (`71`-based over sides/operator;
    /// side hashes are their Java `hashCode()`s where defined —
    /// approximated by precedence/operator length here and noted
    /// as parity-only, not used for Rust hashing).
    #[must_use]
    pub fn hash_code(&self) -> i32 {
        let mut hash = 7;
        hash = 71 * hash + java_string_hash(self.operator.text());
        hash
    }
}

impl SimpleValue for BinaryOpItemBase {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl BinaryOpItemBase {
    // Java BinaryOpItem.visit: left side, then right side.
    pub(crate) fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.left_side);
        visitor.visit(self.right_side);
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        self.tokens_binary(shared, state)
    }

    pub(crate) fn is_compile_time(&self) -> bool {
        // Java tracks a dependency identity set to break cycles;
        // Rust box-tree ownership cannot cycle, so the structural
        // recursion is equivalent (see trait doc in file map).
        with_item(
            self.left_side,
            super::super::item_enum::GraphItem::is_converted_compile_time,
        )
        .unwrap_or(false)
            && with_item(
                self.right_side,
                super::super::item_enum::GraphItem::is_converted_compile_time,
            )
            .unwrap_or(false)
    }

    pub(crate) fn is_variable_computed(&self) -> bool {
        with_item(
            self.left_side,
            super::super::item_enum::GraphItem::is_variable_computed,
        )
        .unwrap_or(false)
            || with_item(
                self.right_side,
                super::super::item_enum::GraphItem::is_variable_computed,
            )
            .unwrap_or(false)
    }

    pub(crate) fn has_side_effect(&self) -> bool {
        with_item(
            self.left_side,
            super::super::item_enum::GraphItem::has_side_effect,
        )
        .unwrap_or(false)
            || with_item(
                self.right_side,
                super::super::item_enum::GraphItem::has_side_effect,
            )
            .unwrap_or(false)
    }

    pub(crate) fn get_first_part(&self) -> Option<GraphPartRef> {
        // Java: leftSide.getFirstPart(), else super's firstPart.
        with_item(
            self.left_side,
            super::super::item_enum::GraphItem::get_first_part,
        )
        .flatten()
        .or_else(|| self.base.first_part.clone())
    }

    pub(crate) fn has_return_value() -> bool {
        true
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    pub(crate) fn simplify(&self, implicit_coerce: &str, _self_id: ItemId) -> ItemId {
        // Java BinaryOpItem.simplify: clone, simplify sides with
        // the operand coerces, keep `this` when unchanged, then
        // simplifySomething. Rust ownership cannot return `self`
        // by reference; the clone is behavior-equal except object
        // identity (documented in the file header).
        let mut cloned = self.arena_copy();
        if let Some(rc) = item_rc(self.left_side) {
            cloned.left_side =
                rc.simplify(self.coerce_left.as_deref().unwrap_or(""), self.left_side);
        }
        if let Some(rc) = item_rc(self.right_side) {
            cloned.right_side =
                rc.simplify(self.coerce_right.as_deref().unwrap_or(""), self.right_side);
        }
        let cloned_id = alloc_current(Box::new(cloned));
        simplify_something(cloned_id, implicit_coerce)
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        match other.as_item::<BinaryOpItemBase>() {
            Some(other_base) => self.base_equals(other_base),
            None => false,
        }
    }

    pub(crate) fn value_equals(&self, other: &ItemRc) -> bool {
        match other.as_item::<BinaryOpItemBase>() {
            Some(other_base) => self.base_value_equals(other_base),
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

impl BinaryOp for BinaryOpItemBase {
    fn get_left_side(&self) -> ItemId {
        self.left_side
    }

    fn get_right_side(&self) -> ItemId {
        self.right_side
    }

    fn set_left_side(&mut self, value: ItemId) {
        self.left_side = value;
    }

    fn set_right_side(&mut self, value: ItemId) {
        self.right_side = value;
    }

    fn get_precedence(&self) -> i32 {
        self.base.precedence
    }

    fn get_all_sub_items(&self) -> Vec<ItemId> {
        vec![self.left_side, self.right_side]
    }

    fn get_operator(&self) -> BinaryOperator {
        self.operator
    }

    fn get_operator_instruction(&self) -> Vec<SourceId> {
        // Java: BinaryOpItem does not override this; the GraphTargetItem
        // default returns the needed sources' items. Deferred with
        // getNeededSources (simplification slice).
        Vec::new()
    }
}
