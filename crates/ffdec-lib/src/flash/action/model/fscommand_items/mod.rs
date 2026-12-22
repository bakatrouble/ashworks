// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `FSCommandActionItem` and
//! `FSCommand2ActionItem` (`toSource` deferred).
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! landed (6e-110).

mod copy_impl;
use std::any::Any;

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

fn needed(
    item: &dyn GraphTargetItem,
    children: &[&dyn GraphTargetItem],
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
    pub command: crate::graph::item_arena::ItemId,
    /// Optional parameter operand (Java `parameter`).
    pub parameter: Option<crate::graph::item_arena::ItemId>,
}

impl FSCommandActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        command: crate::graph::item_arena::ItemId,
        parameter: Option<crate::graph::item_arena::ItemId>,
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
        visitor.visit(self.command);
        if let Some(parameter) = self.parameter {
            visitor.visit(parameter);
        }
    }

    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        match &self.parameter {
            Some(parameter) => needed(
                self,
                &[
                    &**crate::graph::unit_arena::must_rc(self.command),
                    &**crate::graph::unit_arena::must_rc(*parameter),
                ],
            ),
            None => needed(self, &[&**crate::graph::unit_arena::must_rc(self.command)]),
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let command_toks = crate::graph::item_arena::with_item(self.command, |item| {
            item.tokens_try_with(self.command, local_data, "", false)
                .render_as2()
        })
        .unwrap_or_default();
        let parameter_toks: String = self.parameter.as_ref().map_or_default(|parameter| {
            let parameter_toks_inner = crate::graph::item_arena::with_item(*parameter, |item| {
                item.tokens_try_with(*parameter, local_data, "", false)
            })
            .unwrap_or_default()
            .render_as2();
            format!(",{parameter_toks_inner}")
        });
        ItemTokens::literal_as2(&format!("fscommand({command_toks}{parameter_toks})"))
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
        match other.as_any().downcast_ref::<FSCommandActionItem>() {
            Some(other_item) => {
                crate::graph::item_arena::with_item(self.command, |item| {
                    item.item_equals(&crate::graph::unit_arena::must_rc(other_item.command))
                })
                .unwrap_or_default()
                    && match (&self.parameter, &other_item.parameter) {
                        (Some(left), Some(right)) => {
                            crate::graph::item_arena::with_item(*left, |item| {
                                item.item_equals(&crate::graph::unit_arena::must_rc(*right))
                            })
                            .unwrap_or_default()
                        }
                        (None, None) => true,
                        _ => false,
                    }
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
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
    pub arguments: Vec<crate::graph::item_arena::ItemId>,
}

impl FSCommand2ActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        arguments: Vec<crate::graph::item_arena::ItemId>,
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
        visitor.visit_all(&self.arguments);
    }

    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        let mut ret = needed(self, &[]);
        for arg in &self.arguments {
            ret.extend(
                crate::graph::item_arena::with_item(*arg, |item| item.get_needed_sources())
                    .unwrap_or_default(),
            );
        }
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let args_toks: Vec<String> = self
            .arguments
            .iter()
            .map(|arg| {
                crate::graph::item_arena::with_item(*arg, |item| {
                    item.tokens(local_data).render_as2()
                })
                .unwrap_or_default()
            })
            .collect();
        ItemTokens::literal_as2(&format!("fscommand2({})", args_toks.join(",")))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        true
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
        match other.as_any().downcast_ref::<FSCommand2ActionItem>() {
            Some(other_item) => items_list_equals(&self.arguments, &other_item.arguments),
            None => false,
        }
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<FSCommand2ActionItem>() {
            Some(other_item) => items_list_value_equals(&self.arguments, &other_item.arguments),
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
