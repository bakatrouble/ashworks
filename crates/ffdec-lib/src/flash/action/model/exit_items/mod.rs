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
use std::any::Any;

use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::exit_item::ExitItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};

fn base_needed_sources(
    item: &dyn GraphTargetItem,
    extra: &[&dyn GraphTargetItem],
) -> Vec<GraphSourceItemPos> {
    let mut ret: Vec<GraphSourceItemPos> = Vec::new();
    if let Some(src) = &item.base().src {
        ret.push(GraphSourceItemPos::new(*src, item.get_pos()));
    }
    ret.extend(
        item.base()
            .more_src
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
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        value: crate::graph::item_arena::ItemId,
    ) -> Self {
        Self::with_optional_value(instruction, line_start_ins, Some(value))
    }

    /// Constructs the item with an optional value
    /// (Java null-value form).
    #[must_use]
    pub fn with_optional_value(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        value: Option<crate::graph::item_arena::ItemId>,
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
    pub fn value(&self) -> Option<crate::graph::item_arena::ItemRc> {
        self.action_item
            .base
            .value
            .and_then(crate::graph::item_arena::item_rc)
    }
}

impl GraphTargetItem for ReturnActionItem {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(value_id) = self.base().value {
            visitor.visit(value_id);
        }
    }

    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        match self.value() {
            Some(value) => base_needed_sources(self, &[&**value]),
            None => base_needed_sources(self, &[]),
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        match self.value() {
            None => ItemTokens::literal_as2("return"),
            Some(value) => ItemTokens::literal_as2(&format!(
                "return {}",
                value.tokens(local_data).render_as2()
            )),
        }
    }

    fn is_compile_time(&self) -> bool {
        true
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<ReturnActionItem>() {
            Some(other_item) => match (self.value(), other_item.value()) {
                (Some(left), Some(right)) => left.item_equals(&right),
                (None, None) => true,
                _ => false,
            },
            None => false,
        }
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<ReturnActionItem>() {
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
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        value: crate::graph::item_arena::ItemId,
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
    #[expect(
        clippy::expect_used,
        reason = "constructor always sets the wrapped value, as Java's super(value)"
    )]
    pub fn value(&self) -> crate::graph::item_arena::ItemRc {
        crate::graph::unit_arena::must_rc(
            self.action_item
                .base
                .value
                .expect("value set by constructor"),
        )
    }
}

impl GraphTargetItem for ThrowActionItem {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(value_id) = self.base().value {
            visitor.visit(value_id);
        }
    }

    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        base_needed_sources(self, &[&**self.value()])
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        ItemTokens::literal_as2(&format!(
            "throw {}",
            self.value().tokens(local_data).render_as2()
        ))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<ThrowActionItem>() {
            Some(other_item) => self.value().item_equals(&other_item.value()),
            None => false,
        }
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<ThrowActionItem>() {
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
