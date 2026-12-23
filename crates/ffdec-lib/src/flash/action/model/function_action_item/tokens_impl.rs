// SPDX-License-Identifier: LGPL-3.0-or-later
//! `GraphTargetItem` impl for `FunctionActionItem`
//! (split from `mod` for the layout limit).

use std::any::Any;

use ash_ast::as2::ast::{
    ExprKind as As2ExprKind, Function as As2Function, FunctionArgument, FunctionSignature,
    FunctionType, StatementKind as As2StatementKind,
};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::flash::EcmaValue;
use crate::flash::action::swf4::push::RegisterNumber;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::type_item::TypeItem;

use super::super::action_item::{is_valid_name, print_identifier};
use super::super::exit_items::ReturnActionItem;
use super::FunctionActionItem;
use crate::graph::graph::graph_to_string::graph_to_tokens;
use crate::graph::item_arena::ItemArena;
impl GraphTargetItem for FunctionActionItem {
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
        // Java visit = visitNoBlock + visitAll(actions).
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            if let Some(id) = &self.calculated_function_name {
                visitor.visit(*id);
            }
            for id in &self.actions {
                visitor.visit(*id);
            }
        }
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
        if let Some(arena) = current_arena() {
            let arena = arena.borrow();
            for id in &self.actions {
                ret.extend(arena.get(*id).get_needed_sources());
            }
        }
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let _name = self.printed_name(local_data);
        let function_type = match (self.is_getter, self.is_setter) {
            (true, true) => FunctionType::GetterSetter,
            (true, false) => FunctionType::Getter,
            (false, true) => FunctionType::Setter,
            (false, false) => FunctionType::Regular,
        };
        let name_toks: String =
            if self.calculated_function_name.is_some() || !self.function_name.is_empty() {
                self.function_name_tokens(local_data).render_as2()
            } else {
                String::new()
            };
        let params: Vec<String> = self
            .param_names
            .iter()
            .enumerate()
            .map(|(index, pname)| {
                let resolved = if pname.is_empty() {
                    match &self.param_registers {
                        Some(registers) => registers
                            .get(index)
                            .map_or_else(String::new, |reg| RegisterNumber::new(*reg).translate()),
                        None => RegisterNumber::new(
                            self.reg_start + i32::try_from(index).unwrap_or(i32::MAX),
                        )
                        .translate(),
                    }
                } else {
                    pname.clone()
                };
                if is_valid_name(&resolved, &[]) {
                    resolved
                } else {
                    print_identifier(&resolved)
                }
            })
            .collect();
        // Java scope swap (forFunction) around the body.
        let mut owned = local_data.clone();
        let scoped = owned
            .as2_class_member_scope
            .as_ref()
            .map(|s| s.for_function(self));
        owned.as2_class_member_scope = scoped;
        let body_tokens = match current_arena() {
            Some(_arena) => graph_to_tokens(&self.actions, &owned),
            None => ItemTokens::empty(false),
        };
        let body = match body_tokens.stmt_as2().value {
            As2StatementKind::Block(stmts) => stmts,
            other => vec![As2Spanned::new(As2Span::default(), other)],
        };
        let trimmed_name = name_toks.trim();
        let signature = FunctionSignature {
            name: (!trimmed_name.is_empty())
                .then(|| As2Spanned::new(As2Span::default(), trimmed_name.to_string())),
            args: params
                .into_iter()
                .map(|name| FunctionArgument {
                    name,
                    type_name: None,
                })
                .collect(),
            return_type: None,
            function_type,
        };
        ItemTokens::as2_expr(As2Spanned::new(
            As2Span::default(),
            As2ExprKind::Function(As2Function { signature, body }),
        ))
    }

    fn get_result(&self) -> Option<EcmaValue> {
        // Java: last action's ReturnActionItem value
        // result, else 0. A null return value yields
        // null upstream (NPE in Java's caller-free
        // form); the port returns the fallback 0.
        if let (Some(last_id), Some(arena)) = (self.actions.last().copied(), current_arena()) {
            let arena = arena.borrow();
            if let Some(ret) = arena
                .get(last_id)
                .as_any()
                .downcast_ref::<ReturnActionItem>()
                && let Some(value) = ret.value()
            {
                return value.get_result();
            }
        }
        Some(EcmaValue::Number(0.0))
    }

    fn needs_semicolon(&self) -> bool {
        false
    }

    fn needs_new_line(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}
