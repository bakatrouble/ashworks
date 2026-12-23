// SPDX-License-Identifier: LGPL-3.0-or-later
//! `GraphTargetItem` impl for `SetLocalAvm2Item`
//! (split for the layout limit).

use std::any::Any;

use ash_ast::as3::ast::{AssignOp, Expr as As3Expr, ExprKind as As3ExprKind};
use ash_ids::Symbol;

use crate::flash::abc::avm2::instructions::set_type_ins::handle_set_coerce;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::{ItemArena, ItemId, ItemRc, with_item};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::token_render::{as3_assign_op, as3_option_expr};
use crate::graph::type_item::TypeItem;

use super::super::avm2_item::local_reg_name;
use super::SetLocalAvm2Item;
impl GraphTargetItem for SetLocalAvm2Item {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&self, self_id: ItemId) -> Option<ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        // Java: super.visit (the base value), then the
        // compound value.
        if let Some(value) = self.get_value() {
            visitor.visit(value);
        }
        if let Some(compound_value) = self.compound_value {
            visitor.visit(compound_value);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let name = local_reg_name(
            &local_data.local_reg_names,
            self.reg_index,
            &local_data.used_deobfuscations,
        );
        if self.hide_value {
            return ItemTokens::as3_expr(ItemTokens::as3_parsed(&name));
        }
        let target = As3Expr::spanless(As3ExprKind::Ident(Symbol::intern(&name)));
        // Java SetTypeIns.handleSetCoerce(value, type).toString
        // (2-arg funnel) for the plain value.
        if let Some(compound_operator) = self.compound_operator {
            let value = self.compound_value.and_then(|__value_id| {
                with_item(__value_id, |value| {
                    value.tokens_try_with(__value_id, local_data, "", false)
                })
            });
            if let Some(op) = as3_assign_op(compound_operator) {
                return ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Assign {
                    op,
                    target: Box::new(target),
                    value: Box::new(as3_option_expr(value)),
                }));
            }
            let value_toks = value.as_ref().map_or_default(ItemTokens::render_as3);
            return ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Placeholder(format!(
                "{name} {}= {value_toks}",
                compound_operator.text()
            ))));
        }
        let value = self.get_value().and_then(|value| {
            with_item(handle_set_coerce(value, self.type_item), |item| {
                item.tokens_try_with(
                    handle_set_coerce(value, self.type_item),
                    local_data,
                    "",
                    false,
                )
            })
        });
        ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Assign {
            op: AssignOp::Eq,
            target: Box::new(target),
            value: Box::new(as3_option_expr(value)),
        }))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        match &self.type_item {
            Some(type_item) => *type_item,
            None => TypeItem::unbounded_boxed(),
        }
    }

    fn get_precedence(&self) -> i32 {
        if self.hide_value {
            PRECEDENCE_PRIMARY
        } else {
            self.avm2.base.precedence
        }
    }

    fn needs_semicolon(&self) -> bool {
        true
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<SetLocalAvm2Item>()
            .is_some_and(|other_item| {
                self.reg_index == other_item.reg_index
                    && match (self.get_value(), other_item.get_value()) {
                        (None, None) => true,
                        (Some(a), Some(b)) => objects_value_equals(a, b),
                        _ => false,
                    }
            })
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}
