// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.NewObjectActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! landed (6e-110); identifier printing uses the identity
//! stand-in.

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

use super::action_item::{
    ActionItem, ActionItemBase, items_list_equals, items_list_value_equals, print_identifier,
    to_string_no_quotes_text,
};

/// New object (Java `NewObjectActionItem`).
#[derive(Debug)]
pub struct NewObjectActionItem {
    action_item: ActionItemBase,
    /// Resolved object (Java `resolvedObject`).
    pub resolved_object: Option<crate::graph::item_arena::ItemId>,
    /// Constructor name item (Java `objectName`).
    pub object_name: crate::graph::item_arena::ItemId,
    /// Arguments (Java `arguments`).
    pub arguments: Vec<crate::graph::item_arena::ItemId>,
}

impl NewObjectActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            resolved_object: self.resolved_object.map(|id| arena.copy_subtree(id)),
            object_name: arena.copy_subtree(self.object_name),
            arguments: self
                .arguments
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
        }
    }
}

impl NewObjectActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            resolved_object: self.resolved_object,
            object_name: self.object_name,
            arguments: self.arguments.clone(),
        }
    }
}

impl NewObjectActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        object_name: crate::graph::item_arena::ItemId,
        arguments: Vec<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            resolved_object: None,
            object_name,
            arguments,
        }
    }
}

impl GraphTargetItem for NewObjectActionItem {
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
        visitor.visit(self.object_name);
        visitor.visit_all(&self.arguments);
    }

    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        let mut ret: Vec<GraphSourceItemPos> = Vec::new();
        if let Some(src) = &self.base().src {
            ret.push(GraphSourceItemPos::new(*src, self.get_pos()));
        }
        ret.extend(
            self.base()
                .more_src
                .iter()
                .map(|pos| GraphSourceItemPos::new(pos.item, pos.pos)),
        );
        ret.extend(
            crate::graph::item_arena::with_item(self.object_name, |item| item.get_needed_sources())
                .unwrap_or_default(),
        );
        for arg in &self.arguments {
            ret.extend(
                crate::graph::item_arena::with_item(*arg, |item| item.get_needed_sources())
                    .unwrap_or_default(),
            );
        }
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let name = print_identifier(&to_string_no_quotes_text(
            &**crate::graph::unit_arena::must_rc(self.object_name),
            local_data,
        ));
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
        ItemTokens::literal_as2(&format!("new {name}({})", args_toks.join(",")))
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
        match other.as_any().downcast_ref::<NewObjectActionItem>() {
            Some(other_item) => {
                crate::graph::item_arena::with_item(self.object_name, |item| {
                    item.item_equals(&crate::graph::unit_arena::must_rc(other_item.object_name))
                })
                .unwrap_or_default()
                    && items_list_equals(&self.arguments, &other_item.arguments)
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<NewObjectActionItem>() {
            Some(other_item) => {
                objects_value_equals(self.object_name, other_item.object_name)
                    && items_list_value_equals(&self.arguments, &other_item.arguments)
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

impl ActionItem for NewObjectActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for NewObjectActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
