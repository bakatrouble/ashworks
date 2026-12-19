// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of the `Action` statics
//! `cleanActionsForDecompilation` (Java
//! `Action.java:1126`), `preserveImmutablePushValues`
//! (1176), `crippleActionsClassHeader` (1191, dead
//! upstream) and the `actionsToTree` entry (1107)
//! that sequences cleaning before graph
//! translation.
//!
//! Documented deviations: the Configuration flag is
//! the shipped default stand-in constant below (no
//! Configuration port); the deep copy is `clone_box`
//! per action instead of Java serialization; the
//! catch-all `Throwable` fallback is dropped (the
//! ported cleaners decline by returning `false`);
//! immutable-push preservation is value-cloning (the
//! port's `PushValue` is an owned enum, so Java's
//! singleton-identity concern does not arise).

use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::action::action::Action;
use crate::flash::action::action_graph::translate::{
    ActionSecondPassFailure, TranslateViaGraphParams, translate_via_graph,
};
use crate::flash::action::action_graph_source::SharedActionItems;
use crate::flash::action::action_list::ActionList;
use crate::flash::action::action_second_pass::ActionSecondPassContext;
use crate::flash::action::swf4::push::{ActionPush, PushValue};
use crate::flash::action::swf5::ActionDelete;
use crate::flash::action::swf5::field::ActionDefineFunction;
use crate::graph::graph_target_item::GraphTargetItem;

use super::{ActionDebugResolveCleaner, ActionDefineFunctionPushRegistersCleaner};

/// Shipped default of
/// `Configuration.deobfuscateAs12RemoveGlobalDebugResolve`
/// (`@ConfigurationDefaultBoolean(true)`,
/// `Configuration.java:1334`); stand-in until a
/// Configuration port lands.
pub const DEOBFUSCATE_AS12_REMOVE_GLOBAL_DEBUG_RESOLVE: bool = true;

/// Cleans actions for decompilation (Java
/// `cleanActionsForDecompilation`): when the list
/// contains a `DefineFunction` or (flag permitting)
/// a `Delete`, works on a deep copy so the cached
/// actions stay intact; otherwise returns the
/// input unchanged.
#[must_use]
pub fn clean_actions_for_decompilation(
    actions: Vec<Box<dyn Action>>,
    version: i32,
    _path: &str,
    charset: &str,
) -> Vec<Box<dyn Action>> {
    let mut has_define_function = false;
    let mut has_debug_resolve = false;
    for action in &actions {
        if action
            .as_any()
            .downcast_ref::<ActionDefineFunction>()
            .is_some()
        {
            has_define_function = true;
        }
        if DEOBFUSCATE_AS12_REMOVE_GLOBAL_DEBUG_RESOLVE
            && action.as_any().downcast_ref::<ActionDelete>().is_some()
        {
            has_debug_resolve = true;
        }
    }
    if !has_define_function && !has_debug_resolve {
        return actions;
    }
    // The cleaner changes instruction fields as well
    // as the list; keep the cached actions intact
    // (Java comment). Port: clone every action box.
    let mut copy = ActionList::new(charset, version);
    copy.actions = actions.iter().map(|action| action.clone_box()).collect();

    let original_pushes: Vec<Option<ActionPush>> = actions
        .iter()
        .map(|action| action.as_any().downcast_ref::<ActionPush>().cloned())
        .collect();
    for (index, action) in copy.actions.iter_mut().enumerate() {
        if let Some(original) = original_pushes.get(index).and_then(Option::as_ref)
            && let Some(cloned) = action.as_any_mut().downcast_mut::<ActionPush>()
        {
            preserve_immutable_push_values(&original.values, &mut cloned.values);
            if let (Some(original_replacement), Some(cloned_replacement)) =
                (&original.replacement, &mut cloned.replacement)
            {
                preserve_immutable_push_values(original_replacement, cloned_replacement);
            }
        }
        if action.get_virtual_address() == -1 {
            action.set_virtual_address(action.get_address());
        }
    }

    if has_define_function {
        ActionDefineFunctionPushRegistersCleaner.action_list_parsed(&mut copy);
    }
    if has_debug_resolve {
        ActionDebugResolveCleaner.clean(&mut copy);
    }
    copy.actions
}

/// Java `preserveImmutablePushValues`: restores
/// string/number/boolean/null/undefined values
/// (serialization loses the singletons; port
/// values are owned, so this is a value copy).
fn preserve_immutable_push_values(original: &[PushValue], copy: &mut [PushValue]) {
    for (original_value, copy_value) in original.iter().zip(copy.iter_mut()) {
        if matches!(
            original_value,
            PushValue::Str(_)
                | PushValue::Float(_)
                | PushValue::Int(_)
                | PushValue::Double(_)
                | PushValue::Bool(_)
                | PushValue::Null
                | PushValue::Undefined
        ) {
            *copy_value = original_value.clone();
        }
    }
}

/// Java `crippleActionsClassHeader`: the body is
/// commented out upstream ("This does not work
/// well, better comment it out"); returns the
/// actions unchanged. `ActionClassHeaderCrippler`
/// is ported but not invoked, exactly as upstream.
fn cripple_actions_class_header(actions: Vec<Box<dyn Action>>) -> Vec<Box<dyn Action>> {
    actions
}

/// Translates an action list to a tree (Java
/// `actionsToTree`): cleans the actions first,
/// then runs graph translation (collect + render
/// passes under a fresh second-pass context when
/// none is current, restoring variables/functions
/// between passes).
#[expect(
    clippy::result_large_err,
    reason = "Java SecondPassException carries the full payload by value"
)]
pub fn actions_to_tree(
    params: &TranslateViaGraphParams,
) -> Result<crate::flash::action::action_graph::translate::TranslateResult, ActionSecondPassFailure>
{
    let cleaned = {
        let code = params.code.borrow();
        cripple_actions_class_header(clean_actions_for_decompilation(
            code.iter().map(|action| action.clone_box()).collect(),
            params.version,
            &params.path,
            &params.charset,
        ))
    };
    let mut cleaned_params = params.clone();
    let cleaned_cell: crate::flash::action::action_graph_source::SharedActions =
        Rc::new(RefCell::new(cleaned));
    if let Some(complete) = &params.complete_code
        && Rc::ptr_eq(complete, &params.code)
    {
        let complete_cleaned = cleaned_cell
            .borrow()
            .iter()
            .map(|action| action.clone_box())
            .collect();
        cleaned_params.complete_code = Some(Rc::new(RefCell::new(complete_cleaned))
            as crate::flash::action::action_graph_source::SharedActions);
    }
    cleaned_params.code = cleaned_cell;
    // Java passes `crippleActionsClassHeader(actions)`
    // to the collect translation; that body is dead
    // upstream (identity), so one params value serves
    // both passes.

    if ActionSecondPassContext::current().is_some() {
        return translate_via_graph(&cleaned_params);
    }
    let context = ActionSecondPassContext::open();
    let variables_backup = snapshot_items(&cleaned_params.variables);
    let functions_backup = snapshot_items(&cleaned_params.functions);
    let _collect = translate_via_graph(&cleaned_params);
    restore_items(&cleaned_params.variables, variables_backup);
    restore_items(&cleaned_params.functions, functions_backup);
    context.start_rendering();
    let ret = translate_via_graph(&cleaned_params);
    ActionSecondPassContext::close();
    ret
}

fn snapshot_items(cell: &SharedActionItems) -> Vec<(String, Box<dyn GraphTargetItem>)> {
    cell.borrow()
        .iter()
        .map(|(key, value)| (key.clone(), value.clone_box()))
        .collect()
}

fn restore_items(cell: &SharedActionItems, backup: Vec<(String, Box<dyn GraphTargetItem>)>) {
    let mut guard = cell.borrow_mut();
    guard.clear();
    for (key, value) in backup {
        guard.insert(key, value);
    }
}
