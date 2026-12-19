// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ActionGraph.translateViaGraph` entry points and
//! the `translate` override (Java
//! `ActionGraph.translateViaGraph` overloads +
//! `translate`).
//!
//! Documented deviations: parameters are bundled in
//! [`TranslateViaGraphParams`] (Java overload arity);
//! the second-pass failure carries the AS payload in
//! [`ActionSecondPassFailure`] (Java throws
//! `SecondPassException` whose data is an
//! `ActionSecondPassData`); `ActionScript2ClassDetector`
//! is deferred (see the module doc).

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph_target_item::GraphTargetItem;

use super::super::action_graph_source::{SharedActionItems, SharedActions, SharedRegNames};
use super::super::action_local_data::{ActionLocalData, UninitializedClassTraits};
use super::super::action_register_usage::ActionRegisterUsage;
use super::super::action_second_pass::{ActionSecondPassContext, ActionSecondPassData};
use super::ActionGraph;
use super::registers_up::make_define_registers_up;

/// Second-pass failure (Java `SecondPassException`
/// with an `ActionSecondPassData` payload).
pub struct ActionSecondPassFailure {
    /// AS second-pass payload.
    pub data: ActionSecondPassData,
    /// First-pass result items.
    pub first_pass_result: Vec<Box<dyn GraphTargetItem>>,
}

/// Bundled `translateViaGraph` parameters (Java
/// overload chain; ports merge the three overloads:
/// `complete_code` defaults to `code`, `register_usage`
/// to `None`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "Java overload bundle; skip_final_process is the FLEX-282 seam bool"
)]
pub struct TranslateViaGraphParams {
    /// Used deobfuscations (Java `usedDeobfuscations`).
    pub used_deobfuscations: HashSet<String>,
    /// Needs uninitialized class fields detection.
    pub needs_uninitialized_class_fields_detection: bool,
    /// Uninitialized class traits.
    pub uninitialized_class_traits: UninitializedClassTraits,
    /// Second-pass data (render pass; `None` = collect).
    pub second_pass_data: Option<ActionSecondPassData>,
    /// Inside DoInitAction.
    pub inside_do_init_action: bool,
    /// Inside a function/container.
    pub inside_function: bool,
    /// Register names cell.
    pub register_names: SharedRegNames,
    /// Variables cell.
    pub variables: SharedActionItems,
    /// Functions cell.
    pub functions: SharedActionItems,
    /// Code list.
    pub code: SharedActions,
    /// SWF version.
    pub version: i32,
    /// Static operation (unused upstream).
    pub static_operation: i32,
    /// Script path.
    pub path: String,
    /// Charset.
    pub charset: String,
    /// Start IP.
    pub start_ip: i32,
    /// Shared register usage (with/try sections).
    pub register_usage: Option<Rc<ActionRegisterUsage>>,
    /// Complete code list (`None` = `code`).
    pub complete_code: Option<SharedActions>,
    /// Skip the in-translate legacy `finalProcessAll`
    /// (FLEX-282 AS2 seam): captured final-process data
    /// is returned alongside the items for the IR
    /// boundary (`convert_actions_body`).
    pub skip_final_process: bool,
}

impl Clone for TranslateViaGraphParams {
    fn clone(&self) -> Self {
        Self {
            used_deobfuscations: self.used_deobfuscations.clone(),
            needs_uninitialized_class_fields_detection: self
                .needs_uninitialized_class_fields_detection,
            uninitialized_class_traits: self.uninitialized_class_traits.clone(),
            second_pass_data: self
                .second_pass_data
                .as_ref()
                .map(ActionSecondPassData::clone_payload),
            inside_do_init_action: self.inside_do_init_action,
            inside_function: self.inside_function,
            register_names: self.register_names.clone(),
            variables: self.variables.clone(),
            functions: self.functions.clone(),
            code: self.code.clone(),
            version: self.version,
            static_operation: self.static_operation,
            path: self.path.clone(),
            charset: self.charset.clone(),
            start_ip: self.start_ip,
            register_usage: self.register_usage.clone(),
            complete_code: self.complete_code.clone(),
            skip_final_process: self.skip_final_process,
        }
    }
}

impl TranslateViaGraphParams {
    fn with_second_pass_data(&self, data: Option<ActionSecondPassData>) -> Self {
        Self {
            second_pass_data: data,
            ..self.clone()
        }
    }
}

/// Translation result: legacy items plus the captured
/// final-process data when the in-translate legacy
/// `finalProcessAll` was skipped (FLEX-282 seam).
pub type TranslateResult = (
    Vec<Box<dyn GraphTargetItem>>,
    Option<crate::flash::final_process_local_data::FinalProcessLocalData>,
);

/// Translates via graph (Java `translateViaGraph`).
#[allow(
    clippy::result_large_err,
    reason = "Java SecondPassException carries the full payload by value"
)]
pub fn translate_via_graph(
    params: &TranslateViaGraphParams,
) -> Result<TranslateResult, ActionSecondPassFailure> {
    let context = ActionSecondPassContext::current();
    if let Some(ctx) = &context
        && params.second_pass_data.is_none()
    {
        let key = ActionSecondPassContext::get_key(&params.code, params.start_ip, &params.path);
        if ctx.is_collecting() {
            return match translate_via_graph_once(params) {
                Ok(ret) => Ok(ret),
                Err(failure) => {
                    let first = failure.first_pass_result;
                    ctx.put(key, failure.data);
                    Ok((first, None))
                }
            };
        }
        let mut collected = ctx.get(&key);
        if collected.is_none() {
            let variables_backup_items: Vec<(String, Box<dyn GraphTargetItem>)> = params
                .variables
                .borrow()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone_box()))
                .collect();
            let functions_backup_items: Vec<(String, Box<dyn GraphTargetItem>)> = params
                .functions
                .borrow()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone_box()))
                .collect();
            ctx.start_collecting();
            let _ = translate_via_graph(&params.with_second_pass_data(None));
            ctx.start_rendering();
            restore_items(&params.variables, variables_backup_items);
            restore_items(&params.functions, functions_backup_items);
            collected = ctx.get(&key);
        }
        return translate_via_graph_once(&params.with_second_pass_data(collected));
    }
    translate_via_graph_once(params)
}

fn restore_items(cell: &SharedActionItems, backup: Vec<(String, Box<dyn GraphTargetItem>)>) {
    let mut guard = cell.borrow_mut();
    guard.clear();
    for (key, value) in backup {
        guard.insert(key, value);
    }
}

/// One translation pass (Java `translateViaGraphOnce`).
#[allow(
    clippy::result_large_err,
    reason = "Java SecondPassException carries the full payload by value"
)]
fn translate_via_graph_once(
    params: &TranslateViaGraphParams,
) -> Result<TranslateResult, ActionSecondPassFailure> {
    let (mut graph, state) = ActionGraph::make_graph(
        params.needs_uninitialized_class_fields_detection,
        params.uninitialized_class_traits.clone(),
        &params.path,
        params.inside_do_init_action,
        params.inside_function,
        params.code.clone(),
        params.register_names.clone(),
        params.variables.clone(),
        params.functions.clone(),
        params.version,
        &params.charset,
        params.start_ip,
        params.skip_final_process,
    );
    if let Some(complete) = &params.complete_code {
        state.source.set_complete_actions(complete.clone());
    }
    state.set_register_usage(params.register_usage.clone());
    *state.shares_operand_stack.borrow_mut() = params.register_usage.is_some();
    let base_data = params
        .second_pass_data
        .as_ref()
        .map(|data| data.base.clone());
    let mut local_data = ActionLocalData::new_with_all(
        base_data,
        params.inside_do_init_action,
        params.register_names.clone(),
        params.variables.clone(),
        params.functions.clone(),
        params.uninitialized_class_traits.clone(),
        params.used_deobfuscations.clone(),
        Vec::new(),
        Vec::new(),
    );
    local_data.action_second_pass_data = params
        .second_pass_data
        .as_ref()
        .map(ActionSecondPassData::clone_payload);
    state.seed_max_temp_index(local_data.max_temp_index().get_val());
    let local_cell: Rc<RefCell<dyn BaseLocalData>> = Rc::new(RefCell::new(local_data));
    graph.init(&*local_cell.borrow());
    match action_translate(
        &mut graph,
        &state,
        &local_cell,
        params.static_operation,
        Some(&params.path),
    ) {
        Ok(ret) => {
            let mut captured = graph.captured_final_data.take();
            if let Some(data) = &mut captured {
                state.capture_final_extras(data);
            }
            Ok((ret, captured))
        }
        Err(spe) => {
            let (base, first) = spe.into_parts();
            let mut data = state
                .take_prepared_second_pass()
                .unwrap_or_else(ActionSecondPassData::new);
            data.base = base;
            Err(ActionSecondPassFailure {
                data,
                first_pass_result: first.unwrap_or_default(),
            })
        }
    }
}

/// `ActionGraph.translate` override (Java): class
/// detector + re-promotion inside DoInitAction, then
/// define-registers-up.
pub fn action_translate(
    graph: &mut crate::graph::graph::Graph,
    state: &Rc<ActionGraph>,
    local_data: &Rc<RefCell<dyn BaseLocalData>>,
    static_operation: i32,
    path: Option<&str>,
) -> Result<Vec<Box<dyn GraphTargetItem>>, crate::graph::second_pass_exception::SecondPassException>
{
    let mut ret = graph.translate(local_data, static_operation, path)?;
    if state.inside_do_init_action && !state.inside_function {
        // Java ActionGraph.translate: detector.checkClass,
        // then promoteUnpoppedPushItemsToCommands(ret) again.
        let path_text = path.unwrap_or("");
        {
            let uninitialized = state.uninitialized_class_traits.borrow();
            let variables = state.source.variables.borrow();
            super::super::as2::class_detector::ActionScript2ClassDetector::check_class(
                &uninitialized,
                &mut ret,
                &variables,
                path_text,
            );
        }
        graph.promote_unpopped_push_items_to_commands(&mut ret);
        // Configuration.skipDetectionOfUninitializedClassFields
        // defaults false upstream (no comment item).
    }
    // FLEX-282 AS2 seam: when the in-translate legacy
    // finalProcessAll is skipped, the tell-target
    // restructuring (the first finalProcess segment)
    // still runs here on the legacy tree before
    // define-registers-up, matching the legacy order
    // (finalProcess, detector, promote, define-up) for
    // the define-up scan; the remaining segments run
    // on the IR at the conversion boundary.
    if graph.skip_final_process {
        super::tell_target::tell_target_pass(&mut ret);
    }
    let mut defined: HashSet<i32> = {
        let borrowed = local_data.borrow();
        match borrowed.as_any().downcast_ref::<ActionLocalData>() {
            Some(action_data) => action_data.reg_names.borrow().keys().copied().collect(),
            None => HashSet::new(),
        }
    };
    make_define_registers_up(&mut ret, &mut defined);
    Ok(ret)
}
