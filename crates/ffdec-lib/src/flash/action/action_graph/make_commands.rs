// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ActionGraph.makeAllCommands` (split from
//! `hooks` for the layout limit): enumerate-item
//! preservation plus unused temporary-register
//! promotion.

use crate::graph::graph::Graph;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::{Dialect, ExprKind, Lit, Stmt};

use super::super::model::enumerate_action_item::EnumerateActionItem;
use super::super::model::store_register_action_item::StoreRegisterActionItem;
use super::super::model::temporary_register::TemporaryRegister;
use super::super::model::temporary_register_mark::TemporaryRegisterMark;
use super::ActionGraph;

fn store_matches_register(value: crate::graph::item_arena::ItemId, reg_id: i32) -> bool {
    crate::graph::item_arena::with_item_mut(value, |item| {
        item.as_any_mut()
            .downcast_mut::<StoreRegisterActionItem>()
            .is_some_and(|store| {
                let matched = store.register.number == reg_id;
                if matched {
                    store.temporary = false;
                }
                matched
            })
    })
    .unwrap_or_default()
}

pub(super) fn make_all_commands_impl(
    state: &ActionGraph,
    graph: &Graph,
    commands: &mut Vec<crate::graph::item_arena::ItemId>,
    stack: &mut TranslateStack,
) {
    let enumerate = if commands.last().is_some_and(|last| {
        crate::graph::item_arena::current_arena().is_some_and(|arena| {
            arena
                .borrow()
                .get(*last)
                .as_any()
                .downcast_ref::<EnumerateActionItem>()
                .is_some()
        })
    }) {
        commands.pop()
    } else {
        None
    };
    graph.base_make_all_commands(commands, stack);
    let var_names: Vec<String> = state
        .source
        .variables
        .borrow()
        .keys()
        .filter(|name| name.starts_with("__register"))
        .cloned()
        .collect();
    for var_name in var_names {
        let reg_id = {
            let vars = state.source.variables.borrow();
            vars.get(&var_name).and_then(|value| {
                let value_rc = crate::graph::unit_arena::must_rc(*value);
                let temp = value_rc.as_any().downcast_ref::<TemporaryRegister>()?;
                if temp.used {
                    return None;
                }
                let st = temp.value();
                if super::super::model::set_type_action_item::set_type_get_value(&**st).is_some() {
                    Some(temp.get_reg_id())
                } else {
                    None
                }
            })
        };
        let Some(reg_id) = reg_id else {
            continue;
        };
        for (index, command_id) in commands.iter().enumerate() {
            let Some(mark) = crate::graph::item_arena::current_arena().and_then(|arena| {
                arena
                    .borrow()
                    .get(*command_id)
                    .as_any()
                    .downcast_ref::<TemporaryRegisterMark>()
                    .map(super::super::model::temporary_register_mark::TemporaryRegisterMark::arena_copy)
            }) else {
                continue;
            };
            if mark.temp_reg.get_reg_id() != reg_id {
                continue;
            }
            // Un-temporary the store inside the variables
            // entry, then move its set item into commands.
            let replacement = {
                let mut vars = state.source.variables.borrow_mut();
                let mut replacement: Option<crate::graph::item_arena::ItemId> = None;
                if let Some(entry_id) = vars.get(&var_name).copied() {
                    let st_box = crate::graph::item_arena::with_item_mut(entry_id, |item| {
                        item.as_any_mut()
                            .downcast_mut::<TemporaryRegister>()
                            .and_then(
                            super::super::model::temporary_register::TemporaryRegister::value_mut,
                        )
                    })
                    .flatten();
                    if let Some(st_box) = st_box {
                        if let Some(value) =
                            super::super::model::set_type_action_item::set_type_get_value(
                                &**crate::graph::unit_arena::must_rc(st_box),
                            )
                            && store_matches_register(value, reg_id)
                        {
                            crate::graph::item_arena::with_item_mut(st_box, |item| {
                                super::super::model::set_type_action_item::set_type_set_value(
                                    item, value,
                                );
                            });
                        }
                        replacement = Some(st_box);
                    }
                }
                if replacement.is_some() {
                    vars.remove(&var_name);
                }
                replacement
            };
            if let Some(replacement) = replacement {
                commands[index] = replacement;
            }
            break;
        }
    }
    if let Some(enumerate) = enumerate {
        commands.push(enumerate);
    }
}

/// Enumerate preservation over IR statements (legacy
/// `EnumerateActionItem` converts to an `§§enumerate`
/// call expression).
fn is_enumerate_stmt(stmt: &Stmt) -> bool {
    matches!(stmt, Stmt::Expr(expr) if matches!(&expr.kind, ExprKind::Call { callee, .. } if matches!(&callee.kind, ExprKind::GetVariable { name, .. } if matches!(&name.kind, ExprKind::Lit(Lit::Str(text)) if text.as_ref() == "§§enumerate"))))
}

/// Step-7 flip of `make_all_commands_impl` onto IR
/// statements. The temporary-register mark converts
/// to `Stmt::Empty` (its register id is not retained),
/// so promotion replaces the first empty statement —
/// approximation noted in the design doc.
pub(super) fn make_all_commands_stmt_impl(
    state: &ActionGraph,
    graph: &Graph,
    cx: &mut PrintCx<'_>,
    commands: &mut Vec<Stmt>,
    stack: &mut TranslateStack,
) {
    let enumerate = if commands.last().is_some_and(is_enumerate_stmt) {
        commands.pop()
    } else {
        None
    };
    graph.base_make_all_commands_stmt(cx, commands, stack);
    let var_names: Vec<String> = state
        .source
        .variables
        .borrow()
        .keys()
        .filter(|name| name.starts_with("__register"))
        .cloned()
        .collect();
    for var_name in var_names {
        let reg_id = {
            let vars = state.source.variables.borrow();
            vars.get(&var_name).and_then(|value| {
                let value_rc = crate::graph::unit_arena::must_rc(*value);
                let temp = value_rc.as_any().downcast_ref::<TemporaryRegister>()?;
                if temp.used {
                    return None;
                }
                let st = temp.value();
                if super::super::model::set_type_action_item::set_type_get_value(&**st).is_some() {
                    Some(temp.get_reg_id())
                } else {
                    None
                }
            })
        };
        let Some(reg_id) = reg_id else {
            continue;
        };
        for (index, command) in commands.iter_mut().enumerate() {
            if !matches!(command, Stmt::Empty) {
                continue;
            }
            // Un-temporary the store inside the variables
            // entry, then move its set item into commands.
            let replacement = {
                let mut vars = state.source.variables.borrow_mut();
                let mut replacement: Option<crate::graph::item_arena::ItemId> = None;
                if let Some(entry_id) = vars.get(&var_name).copied() {
                    let st_box = crate::graph::item_arena::with_item_mut(entry_id, |item| {
                        item.as_any_mut()
                            .downcast_mut::<TemporaryRegister>()
                            .and_then(
                            super::super::model::temporary_register::TemporaryRegister::value_mut,
                        )
                    })
                    .flatten();
                    if let Some(st_box) = st_box {
                        if let Some(value) =
                            super::super::model::set_type_action_item::set_type_get_value(
                                &**crate::graph::unit_arena::must_rc(st_box),
                            )
                            && store_matches_register(value, reg_id)
                        {
                            crate::graph::item_arena::with_item_mut(st_box, |item| {
                                super::super::model::set_type_action_item::set_type_set_value(
                                    item, value,
                                );
                            });
                        }
                        replacement = Some(st_box);
                    }
                }
                if replacement.is_some() {
                    vars.remove(&var_name);
                }
                replacement
            };
            if let Some(replacement) = replacement {
                let ld = cx.ir_ld();
                let replacement_id = replacement;
                let stmts = stack.convert_queue_ir(&[replacement_id], &ld, Dialect::As2);
                if let Some(first) = stmts.into_iter().next() {
                    commands[index] = first;
                }
            }
            break;
        }
    }
    if let Some(enumerate) = enumerate {
        commands.push(enumerate);
    }
}
