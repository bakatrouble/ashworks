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

use crate::flash::action::action_graph::container::{
    HandleContainerInputs, HandleContainerOutputs,
};
use crate::flash::action::action_graph::wait_actions::install_wait_hooks;
use crate::flash::action::action_local_data::NewWithAllInputs;
use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::GraphContext;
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
use crate::graph::hooks::hooks_dispatch::check_ip;
use crate::graph::hooks::loop_hooks::make_all_commands;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;
use crate::graph::unit_arena::must_source_rc;

type ItemList = Vec<ItemId>;

/// Read-only inputs of [`actions_part_to_tree`].
pub struct ActionsPartToTreeInputs<'a> {
    pub state: &'a ActionGraph,
    pub graph: &'a GraphContext,
    pub local_data: &'a Rc<RefCell<dyn BaseLocalData>>,
    pub actions: &'a SharedActions,
    pub start: i32,
    pub end: i32,
    pub static_operation: i32,
    pub path: &'a str,
}

/// Mutable outputs of [`actions_part_to_tree`].
pub struct ActionsPartToTreeOutputs<'a> {
    pub output: &'a mut ItemList,
}

/// Builds the inner action local data cell for one part.
fn make_inner_cell(
    state: &ActionGraph,
    local_data: &Rc<RefCell<dyn BaseLocalData>>,
    stack: &TranslateStack,
) -> Rc<RefCell<dyn BaseLocalData>> {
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
    let mut inner = ActionLocalData::new_with_all(
        Vec::new(),
        &NewWithAllInputs {
            second_pass_data: spd_base,
            inside_do_init_action: state.source.inside_do_init_action,
            reg_names: state.source.register_names.clone(),
            variables: state.source.variables.clone(),
            functions: state.source.functions.clone(),
            uninitialized_class_traits: state.get_uninitialized_class_traits(),
            used_deobfuscations,
            switch_cases: Vec::new(),
        },
    );
    install_wait_hooks(&mut inner);
    inner.action_second_pass_data = spd_action;
    if let Some(stack_data) = &stack.local_data {
        let max_temp = stack_data.borrow().max_temp_index().get_val();
        inner.max_temp_index().set_val(max_temp);
    }
    inner.set_line_start_instruction(outer_line_start);
    Rc::new(RefCell::new(inner))
}

/// Whether the action sets the target.
fn is_set_target_action(action_rc: SourceId) -> bool {
    must_source_rc(action_rc)
        .source_as_any()
        .downcast_ref::<SetTargetActionItem>()
        .is_some()
        || must_source_rc(action_rc)
            .source_as_any()
            .downcast_ref::<SetTarget2ActionItem>()
            .is_some()
}

/// Shared state of the part-to-tree walk.
struct ActionTreeWalkState<'a> {
    state: &'a ActionGraph,
    graph: &'a GraphContext,
    output: &'a mut ItemList,
    stack: &'a mut TranslateStack,
    inner_cell: Rc<RefCell<dyn BaseLocalData>>,
    source_actions: SharedActions,
    static_operation: i32,
    path: &'a str,
}

impl ActionTreeWalkState<'_> {
    /// Source id of the action at `ip`.
    fn action_at(&self, ip: i32) -> Option<SourceId> {
        let borrowed = self.source_actions.borrow();
        let index = usize::try_from(ip).unwrap_or(usize::MAX);
        borrowed.get(index).map(|action| action.clone_rc())
    }

    /// Emits an external label item for the action.
    fn emit_external_label(&mut self, action_rc: SourceId) {
        if let Some(context) = ActionSecondPassContext::current()
            && let Some(label) = context.get_external_label(action_rc)
        {
            make_all_commands(self.graph, self.output, self.stack);
            let line_start = self.inner_cell.borrow().line_start_instruction();
            self.output.push(alloc_current(Box::new(LabelItem::new(
                Some(ActionGraphTargetDialect::instance()),
                Some(action_rc),
                line_start,
                label,
            ))));
        }
    }

    /// Whether every stack item is a function.
    fn stack_all_functions(&mut self) -> bool {
        (0..self.stack.size()).all(|index| {
            self.stack
                .get_rc(index)
                .is_some_and(|item| item.as_item::<FunctionActionItem>().is_some())
        })
    }

    /// Translates the action at `ip`.
    fn translate_at(&mut self, ip: i32) {
        let action_box = {
            let borrowed = self.source_actions.borrow();
            let index = usize::try_from(ip).unwrap_or(usize::MAX);
            borrowed.get(index).map(|action| action.clone_action())
        };
        if let Some(action_box) = action_box {
            let mut guard = self.inner_cell.borrow_mut();
            action_box.translate(
                &mut *guard,
                self.stack,
                self.output,
                self.static_operation,
                self.path,
            );
        }
    }

    /// One loop iteration; `false` breaks the walk.
    fn step(&mut self, ip: &mut i32, end: i32, skip_next: &mut bool) -> bool {
        if *skip_next {
            *ip += 1;
            *skip_next = false;
        }
        if *ip > end {
            return false;
        }
        let actions_len = i32::try_from(self.source_actions.borrow().len()).unwrap_or(i32::MAX);
        if *ip >= actions_len {
            self.output
                .push(alloc_current(Box::new(ScriptEndItem::new(Some(
                    ActionGraphTargetDialect::instance(),
                )))));
            return false;
        }
        // Java Action.java:1379:
        // `if (Configuration.simplifyExpressions.get())
        // stack.simplify();` (default false).
        if simplify_expressions() {
            self.stack.simplify();
        }
        let Some(action_rc) = self.action_at(*ip) else {
            return false;
        };
        self.emit_external_label(action_rc);
        if action_rc.is_ignored() {
            *ip += 1;
            return true;
        }
        if is_skip_next_action(must_source_rc(action_rc).source_as_any()) {
            *skip_next = true;
        }
        if self.stack_all_functions() {
            self.inner_cell
                .borrow_mut()
                .set_line_start_instruction(Some(action_rc));
        }
        if let Some((header, sizes)) = action_rc.container_window() {
            let container_result = handle_container(
                self.stack,
                &HandleContainerInputs {
                    state: self.state,
                    action_rc,
                    header,
                    sizes: &sizes,
                    inner_cell: &self.inner_cell,
                    static_operation: self.static_operation,
                    path: self.path,
                    ip: *ip,
                    end,
                },
                &mut HandleContainerOutputs {
                    output: self.output,
                },
            );
            match container_result {
                ContainerOutcome::Continue(next_ip) => {
                    *ip = next_ip;
                    return true;
                }
                ContainerOutcome::Finished => {
                    return false;
                }
            }
        }
        let checked = check_ip(self.graph, *ip);
        if checked != *ip {
            *ip = checked;
            if *ip > end {
                return false;
            }
            let Some(replaced_rc) = self.action_at(*ip) else {
                return false;
            };
            let _ = replaced_rc;
        }
        fill_action_store(&self.source_actions, *ip);
        self.translate_at(*ip);
        if is_set_target_action(action_rc) && !self.stack.is_empty() {
            self.stack.finish_block(self.output);
            if let Some(last) = self.output.pop() {
                let output = &mut *self.output;
                let stack = &mut *self.stack;
                make_all_commands(self.graph, output, stack);
                output.push(last);
            }
        }
        *ip += 1;
        true
    }
}

/// Java `Action.actionsPartToTree` (called from
/// `ActionGraphSource.translatePart`).
pub fn actions_part_to_tree(
    stack: &mut TranslateStack,
    inputs: &ActionsPartToTreeInputs<'_>,
    outputs: &mut ActionsPartToTreeOutputs<'_>,
) -> Result<(), GraphPartChangeException> {
    let state = inputs.state;
    let graph = inputs.graph;
    let local_data = inputs.local_data;
    let actions = inputs.actions;
    let start = inputs.start;
    let end = inputs.end;
    let static_operation = inputs.static_operation;
    let path = inputs.path;
    let output = &mut *outputs.output;
    let inner_cell = make_inner_cell(state, local_data, stack);
    let mut walk = ActionTreeWalkState {
        state,
        graph,
        output,
        stack,
        inner_cell,
        source_actions: actions.clone(),
        static_operation,
        path,
    };
    let mut ip = start;
    let mut skip_next = false;
    while walk.step(&mut ip, end, &mut skip_next) {}
    let final_line_start = walk.inner_cell.borrow().line_start_instruction();
    local_data
        .borrow_mut()
        .set_line_start_instruction(final_line_start);
    if ip > end + 1 {
        return Err(GraphPartChangeException::new(walk.output.clone(), ip));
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
