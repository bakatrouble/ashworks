// SPDX-License-Identifier: LGPL-3.0-or-later
//! Switch/try statement conversion arms (split of the
//! `stmt::convert_stmt` dispatch chain).

use crate::flash::abc::avm2::model::clauses::exception_avm2_item::{
    exception_type_name, exception_var_name,
};
use crate::flash::abc::avm2::model::clauses::try_avm2_item::TryAvm2Item;
use crate::flash::action::model::clauses::for_in_action_item::ForInActionItem;
use crate::flash::action::model::clauses::if_frame_loaded_action_item::IfFrameLoadedActionItem;
use crate::flash::action::model::clauses::tell_target_action_item::TellTargetActionItem;
use crate::flash::action::model::clauses::with_action_item::WithActionItem;
use crate::flash::action::model::get_variable_action_item::GetVariableActionItem;
use crate::flash::action::model::store_register_action_item::StoreRegisterActionItem;
use crate::graph::model::switch_item::SwitchItem;
use crate::ir::{Catch, ExprRef, Stmt, SwitchCase};

use super::helpers::{convert_list, convert_trimmed, set_type_object, strip_quotes_expr};
use super::{ConvertCtx, convert_expr};
use crate::graph::item_arena::current_arena;

/// Switch and AVM2-try arms of `convert_stmt` (in dispatch
/// order); `None` when neither item type matches.
pub(super) fn convert_switch_try(
    ctx: &mut ConvertCtx<'_>,
    any: &dyn std::any::Any,
) -> Option<Vec<Stmt>> {
    if let Some(v) = any.downcast_ref::<SwitchItem>() {
        let Some(_arena) = current_arena() else {
            return Some(Vec::new());
        };
        let mut cases = Vec::new();
        for (index, commands) in v.case_commands.iter().enumerate() {
            let values: Vec<ExprRef> = v
                .values_mapping
                .iter()
                .enumerate()
                .filter(|(_, mapped)| **mapped == i32::try_from(index).unwrap_or(-1))
                .map(|(k, _)| convert_expr(ctx, v.case_values[k]))
                .collect();
            cases.push(SwitchCase {
                values,
                body: convert_list(ctx, commands),
            });
        }
        return Some(vec![Stmt::Switch {
            scrutinee: convert_expr(ctx, v.switched_object),
            cases,
            label: v.label_used().then_some(v.loop_base().loop_id()),
            loop_id: v.loop_base().loop_id(),
            additional_default_position: v.additional_default_position,
            additional_default_values: v
                .additional_default_values
                .iter()
                .map(|value| convert_expr(ctx, *value))
                .collect(),
        }]);
    }
    if let Some(v) = any.downcast_ref::<TryAvm2Item>() {
        let Some(_arena) = current_arena() else {
            return Some(Vec::new());
        };
        let catches = v
            .catch_exceptions
            .iter()
            .enumerate()
            .map(|(index, exception)| {
                let mut var = exception_var_name(exception, ctx.ld());
                if var.is_empty() {
                    var.clone_from(&v.fin_catch_name);
                }
                Catch {
                    var,
                    ty: exception_type_name(exception, ctx.ld()),
                    body: v
                        .catch_commands
                        .get(index)
                        .map_or_else(Vec::new, |c| convert_list(ctx, c)),
                }
            })
            .collect();
        return Some(vec![Stmt::Try {
            body: v
                .try_commands
                .as_ref()
                .map_or_else(Vec::new, |c| convert_list(ctx, c)),
            catches,
            finally: v.finally_commands.as_ref().map(|f| convert_list(ctx, f)),
        }]);
    }
    None
}

pub(super) fn convert_with_forin(
    ctx: &mut ConvertCtx<'_>,
    any: &dyn std::any::Any,
    item_id: crate::graph::item_arena::ItemId,
) -> Option<Vec<Stmt>> {
    let item_rc = crate::graph::unit_arena::must_rc(item_id);
    let item = &**item_rc;
    if let Some(v) = any.downcast_ref::<WithActionItem>() {
        let target = convert_expr(ctx, v.scope);
        let mut scoped = ctx.ld().clone();
        scoped.as2_class_member_scope = None;
        let previous = ctx.set_scoped_ld(scoped);
        let body = match crate::graph::item_arena::current_arena() {
            Some(_) => convert_list(ctx, &v.items),
            None => Vec::new(),
        };
        ctx.restore_ld(previous);
        return Some(vec![Stmt::With { target, body }]);
    }
    if let Some(v) = any.downcast_ref::<ForInActionItem>() {
        let define = crate::graph::unit_arena::must_rc(v.variable_name)
            .as_any()
            .downcast_ref::<StoreRegisterActionItem>()
            .is_some_and(|item| item.define);
        let variable = set_type_object(&**crate::graph::unit_arena::must_rc(v.variable_name)).map(
            |object_id| {
                crate::graph::item_arena::with_item_mut(object_id, |object| {
                    if let Some(var) = object.as_any_mut().downcast_mut::<GetVariableActionItem>() {
                        var.print_obfuscated_name = true;
                    }
                });
                strip_quotes_expr(ctx, object_id)
            },
        );
        let obj = convert_expr(ctx, v.enum_variable);
        let body = match crate::graph::item_arena::current_arena() {
            Some(_) => convert_list(ctx, &v.commands),
            None => Vec::new(),
        };
        return Some(vec![Stmt::As2ForIn {
            define,
            variable,
            obj,
            body,
            label: v.label_used().then_some(v.loop_id()),
        }]);
    }
    if let Some(v) = any.downcast_ref::<IfFrameLoadedActionItem>() {
        return Some(vec![Stmt::As2IfFrameLoaded {
            frame: convert_expr(ctx, v.frame_id()),
            body: match crate::graph::item_arena::current_arena() {
                Some(_) => convert_trimmed(ctx, v.get_actions()),
                None => Vec::new(),
            },
            store_size: super::helpers::frame_loaded_store_size(item),
        }]);
    }
    if let Some(v) = any.downcast_ref::<TellTargetActionItem>() {
        let (target, body) = match crate::graph::item_arena::current_arena() {
            Some(_) => {
                let target = convert_expr(ctx, v.target);
                (target, convert_list(ctx, &v.commands))
            }
            None => (convert_expr(ctx, item_id), Vec::new()),
        };
        return Some(vec![Stmt::As2TellTarget { target, body }]);
    }
    None
}
