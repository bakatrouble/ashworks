// SPDX-License-Identifier: LGPL-3.0-or-later
//! `Action.actionsPartToTree` port: translates one
//! graph part's action range into target items,
//! recursing into containers via
//! `ActionGraph.translateViaGraph` and
//! `translateContainer`.
//!
//! Documented deviations: called from
//! `ActionGraphSource.translate_part` only when the
//! graph carries `ActionGraph` hooks (otherwise the
//! previous sequential delegation stands);
//! `SkipNextAction` has no ported implementors
//! (profile-only actions), so the skip-next branch
//! never fires; `Configuration.simplifyExpressions`
//! gates the per-action `stack.simplify()` as in Java
//! (Action.java:1379; shipped default false — flip
//! landed , see `flash::configuration`); the inner local-data
//! `maxTempIndex`/`usedDeobfuscations` sharing is by
//! value clone (Java shares the cells); container
//! range failures produce the Java error comment
//! with literal English lines (no AppResources port).

use crate::flash::action::action_graph::container::HandleContainerArgs;
use crate::flash::action::action_local_data::NewWithAllArgs;
use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph_part_change_exception::GraphPartChangeException;
use crate::graph::model::label_item::LabelItem;
use crate::graph::model::script_end_item::ScriptEndItem;
use crate::graph::translate_stack::TranslateStack;

use super::super::action::Action;
use super::super::action_graph_source::SharedActions;
use super::super::action_graph_target_dialect::ActionGraphTargetDialect;
use super::super::action_local_data::ActionLocalData;
use super::super::action_second_pass::ActionSecondPassContext;
use super::super::model::function_action_item::FunctionActionItem;
use super::super::model::string_items::SetTargetActionItem;
use super::super::model::unload_items::SetTarget2ActionItem;
use super::super::reader::fix::store_size;
use super::super::special::ActionStore;
use super::ActionGraph;
use super::container::{ContainerOutcome, handle_container};
use crate::flash::action::action_second_pass::ActionSecondPassData;
use crate::flash::action::skip_next_action::is_skip_next_action;
use crate::flash::action::swf3::ActionWaitForFrame;
use crate::flash::configuration::simplify_expressions;
use crate::graph::graph::hooks::make_all_commands;
use crate::graph::graph::hooks_dispatch::check_ip;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;
use crate::graph::unit_arena::must_source_rc;

type ItemList = Vec<ItemId>;

/// Arguments for [`actions_part_to_tree`].
pub struct ActionsPartToTreeArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7> {
    pub state: &'a1 ActionGraph,
    pub graph: &'a2 GraphContext,
    pub output: &'a3 mut ItemList,
    pub local_data: &'a4 Rc<RefCell<dyn BaseLocalData>>,
    pub stack: &'a5 mut TranslateStack,
    pub actions: &'a6 SharedActions,
    pub start: i32,
    pub end: i32,
    pub static_operation: i32,
    pub path: &'a7 str,
}

/// Java `Action.actionsPartToTree` (called from
/// `ActionGraphSource.translatePart`).
#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
pub fn actions_part_to_tree(
    args: ActionsPartToTreeArgs<'_, '_, '_, '_, '_, '_, '_>,
) -> Result<(), GraphPartChangeException> {
    let ActionsPartToTreeArgs {
        state,
        graph,
        output,
        local_data,
        stack,
        actions,
        start,
        end,
        static_operation,
        path,
    } = args;
    let source_actions = actions.clone();
    let (spd_base, spd_action, used_deobfuscations, outer_line_start) = {
        let borrowed = local_data.borrow();
        let action_data = borrowed.as_any().downcast_ref::<ActionLocalData>();
        (
            borrowed.second_pass_data().cloned(),
            action_data.and_then(|data| {
                data.action_second_pass_data
                    .as_ref()
                    .map(ActionSecondPassData::clone_payload)
            }),
            borrowed.used_deobfuscations().clone(),
            borrowed.line_start_instruction(),
        )
    };
    let mut inner = ActionLocalData::new_with_all(NewWithAllArgs {
        second_pass_data: spd_base,
        inside_do_init_action: state.source.inside_do_init_action,
        reg_names: state.source.register_names.clone(),
        variables: state.source.variables.clone(),
        functions: state.source.functions.clone(),
        uninitialized_class_traits: state.get_uninitialized_class_traits(),
        used_deobfuscations,
        switch_cases: Vec::new(),
        switch_breaks: Vec::new(),
    });
    inner.action_second_pass_data = spd_action;
    if let Some(stack_data) = &stack.local_data {
        let max_temp = stack_data.borrow().max_temp_index().get_val();
        inner.max_temp_index().set_val(max_temp);
    }
    inner.set_line_start_instruction(outer_line_start);
    let inner_cell: Rc<RefCell<dyn BaseLocalData>> = Rc::new(RefCell::new(inner));

    let mut ip = start;
    let mut skip_next = false;
    while ip <= end {
        if skip_next {
            ip += 1;
            skip_next = false;
        }
        if ip > end {
            break;
        }
        let actions_len = i32::try_from(source_actions.borrow().len()).unwrap_or(i32::MAX);
        if ip >= actions_len {
            output.push(alloc_current(Box::new(ScriptEndItem::new(Some(
                ActionGraphTargetDialect::instance(),
            )))));
            break;
        }
        // Java Action.java:1379:
        // `if (Configuration.simplifyExpressions.get())
        // stack.simplify();` (default false).
        if simplify_expressions() {
            stack.simplify();
        }
        let action_rc: SourceId = {
            let borrowed = source_actions.borrow();
            let index = usize::try_from(ip).unwrap_or(usize::MAX);
            match borrowed.get(index) {
                Some(action) => action.clone_rc(),
                None => break,
            }
        };
        if let Some(context) = ActionSecondPassContext::current()
            && let Some(label) = context.get_external_label(action_rc)
        {
            make_all_commands(graph, output, stack);
            let line_start = inner_cell.borrow().line_start_instruction();
            output.push(alloc_current(Box::new(LabelItem::new(
                Some(ActionGraphTargetDialect::instance()),
                Some(action_rc),
                line_start,
                label,
            ))));
        }
        if action_rc.is_ignored() {
            ip += 1;
            continue;
        }
        if is_skip_next_action(must_source_rc(action_rc).source_as_any()) {
            skip_next = true;
        }
        let stack_all_functions = (0..stack.size()).all(|index| {
            stack
                .get_rc(index)
                .is_some_and(|item| item.as_any().downcast_ref::<FunctionActionItem>().is_some())
        });
        if stack_all_functions {
            inner_cell
                .borrow_mut()
                .set_line_start_instruction(Some(action_rc));
        }
        if let Some((header, sizes)) = action_rc.container_window() {
            let container_result = handle_container(HandleContainerArgs {
                state,
                action_rc,
                header,
                sizes: &sizes,
                output,
                stack,
                inner_cell: &inner_cell,
                static_operation,
                path,
                ip,
                end,
            });
            match container_result {
                ContainerOutcome::Continue(next_ip) => {
                    ip = next_ip;
                    continue;
                }
                ContainerOutcome::Finished => {
                    break;
                }
            }
        }
        let checked = check_ip(graph, ip);
        if checked != ip {
            ip = checked;
            if ip > end {
                break;
            }
            let replaced_rc: SourceId = {
                let borrowed = source_actions.borrow();
                let index = usize::try_from(ip).unwrap_or(usize::MAX);
                match borrowed.get(index) {
                    Some(action) => action.clone_rc(),
                    None => break,
                }
            };
            let _ = replaced_rc;
        }
        fill_action_store(&source_actions, ip);
        {
            let action_box = {
                let borrowed = source_actions.borrow();
                let index = usize::try_from(ip).unwrap_or(usize::MAX);
                borrowed.get(index).map(|action| action.clone_action())
            };
            if let Some(action_box) = action_box {
                let mut guard = inner_cell.borrow_mut();
                action_box.translate(&mut *guard, stack, output, static_operation, path);
            }
        }
        let is_set_target = must_source_rc(action_rc)
            .source_as_any()
            .downcast_ref::<SetTargetActionItem>()
            .is_some()
            || must_source_rc(action_rc)
                .source_as_any()
                .downcast_ref::<SetTarget2ActionItem>()
                .is_some();
        if is_set_target && !stack.is_empty() {
            stack.finish_block(output);
            if let Some(last) = output.pop() {
                make_all_commands(graph, output, stack);
                output.push(last);
            }
        }
        ip += 1;
    }
    let final_line_start = inner_cell.borrow().line_start_instruction();
    local_data
        .borrow_mut()
        .set_line_start_instruction(final_line_start);
    if ip > end + 1 {
        return Err(GraphPartChangeException::new(output.clone(), ip));
    }
    Ok(())
}

fn fill_action_store(actions: &SharedActions, ip: i32) {
    let index = usize::try_from(ip).unwrap_or(usize::MAX);
    let store_size = {
        let borrowed = actions.borrow();
        borrowed
            .get(index)
            .and_then(|action| store_size(action.as_ref()))
    };
    let Some(store_size) = store_size else {
        return;
    };
    let count = usize::try_from(store_size).unwrap_or(0);
    let slice: Vec<Box<dyn Action>> = {
        let borrowed = actions.borrow();
        borrowed
            .iter()
            .skip(index + 1)
            .take(count)
            .map(|item| item.clone_action())
            .collect()
    };
    let mut borrowed = actions.borrow_mut();
    let Some(action) = borrowed.get_mut(index) else {
        return;
    };
    let any = action.as_any_mut();
    if let Some(wait) = any.downcast_mut::<ActionWaitForFrame>() {
        wait.set_store(slice);
    } else if let Some(wait2) = any.downcast_mut::<super::super::swf4::wait::ActionWaitForFrame2>()
    {
        wait2.set_store(slice);
    }
}
