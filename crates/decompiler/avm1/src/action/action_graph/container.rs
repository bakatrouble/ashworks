// SPDX-License-Identifier: LGPL-3.0-or-later
//! Container handling for `actionsPartToTree`
//! (split from `parts_to_tree` for the layout
//! gate): nested `translateViaGraph` calls and
//! `translateContainer` dispatch.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ffdec_graph::base_local_data::BaseLocalData;
use ffdec_graph::graph_source_item_container::TranslateContainerInputs;
use ffdec_graph::translate_stack::TranslateStack;

use super::super::action::Action;
use super::super::action_graph_source::{ActionGraphSource, SharedActionItems, SharedActions};
use super::super::action_list::{adr2ip, ip2adr};
use super::super::swf5::field::ActionDefineFunction;
use super::super::swf5::field_with::ActionWith;
use super::super::swf7::field::ActionDefineFunction2;
use super::super::swf7::try_action::ActionTry;
use super::ActionGraph;
use super::translate::{TranslateViaGraphParams, translate_via_graph};
use crate::action::action_graph_source::SharedRegNames;
use ffdec_graph::item_arena::ItemId;
use ffdec_graph::item_arena::SourceId;
use ffdec_graph::unit_arena::must_source_rc;

type ItemList = Vec<ItemId>;

pub(super) enum ContainerOutcome {
    Continue(i32),
    Finished,
}

/// Read-only inputs of [`handle_container`].
pub(super) struct HandleContainerInputs<'a> {
    pub state: &'a ActionGraph,
    pub action_rc: SourceId,
    pub header: i64,
    pub sizes: &'a [i64],
    pub inner_cell: &'a Rc<RefCell<dyn BaseLocalData>>,
    pub static_operation: i32,
    pub path: &'a str,
    pub ip: i32,
    pub end: i32,
}

/// Mutable outputs of [`handle_container`].
pub(super) struct HandleContainerOutputs<'a> {
    pub output: &'a mut ItemList,
}

/// Segment-translation phase of [`handle_container`]:
/// translates each container segment and accumulates
/// the per-segment statement lists.
fn collect_container_outs(
    inputs: &HandleContainerInputs<'_>,
    mut end_addr: i64,
    any: &dyn std::any::Any,
    is_define_function: bool,
    is_with_or_try: bool,
    cnt_name: Option<&String>,
) -> (Vec<Vec<ffdec_graph::ir::Stmt>>, i64) {
    let state = inputs.state;
    let source = &state.source;
    let inner_cell = inputs.inner_cell;
    let path = inputs.path;
    let static_operation = inputs.static_operation;
    let mut outs: Vec<Vec<ffdec_graph::ir::Stmt>> = Vec::new();
    for size in inputs.sizes {
        if *size == 0 {
            outs.push(Vec::new());
            continue;
        }
        let complete = source.get_complete_actions();
        let range_start = adr2ip(&complete.borrow(), end_addr);
        let range_end = adr2ip(&complete.borrow(), end_addr + size);
        let out: Vec<ffdec_graph::ir::Stmt> = if range_start < 0 || range_end < range_start {
            error_comment_item(&format!(
                "Invalid action container range {end_addr}-{}",
                end_addr + size
            ))
        } else {
            // Segment-range slice instead of the prefix clone
            // (Java subList view): cloning [0..range_end] per
            // container retained O(segments x actions) action
            // clones on large bodies (gdb-sampled drop/clone
            // storm in `handle_container`). The nested
            // translate starts at the segment base (0);
            // addresses stay absolute on the clones and the
            // full complete list stays Rc-shared alongside.
            let range_start_usize = usize::try_from(range_start).unwrap_or(complete.borrow().len());
            let range_end_usize = usize::try_from(range_end).unwrap_or(complete.borrow().len());
            let container_actions: SharedActions = Rc::new(RefCell::new(
                complete.borrow()[range_start_usize..range_end_usize]
                    .iter()
                    .map(|item| item.clone_action())
                    .collect(),
            ));
            let variables2 = prepare_variables(is_define_function, &source.variables);
            let reg_names = container_reg_names(any, source, is_with_or_try);
            let register_usage = if is_with_or_try {
                state.get_register_usage()
            } else {
                None
            };
            let mut full_path = path.to_string();
            if let Some(name) = cnt_name {
                full_path.push('/');
                full_path.push_str(name);
            }
            let make_params =
                |second_pass_data, variables_cell: SharedActionItems| TranslateViaGraphParams {
                    used_deobfuscations: inner_cell.borrow().used_deobfuscations().clone(),
                    needs_uninitialized_class_fields_detection: state
                        .needs_uninitialized_class_fields_detection,
                    uninitialized_class_traits: state.get_uninitialized_class_traits(),
                    second_pass_data,
                    inside_do_init_action: source.inside_do_init_action,
                    inside_function: true,
                    register_names: reg_names.clone(),
                    variables: variables_cell,
                    functions: source.functions.clone(),
                    code: container_actions.clone(),
                    version: source.version,
                    static_operation,
                    path: full_path.clone(),
                    charset: source.get_charset().to_string(),
                    start_ip: 0,
                    register_usage: register_usage.clone(),
                    complete_code: Some(complete.clone()),
                };
            match translate_via_graph(&make_params(None, variables2.clone())) {
                Ok((ret, _captured)) => ret,
                Err(failure) => {
                    let retried_variables =
                        prepare_variables(is_define_function, &source.variables);
                    translate_via_graph(&make_params(Some(failure.data), retried_variables))
                        .ok()
                        .map_or_else(Vec::new, |(ret, _captured)| ret)
                }
            }
        };
        outs.push(out);
        end_addr += size;
    }
    (outs, end_addr)
}

pub(super) fn handle_container(
    stack: &mut TranslateStack,
    inputs: &HandleContainerInputs<'_>,
    outputs: &mut HandleContainerOutputs<'_>,
) -> ContainerOutcome {
    let source = &inputs.state.source;
    let end_addr = inputs.action_rc.get_address() + inputs.header;
    let action_handle = must_source_rc(inputs.action_rc);
    let any = action_handle.source_as_any();
    let is_define_function = any.downcast_ref::<ActionDefineFunction>().is_some()
        || any.downcast_ref::<ActionDefineFunction2>().is_some();
    let is_with_or_try =
        any.downcast_ref::<ActionWith>().is_some() || any.downcast_ref::<ActionTry>().is_some();
    let cnt_name = container_name(any);
    let (outs, end_addr) = collect_container_outs(
        inputs,
        end_addr,
        any,
        is_define_function,
        is_with_or_try,
        cnt_name.as_ref(),
    );
    let action_rc = inputs.action_rc;
    let inner_cell = inputs.inner_cell;
    let ip = inputs.ip;
    let end = inputs.end;
    let output = &mut *outputs.output;

    let line_start = inner_cell.borrow().line_start_instruction();
    if let Some(action) = find_action_box(action_rc) {
        action.action_translate_container(TranslateContainerInputs {
            contents: outs,
            line_start_item: line_start,
            stack,
            output,
            reg_names: &source.register_names,
            variables: &source.variables,
            functions: &source.functions,
        });
    }
    if ip == end && is_define_function {
        return ContainerOutcome::Finished;
    }
    let actions_len_addr = {
        let borrowed = source.get_actions();
        let guard = borrowed.borrow();
        ip2adr(&guard, i32::try_from(guard.len()).unwrap_or(i32::MAX))
    };
    if end_addr >= actions_len_addr {
        return ContainerOutcome::Finished;
    }
    ContainerOutcome::Continue(adr2ip(&source.actions.borrow(), end_addr))
}

fn container_name(any: &dyn std::any::Any) -> Option<String> {
    if let Some(df) = any.downcast_ref::<ActionDefineFunction>() {
        return Some(df.function_name.clone());
    }
    if let Some(df2) = any.downcast_ref::<ActionDefineFunction2>() {
        return Some(df2.function_name.clone());
    }
    None
}

fn container_reg_names(
    any: &dyn std::any::Any,
    source: &ActionGraphSource,
    merge_with_try: bool,
) -> SharedRegNames {
    let mut map: HashMap<i32, String> = HashMap::new();
    if let Some(df2) = any.downcast_ref::<ActionDefineFunction2>() {
        map = df2.get_reg_names();
    }
    if merge_with_try {
        for (key, value) in source.register_names.borrow().iter() {
            map.entry(*key).or_insert_with(|| value.clone());
        }
    }
    Rc::new(RefCell::new(map))
}

/// Java `prepareVariables`: copy of the variables
/// map with register entries dropped for functions.
fn prepare_variables(is_define_function: bool, variables: &SharedActionItems) -> SharedActionItems {
    let mut copy = clone_items_map(&variables.borrow());
    if is_define_function {
        for reg in 0..256 {
            copy.remove(&format!("__register{reg}"));
        }
    }
    Rc::new(RefCell::new(copy))
}

/// Java `GraphSource.cloneVariablesMap`: copy of the variables map,
/// cloning each boxed item (`GraphTargetItem.clone()`).
fn clone_items_map(variables: &HashMap<String, ItemId>) -> HashMap<String, ItemId> {
    variables
        .iter()
        .map(|(key, value)| (key.clone(), *value))
        .collect()
}

fn find_action_box(action_rc: SourceId) -> Option<Box<dyn Action>> {
    let action_handle = must_source_rc(action_rc);
    let any = action_handle.source_as_any();
    if let Some(df) = any.downcast_ref::<ActionDefineFunction>() {
        return Some(Box::new(df.clone()));
    }
    if let Some(df2) = any.downcast_ref::<ActionDefineFunction2>() {
        return Some(Box::new(df2.clone()));
    }
    if let Some(w) = any.downcast_ref::<ActionWith>() {
        return Some(Box::new(w.clone()));
    }
    if let Some(t) = any.downcast_ref::<ActionTry>() {
        return Some(Box::new(t.clone()));
    }
    None
}

fn error_comment_item(detail: &str) -> Vec<ffdec_graph::ir::Stmt> {
    // Mirrors the legacy CommentItem rendering
    // (`/* ` + present lines joined by newlines + ` */`).
    vec![ffdec_graph::ir::Stmt::Comment(Rc::from(
        format!(
            "/* \n * Decompilation error\n * The script is possibly obfuscated.\n * {detail}\n */"
        )
        .as_str(),
    ))]
}
