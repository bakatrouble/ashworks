// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports
//! of `ReturnActionItem` and `ThrowActionItem`
//! (exit items, split from `operand_items`).
//! `toSource` deferred throughout.
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! dropped (no plain-core writer equivalent); `Return`
//! accepts an optional value (Java null value slot).

mod copy_impl;

use ash_ast::as2::ast::StatementKind as As2StatementKind;
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{PRECEDENCE_PRIMARY, TargetBase, objects_value_equals};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::exit_item::ExitItem;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::item_rc;
use crate::graph::unit_arena::must_rc;

fn base_needed_sources(item: &TargetBase, extra: &[ItemRc]) -> Vec<GraphSourceItemPos> {
    let mut ret: Vec<GraphSourceItemPos> = Vec::new();
    if let Some(src) = &item.src {
        ret.push(GraphSourceItemPos::new(*src, item.pos));
    }
    ret.extend(
        item.more_src
            .iter()
            .map(|pos| GraphSourceItemPos::new(pos.item, pos.pos)),
    );
    for child in extra {
        ret.extend(child.get_needed_sources());
    }
    ret
}

/// Return (Java `ReturnActionItem`, exit item).
#[derive(Debug)]
pub struct ReturnActionItem {
    action_item: ActionItemBase,
}

impl ReturnActionItem {
    /// Constructs the item with a value (Java
    /// constructor).
    #[must_use]
    pub fn new(
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        value: ItemId,
    ) -> Self {
        Self::with_optional_value(instruction, line_start_ins, Some(value))
    }

    /// Constructs the item with an optional value
    /// (Java null-value form).
    #[must_use]
    pub fn with_optional_value(
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        value: Option<ItemId>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_value(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
                value,
            ),
        }
    }

    /// The returned value, when present (Java
    /// `value` field, nullable).
    #[must_use]
    pub fn value(&self) -> Option<ItemRc> {
        self.action_item.base.value.and_then(item_rc)
    }
}

impl ReturnActionItem {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    pub(crate) fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(value_id) = self.base().value {
            visitor.visit(value_id);
        }
    }

    pub(crate) fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        match self.value() {
            Some(value) => base_needed_sources(self.base(), &[value]),
            None => base_needed_sources(self.base(), &[]),
        }
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        let args = self.value().map_or_else(Vec::new, |value| {
            vec![value.tokens(shared, state).expr_as2()]
        });
        ItemTokens::as2_stmt(As2Spanned::new(
            As2Span::default(),
            As2StatementKind::Return(args),
        ))
    }

    pub(crate) fn needs_semicolon() -> bool {
        // Return stmt fragments render their own `;`.
        false
    }

    pub(crate) fn is_compile_time() -> bool {
        true
    }

    pub(crate) fn has_side_effect() -> bool {
        true
    }

    pub(crate) fn has_return_value() -> bool {
        false
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        match other.as_item::<ReturnActionItem>() {
            Some(other_item) => match (self.value(), other_item.value()) {
                (Some(left), Some(right)) => left.item_equals(&right),
                (None, None) => true,
                _ => false,
            },
            None => false,
        }
    }

    pub(crate) fn value_equals(&self, other: &ItemRc) -> bool {
        match other.as_item::<ReturnActionItem>() {
            Some(other_item) => match (
                self.action_item.base.value,
                other_item.action_item.base.value,
            ) {
                (Some(left), Some(right)) => objects_value_equals(left, right),
                (None, None) => true,
                _ => false,
            },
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

impl ActionItem for ReturnActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl ExitItem for ReturnActionItem {}

impl SimpleValue for ReturnActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

/// Throw (Java `ThrowActionItem`, exit item).
#[derive(Debug)]
pub struct ThrowActionItem {
    action_item: ActionItemBase,
}

impl ThrowActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        value: ItemId,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_value(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
                Some(value),
            ),
        }
    }

    /// The thrown value (Java `value` field; always
    /// set by the constructor).
    #[must_use]
    pub fn value(&self) -> ItemRc {
        must_rc(self.action_item.base.value_required())
    }
}

impl ThrowActionItem {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    pub(crate) fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(value_id) = self.base().value {
            visitor.visit(value_id);
        }
    }

    pub(crate) fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        base_needed_sources(self.base(), &[self.value()])
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        let value_expr = self.value().tokens(shared, state).expr_as2();
        ItemTokens::as2_stmt(As2Spanned::new(
            As2Span::default(),
            As2StatementKind::Throw(vec![value_expr]),
        ))
    }

    pub(crate) fn needs_semicolon() -> bool {
        // Throw stmt fragments render their own `;`.
        false
    }

    pub(crate) fn has_side_effect() -> bool {
        true
    }

    pub(crate) fn has_return_value() -> bool {
        false
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        match other.as_item::<ThrowActionItem>() {
            Some(other_item) => self.value().item_equals(&other_item.value()),
            None => false,
        }
    }

    pub(crate) fn value_equals(&self, other: &ItemRc) -> bool {
        match other.as_item::<ThrowActionItem>() {
            Some(other_item) => match (
                self.action_item.base.value,
                other_item.action_item.base.value,
            ) {
                (Some(left), Some(right)) => objects_value_equals(left, right),
                (None, None) => true,
                _ => false,
            },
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

impl ActionItem for ThrowActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl ExitItem for ThrowActionItem {}

impl SimpleValue for ThrowActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
