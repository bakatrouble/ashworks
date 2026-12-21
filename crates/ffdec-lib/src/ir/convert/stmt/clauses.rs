// SPDX-License-Identifier: LGPL-3.0-or-later
//! Switch/try statement conversion arms (split of the
//! `stmt::convert_stmt` dispatch chain).

use crate::flash::abc::avm2::model::clauses::exception_avm2_item::{
    exception_type_name, exception_var_name,
};
use crate::flash::abc::avm2::model::clauses::try_avm2_item::TryAvm2Item;
use crate::graph::model::switch_item::SwitchItem;
use crate::ir::{Catch, ExprRef, Stmt, SwitchCase};

use super::helpers::{convert_list, list};
use super::{ConvertCtx, convert_expr};

/// Switch and AVM2-try arms of `convert_stmt` (in dispatch
/// order); `None` when neither item type matches.
pub(super) fn convert_switch_try(
    ctx: &mut ConvertCtx<'_>,
    any: &dyn std::any::Any,
) -> Option<Vec<Stmt>> {
    if let Some(v) = any.downcast_ref::<SwitchItem>() {
        let mut cases = Vec::new();
        for (index, commands) in v.case_commands.iter().enumerate() {
            let values: Vec<ExprRef> = v
                .values_mapping
                .iter()
                .enumerate()
                .filter(|(_, mapped)| **mapped == i32::try_from(index).unwrap_or(-1))
                .map(|(k, _)| convert_expr(ctx, v.case_values[k].as_ref()))
                .collect();
            cases.push(SwitchCase {
                values,
                body: convert_list(
                    ctx,
                    &commands
                        .iter()
                        .map(std::convert::AsRef::as_ref)
                        .collect::<Vec<_>>(),
                ),
            });
        }
        return Some(vec![Stmt::Switch {
            scrutinee: convert_expr(ctx, v.switched_object.as_ref()),
            cases,
            label: v.label_used().then_some(v.loop_base().loop_id()),
            loop_id: v.loop_base().loop_id(),
            additional_default_position: v.additional_default_position,
            additional_default_values: v
                .additional_default_values
                .iter()
                .map(|value| convert_expr(ctx, value.as_ref()))
                .collect(),
        }]);
    }
    if let Some(v) = any.downcast_ref::<TryAvm2Item>() {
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
                    body: v.catch_commands.get(index).map_or_else(Vec::new, |c| {
                        convert_list(
                            ctx,
                            &c.iter()
                                .map(std::convert::AsRef::as_ref)
                                .collect::<Vec<_>>(),
                        )
                    }),
                }
            })
            .collect();
        return Some(vec![Stmt::Try {
            body: list(ctx, v.try_commands.as_deref()),
            catches,
            finally: v.finally_commands.as_ref().map(|f| {
                convert_list(
                    ctx,
                    &f.iter()
                        .map(std::convert::AsRef::as_ref)
                        .collect::<Vec<_>>(),
                )
            }),
        }]);
    }
    None
}
