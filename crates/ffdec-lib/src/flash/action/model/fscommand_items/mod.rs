// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `FSCommandActionItem` and
//! `FSCommand2ActionItem` (`toSource` deferred).
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! landed (6e-110).

mod copy_impl;
use std::any::Any;

use ash_ast::as2::ast::{Expr as As2Expr, ExprKind as As2ExprKind};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase, items_list_equals, items_list_value_equals};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;

fn needed<T: GraphTargetItem + ?Sized>(item: &T, children: &[ItemRc]) -> Vec<GraphSourceItemPos> {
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
    for child in children {
        ret.extend(child.get_needed_sources());
    }
    ret
}

/// FSCommand (Java `FSCommandActionItem`).
#[derive(Debug)]
pub struct FSCommandActionItem {
    action_item: ActionItemBase,
    /// Command operand (Java `command`).
    pub command: ItemId,
    /// Optional parameter operand (Java `parameter`).
    pub parameter: Option<ItemId>,
}

impl FSCommandActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        command: ItemId,
        parameter: Option<ItemId>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            command,
            parameter,
        }
    }
}

impl GraphTargetItem for FSCommandActionItem {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&self, self_id: ItemId) -> Option<ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.command);
        if let Some(parameter) = self.parameter {
            visitor.visit(parameter);
        }
    }

    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        match &self.parameter {
            Some(parameter) => needed(self, &[must_rc(self.command), must_rc(*parameter)]),
            None => needed(self, &[must_rc(self.command)]),
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut args = vec![
            with_item(self.command, |item| {
                item.tokens_try_with(self.command, local_data, "", false)
                    .expr_as2()
            })
            .unwrap_or_else(|| As2Expr::placeholder(String::new())),
        ];
        if let Some(parameter) = self.parameter.as_ref() {
            args.push(
                with_item(*parameter, |item| {
                    item.tokens_try_with(*parameter, local_data, "", false)
                        .expr_as2()
                })
                .unwrap_or_else(|| As2Expr::placeholder(String::new())),
            );
        }
        ItemTokens::as2_expr(As2Spanned::new(
            As2Span::default(),
            As2ExprKind::Call {
                name: Box::new(As2Expr::ident("fscommand")),
                args,
            },
        ))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        match other.as_any().downcast_ref::<FSCommandActionItem>() {
            Some(other_item) => {
                with_item(self.command, |item| {
                    item.item_equals(&must_rc(other_item.command))
                })
                .unwrap_or_default()
                    && match (&self.parameter, &other_item.parameter) {
                        (Some(left), Some(right)) => {
                            with_item(*left, |item| item.item_equals(&must_rc(*right)))
                                .unwrap_or_default()
                        }
                        (None, None) => true,
                        _ => false,
                    }
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &ItemRc) -> bool {
        match other.as_any().downcast_ref::<FSCommandActionItem>() {
            Some(other_item) => {
                objects_value_equals(self.command, other_item.command)
                    && match (&self.parameter, &other_item.parameter) {
                        (Some(left), Some(right)) => objects_value_equals(*left, *right),
                        (None, None) => true,
                        _ => false,
                    }
            }
            None => false,
        }
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl ActionItem for FSCommandActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for FSCommandActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

/// FSCommand2 (Java `FSCommand2ActionItem`).
#[derive(Debug)]
pub struct FSCommand2ActionItem {
    action_item: ActionItemBase,
    /// Arguments (Java `arguments`).
    pub arguments: Vec<ItemId>,
}

impl FSCommand2ActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        arguments: Vec<ItemId>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            arguments,
        }
    }
}

impl GraphTargetItem for FSCommand2ActionItem {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&self, self_id: ItemId) -> Option<ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit_all(&self.arguments);
    }

    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        let mut ret = needed(self, &[]);
        for arg in &self.arguments {
            ret.extend(with_item(*arg, |item| item.get_needed_sources()).unwrap_or_default());
        }
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let args: Vec<As2Expr> = self
            .arguments
            .iter()
            .map(|arg| {
                with_item(*arg, |item| item.tokens(local_data))
                    .map_or_else(|| As2Expr::placeholder(String::new()), ItemTokens::expr_as2)
            })
            .collect();
        ItemTokens::as2_expr(As2Spanned::new(
            As2Span::default(),
            As2ExprKind::Call {
                name: Box::new(As2Expr::ident("fscommand2")),
                args,
            },
        ))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        match other.as_any().downcast_ref::<FSCommand2ActionItem>() {
            Some(other_item) => items_list_equals(&self.arguments, &other_item.arguments),
            None => false,
        }
    }

    fn value_equals(&self, other: &ItemRc) -> bool {
        match other.as_any().downcast_ref::<FSCommand2ActionItem>() {
            Some(other_item) => items_list_value_equals(&self.arguments, &other_item.arguments),
            None => false,
        }
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl ActionItem for FSCommand2ActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for FSCommand2ActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
