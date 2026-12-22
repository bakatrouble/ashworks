// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.InitObjectActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: identifier printing uses
//! the identity stand-in.

use std::any::Any;

use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::ternar_op_item::TernarOpItem;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{
    ActionItem, ActionItemBase, items_list_equals, items_list_value_equals, print_identifier,
    to_string_no_quotes_text,
};
use super::direct_value_action_item::DirectValueActionItem;

/// Init object (Java `InitObjectActionItem`).
#[derive(Debug)]
pub struct InitObjectActionItem {
    action_item: ActionItemBase,
    /// Name items (Java `names`).
    pub names: Vec<crate::graph::item_arena::ItemId>,
    /// Value items (Java `values`).
    pub values: Vec<crate::graph::item_arena::ItemId>,
}

impl InitObjectActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            names: self
                .names
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
            values: self
                .values
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
        }
    }
}

impl InitObjectActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            names: self.names.clone(),
            values: self.values.clone(),
        }
    }
}

impl InitObjectActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        names: Vec<crate::graph::item_arena::ItemId>,
        values: Vec<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            names,
            values,
        }
    }
}

impl GraphTargetItem for InitObjectActionItem {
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
        visitor.visit_all(&self.names);
        visitor.visit_all(&self.values);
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
        for name in &self.names {
            ret.extend(
                crate::graph::item_arena::with_item(*name, |item| item.get_needed_sources())
                    .unwrap_or_default(),
            );
        }
        for value in &self.values {
            ret.extend(
                crate::graph::item_arena::with_item(*value, |item| item.get_needed_sources())
                    .unwrap_or_default(),
            );
        }
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        // Java iterates values in reverse (stack order).
        let pairs_toks: Vec<String> = (0..self.values.len())
            .rev()
            .map(|index| {
                let name = &self.names[index];
                let simple_direct = crate::graph::unit_arena::must_rc(*name)
                    .as_any()
                    .downcast_ref::<DirectValueActionItem>()
                    .is_some_and(crate::graph::simple_value::SimpleValue::is_simple_value);
                let name_toks: String = if simple_direct {
                    let printed = print_identifier(&to_string_no_quotes_text(
                        &**crate::graph::unit_arena::must_rc(*name),
                        local_data,
                    ));
                    ItemTokens::literal_as2(&printed).render_as2()
                } else {
                    let name_toks =
                        crate::graph::item_arena::with_item(*name, |item| item.tokens(local_data))
                            .unwrap_or_default()
                            .render_as2();
                    format!("({name_toks})")
                };
                let value = &self.values[index];
                let value_toks: String = if crate::graph::unit_arena::must_rc(*value)
                    .as_any()
                    .downcast_ref::<TernarOpItem>()
                    .is_some()
                {
                    let value_toks =
                        crate::graph::item_arena::with_item(*value, |item| item.tokens(local_data))
                            .unwrap_or_default()
                            .render_as2();
                    format!("({value_toks})")
                } else {
                    crate::graph::item_arena::with_item(*value, |item| item.tokens(local_data))
                        .unwrap_or_default()
                        .render_as2()
                };
                format!("{name_toks}:{value_toks}")
            })
            .collect();
        ItemTokens::literal_as2(&format!("{{{}}}", pairs_toks.join(",")))
    }

    fn has_side_effect(&self) -> bool {
        self.names.iter().any(|name| {
            crate::graph::item_arena::with_item(*name, |item| item.has_side_effect())
                .unwrap_or_default()
        }) || self.values.iter().any(|value| {
            crate::graph::item_arena::with_item(*value, |item| item.has_side_effect())
                .unwrap_or_default()
        })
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
        match other.as_any().downcast_ref::<InitObjectActionItem>() {
            Some(other_item) => {
                items_list_equals(&self.names, &other_item.names)
                    && items_list_equals(&self.values, &other_item.values)
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<InitObjectActionItem>() {
            Some(other_item) => {
                items_list_value_equals(&self.names, &other_item.names)
                    && items_list_value_equals(&self.values, &other_item.values)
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

impl ActionItem for InitObjectActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for InitObjectActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
