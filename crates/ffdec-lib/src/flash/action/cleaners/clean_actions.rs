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
//! Configuration port); `actions_to_tree` makes the one
//! protective `clone_box` copy per action off the shared
//! cache (the cleaner then mutates that owned list in
//! place — the former second deep copy and its
//! immutable-push snapshot were no-ops on owned values);
//! the catch-all `Throwable` fallback is dropped (the
//! ported cleaners decline by returning `false`).

use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::action::action::Action;
use crate::flash::action::action_graph::translate::{
    ActionSecondPassFailure, TranslateViaGraphParams, translate_via_graph,
};
use crate::flash::action::action_graph_source::SharedActionItems;
use crate::flash::action::action_list::ActionList;
use crate::flash::action::action_second_pass::ActionSecondPassContext;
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
/// a `Delete`, cleans the owned list in place (the
/// caller supplies the protective copy off the shared
/// cache); otherwise returns the input unchanged.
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
    let mut copy = ActionList::new(charset, version);
    copy.actions = actions;
    for action in &mut copy.actions {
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

/// Java `crippleActionsClassHeader`: the body is
/// commented out upstream ("This does not work
/// well, better comment it out"); returns the
/// actions unchanged. `ActionClassHeaderCrippler`
/// is ported but not invoked, exactly as upstream.
fn cripple_actions_class_header(actions: Vec<Box<dyn Action>>) -> Vec<Box<dyn Action>> {
    actions
}

/// Closes the thread-local second-pass context on
/// scope exit, including panic unwinds, so a caught
/// panic cannot leak the context into later scripts
/// translated on the same thread.
struct SecondPassGuard;

impl Drop for SecondPassGuard {
    fn drop(&mut self) {
        ActionSecondPassContext::close();
    }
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
            code.iter().map(|action| action.clone_action()).collect(),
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
            .map(|action| action.clone_action())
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
    let _second_pass_guard = SecondPassGuard;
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
        .map(|(key, value)| (key.clone(), crate::graph::item_arena::clone_id(*value)))
        .collect()
}

fn restore_items(cell: &SharedActionItems, backup: Vec<(String, Box<dyn GraphTargetItem>)>) {
    let mut guard = cell.borrow_mut();
    guard.clear();
    for (key, value) in backup {
        guard.insert(key, crate::graph::item_arena::alloc_current(value));
    }
}
