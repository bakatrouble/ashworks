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
use ash_ast::as2::ast::{Expr as As2Expr, ExprKind as As2ExprKind, ObjectKey};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::ternar_op_item::TernarOpItem;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{
    ActionItem, ActionItemBase, items_list_equals, items_list_value_equals, print_identifier,
    to_string_no_quotes,
};
use super::direct_value_action_item::DirectValueActionItem;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;

/// Init object (Java `InitObjectActionItem`).
#[derive(Debug)]
pub struct InitObjectActionItem {
    action_item: ActionItemBase,
    /// Name items (Java `names`).
    pub names: Vec<ItemId>,
    /// Value items (Java `values`).
    pub values: Vec<ItemId>,
}

impl InitObjectActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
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
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        names: Vec<ItemId>,
        values: Vec<ItemId>,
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
            ret.extend(with_item(*name, |item| item.get_needed_sources()).unwrap_or_default());
        }
        for value in &self.values {
            ret.extend(with_item(*value, |item| item.get_needed_sources()).unwrap_or_default());
        }
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        // Java iterates values in reverse (stack order).
        let fields: Vec<(ObjectKey, As2Expr)> = (0..self.values.len())
            .rev()
            .map(|index| {
                let name = &self.names[index];
                let simple_direct = must_rc(*name)
                    .as_any()
                    .downcast_ref::<DirectValueActionItem>()
                    .is_some_and(SimpleValue::is_simple_value);
                let key = if simple_direct {
                    let printed =
                        print_identifier(&to_string_no_quotes(&**must_rc(*name), local_data));
                    ObjectKey::Name(printed)
                } else {
                    let name_expr = with_item(*name, |item| item.tokens(local_data)).map_or_else(
                        || {
                            As2Spanned::new(
                                As2Span::default(),
                                As2ExprKind::Placeholder(String::new()),
                            )
                        },
                        ItemTokens::expr_as2,
                    );
                    ObjectKey::Computed(Box::new(name_expr))
                };
                let value_item = &self.values[index];
                let mut value = with_item(*value_item, |item| item.tokens(local_data)).map_or_else(
                    || As2Spanned::new(As2Span::default(), As2ExprKind::Placeholder(String::new())),
                    ItemTokens::expr_as2,
                );
                if must_rc(*value_item)
                    .as_any()
                    .downcast_ref::<TernarOpItem>()
                    .is_some()
                {
                    value = As2Spanned::new(
                        As2Span::default(),
                        As2ExprKind::Parenthesis(Box::new(value)),
                    );
                }
                (key, value)
            })
            .collect();
        ItemTokens::as2_expr(As2Spanned::new(
            As2Span::default(),
            As2ExprKind::InitObject(fields),
        ))
    }

    fn has_side_effect(&self) -> bool {
        self.names
            .iter()
            .any(|name| with_item(*name, |item| item.has_side_effect()).unwrap_or_default())
            || self
                .values
                .iter()
                .any(|value| with_item(*value, |item| item.has_side_effect()).unwrap_or_default())
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        match other.as_any().downcast_ref::<InitObjectActionItem>() {
            Some(other_item) => {
                items_list_equals(&self.names, &other_item.names)
                    && items_list_equals(&self.values, &other_item.values)
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &ItemRc) -> bool {
        match other.as_any().downcast_ref::<InitObjectActionItem>() {
            Some(other_item) => {
                items_list_value_equals(&self.names, &other_item.names)
                    && items_list_value_equals(&self.values, &other_item.values)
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
