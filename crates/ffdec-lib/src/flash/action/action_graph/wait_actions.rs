// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared body translation for `ActionWaitForFrame` /
//! `ActionWaitForFrame2` (Java `translate` tail):
//! `ActionGraph.translateViaGraph` over the stored
//! skipped actions with the second-pass retry
//! (variables/functions restored from backup first).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use super::translate::{TranslateViaGraphParams, translate_via_graph};
use crate::flash::action::action::Action;
use crate::flash::action::action_graph_source::SharedActionItems;
use crate::flash::action::action_local_data::ActionLocalData;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::action_local_data::WaitTranslateHooks;
use crate::graph::ir::Stmt;
use crate::graph::item_arena::ItemId;

fn snapshot(cell: &SharedActionItems) -> HashMap<String, ItemId> {
    cell.borrow().clone()
}

fn restore(cell: &SharedActionItems, snapshot: &HashMap<String, ItemId>) {
    cell.borrow_mut().clone_from(snapshot);
}

/// Translates the stored skipped actions of a wait-for-
/// frame action (Java both `translate` bodies).
///
/// Documented deviations: the short port hook receives
/// no second-pass data / used-deobfuscations beyond the
/// local data, so they are taken from `ActionLocalData`
/// (fresh registries when the local data is not AS2);
/// a repeated second-pass failure panics with the Java
/// exception name (the short hook has no error channel);
/// register usage is not supplied to the nested graph.
pub(crate) fn translate_wait_actions(
    local_data: &dyn BaseLocalData,
    skipped: &[Box<dyn Action>],
    version: i32,
    charset: &str,
    static_operation: i32,
    path: &str,
) -> Vec<Stmt> {
    let (reg_names, variables, functions, uninitialized, used_deobfuscations, inside_do_init) =
        match local_data.as_any().downcast_ref::<ActionLocalData>() {
            Some(data) => (
                data.reg_names.clone(),
                data.variables.clone(),
                data.functions.clone(),
                data.uninitialized_class_traits.clone(),
                data.used_deobfuscations().clone(),
                data.inside_do_init_action,
            ),
            None => (
                Rc::new(RefCell::new(HashMap::new())),
                Rc::new(RefCell::new(HashMap::new())),
                Rc::new(RefCell::new(HashMap::new())),
                HashMap::new(),
                std::collections::HashSet::new(),
                false,
            ),
        };
    let variables_backup = snapshot(&variables);
    let functions_backup = snapshot(&functions);
    let params = TranslateViaGraphParams {
        used_deobfuscations,
        needs_uninitialized_class_fields_detection: false,
        uninitialized_class_traits: uninitialized,
        second_pass_data: None,
        inside_do_init_action: inside_do_init,
        inside_function: true,
        register_names: reg_names,
        variables: variables.clone(),
        functions: functions.clone(),
        code: Rc::new(RefCell::new(
            skipped.iter().map(|a| a.clone_action()).collect(),
        )),
        version,
        static_operation,
        path: path.to_string(),
        charset: charset.to_string(),
        start_ip: 0,
        register_usage: None,
        complete_code: None,
    };
    match translate_via_graph(&params) {
        Ok((body, _captured)) => body,
        Err(failure) => {
            restore(&variables, &variables_backup);
            restore(&functions, &functions_backup);
            let mut retry = params.clone();
            retry.second_pass_data = Some(failure.data);
            translate_via_graph(&retry).map_or_else(
                |_failure| panic!("SecondPassException"),
                |(body, _captured)| body,
            )
        }
    }
}

/// Flash-side wait-translation hooks (stateless).
#[derive(Debug)]
pub struct FlashWaitHooks;

impl WaitTranslateHooks for FlashWaitHooks {
    fn translate_wait_actions(
        &self,
        local_data: &dyn BaseLocalData,
        skipped: &[Box<dyn Action>],
        version: i32,
        charset: &str,
        static_operation: i32,
        path: &str,
    ) -> Vec<Stmt> {
        translate_wait_actions(
            local_data,
            skipped,
            version,
            charset,
            static_operation,
            path,
        )
    }
}

/// Installs the flash wait-translation hooks on fresh
/// AS2 local data (driver entries).
pub fn install_wait_hooks(local_data: &mut ActionLocalData) {
    local_data.wait_hooks = Some(Rc::new(FlashWaitHooks));
}
