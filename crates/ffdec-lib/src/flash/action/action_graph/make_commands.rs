// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ActionGraph.makeAllCommands` (split from
//! `hooks` for the layout gate): enumerate-item
//! preservation plus unused temporary-register
//! promotion.

use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::translate_stack::TranslateStack;

use super::super::model::enumerate_action_item::EnumerateActionItem;
use super::super::model::store_register_action_item::StoreRegisterActionItem;
use super::super::model::temporary_register::TemporaryRegister;
use super::super::model::temporary_register_mark::TemporaryRegisterMark;
use super::ActionGraph;

pub(super) fn make_all_commands_impl(
    state: &ActionGraph,
    graph: &Graph,
    commands: &mut Vec<Box<dyn GraphTargetItem>>,
    stack: &mut TranslateStack,
) {
    let enumerate = if commands.last().is_some_and(|last| {
        last.as_any()
            .downcast_ref::<EnumerateActionItem>()
            .is_some()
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
                let temp = value.as_any().downcast_ref::<TemporaryRegister>()?;
                if temp.used {
                    return None;
                }
                let st = temp.value();
                if super::super::model::set_type_action_item::set_type_get_value(st).is_some() {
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
            let Some(mark) = command.as_any().downcast_ref::<TemporaryRegisterMark>() else {
                continue;
            };
            if mark.temp_reg.get_reg_id() != reg_id {
                continue;
            }
            // Un-temporary the store inside the variables
            // entry, then move its set item into commands.
            let replacement = {
                let mut vars = state.source.variables.borrow_mut();
                let entry = vars.get_mut(&var_name);
                let mut replacement: Option<Box<dyn GraphTargetItem>> = None;
                if let Some(temp) =
                    entry.and_then(|value| value.as_any_mut().downcast_mut::<TemporaryRegister>())
                    && let Some(st_box) = temp.value_mut()
                {
                    if let Some(mut value) =
                        super::super::model::set_type_action_item::set_type_get_value(
                            st_box.as_ref(),
                        )
                        && let Some(store) =
                            value.as_any_mut().downcast_mut::<StoreRegisterActionItem>()
                        && store.register.number == reg_id
                    {
                        store.temporary = false;
                        super::super::model::set_type_action_item::set_type_set_value(
                            st_box.as_mut(),
                            value,
                        );
                    }
                    replacement = Some(st_box.clone_box());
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
