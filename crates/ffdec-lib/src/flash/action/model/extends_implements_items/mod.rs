// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `ExtendsActionItem` and
//! `ImplementsOpActionItem` (`toSource` deferred).
//! The two Java files are kept as separate items here
//! (one module; mapping recorded in the port map).

mod copy_impl;

use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{PRECEDENCE_PRIMARY, TargetBase, objects_value_equals};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_enum::GraphItem;
use ash_ast::as2::ast::Expr as As2Expr;

use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{
    ActionItem, ActionItemBase, items_list_equals, items_list_value_equals, strip_quotes_tokens,
};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;

fn needed(item: &TargetBase, children: &[ItemRc]) -> Vec<GraphSourceItemPos> {
    let mut ret: Vec<GraphSourceItemPos> = Vec::new();
    if let Some(src) = &item.src {
        ret.push(GraphSourceItemPos::new(*src, item.pos));
    }
    ret.extend(
        item.more_src
            .iter()
            .map(|pos| GraphSourceItemPos::new(pos.item, pos.pos)),
    );
    for child in children {
        ret.extend(child.get_needed_sources());
    }
    ret
}

/// Extends (Java `ExtendsActionItem`).
#[derive(Debug)]
pub struct ExtendsActionItem {
    action_item: ActionItemBase,
    /// Subclass operand (Java `subclass`).
    pub subclass: ItemId,
    /// Superclass operand (Java `superclass`).
    pub superclass: ItemId,
}

impl ExtendsActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        subclass: ItemId,
        superclass: ItemId,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            subclass,
            superclass,
        }
    }
}

impl ExtendsActionItem {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    pub(crate) fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.subclass);
        visitor.visit(self.superclass);
    }

    pub(crate) fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        needed(
            self.base(),
            &[must_rc(self.subclass), must_rc(self.superclass)],
        )
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        ItemTokens::as2_expr(As2Expr::placeholder(format!(
            "{} extends {}",
            with_item(self.subclass, |item| item
                .tokens(shared, state)
                .render_as2())
            .unwrap_or_default(),
            strip_quotes_tokens(&must_rc(self.superclass), shared, state).render_as2()
        )))
    }

    pub(crate) fn has_return_value() -> bool {
        false
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        match other.as_item::<ExtendsActionItem>() {
            Some(other_item) => {
                with_item(self.subclass, |item| {
                    item.item_equals(&must_rc(other_item.subclass))
                })
                .unwrap_or_default()
                    && with_item(self.superclass, |item| {
                        item.item_equals(&must_rc(other_item.superclass))
                    })
                    .unwrap_or_default()
            }
            None => false,
        }
    }

    pub(crate) fn value_equals(&self, other: &ItemRc) -> bool {
        match other.as_item::<ExtendsActionItem>() {
            Some(other_item) => {
                objects_value_equals(self.subclass, other_item.subclass)
                    && objects_value_equals(self.superclass, other_item.superclass)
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

impl ActionItem for ExtendsActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for ExtendsActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

/// Implements (Java `ImplementsOpActionItem`).
#[derive(Debug)]
pub struct ImplementsOpActionItem {
    action_item: ActionItemBase,
    /// Subclass operand (Java `subclass`).
    pub subclass: ItemId,
    /// Superclass operands (Java `superclasses`).
    pub superclasses: Vec<ItemId>,
}

impl ImplementsOpActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        subclass: ItemId,
        superclasses: Vec<ItemId>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            subclass,
            superclasses,
        }
    }
}

impl ImplementsOpActionItem {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    pub(crate) fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.subclass);
        for superclass in &self.superclasses {
            visitor.visit(*superclass);
        }
    }

    pub(crate) fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        let mut ret = needed(self.base(), &[must_rc(self.subclass)]);
        for superclass in &self.superclasses {
            ret.extend(with_item(*superclass, GraphItem::get_needed_sources).unwrap_or_default());
        }
        ret
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        let supers_toks: Vec<String> = self
            .superclasses
            .iter()
            .map(|superclass| {
                with_item(*superclass, |item| item.tokens(shared, state).render_as2())
                    .unwrap_or_default()
            })
            .collect();
        ItemTokens::as2_expr(As2Expr::placeholder(format!(
            "{} implements {}",
            with_item(self.subclass, |item| item
                .tokens(shared, state)
                .render_as2())
            .unwrap_or_default(),
            supers_toks.join(",")
        )))
    }

    pub(crate) fn has_return_value() -> bool {
        true
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        match other.as_item::<ImplementsOpActionItem>() {
            Some(other_item) => {
                with_item(self.subclass, |item| {
                    item.item_equals(&must_rc(other_item.subclass))
                })
                .unwrap_or_default()
                    && items_list_equals(&self.superclasses, &other_item.superclasses)
            }
            None => false,
        }
    }

    pub(crate) fn value_equals(&self, other: &ItemRc) -> bool {
        match other.as_item::<ImplementsOpActionItem>() {
            Some(other_item) => {
                objects_value_equals(self.subclass, other_item.subclass)
                    && items_list_value_equals(&self.superclasses, &other_item.superclasses)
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

impl ActionItem for ImplementsOpActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for ImplementsOpActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
