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

use crate::action::action_graph::MakeGraphInputs;
use crate::action::action_graph::wait_actions::install_wait_hooks;
use crate::action::action_local_data::NewWithAllInputs;
use std::cell::RefCell;
use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use ffdec_graph::base_local_data::BaseLocalData;

use super::super::action_graph_source::{SharedActionItems, SharedActions, SharedRegNames};
use super::super::action_local_data::{ActionLocalData, UninitializedClassTraits};
use super::super::action_register_usage::ActionRegisterUsage;
use super::super::action_second_pass::{ActionSecondPassContext, ActionSecondPassData};
use super::ActionGraph;
use super::registers_up::make_define_registers_up;
use ffdec_graph::GraphContext;
use ffdec_graph::final_process_local_data::FinalProcessLocalData;
use ffdec_graph::hooks::hooks_dispatch::has_shared_operand_stack;
use ffdec_graph::init;
use ffdec_graph::ir::resolve_pops::promote_unpopped_pushes;
use ffdec_graph::item_arena::ItemId;
use ffdec_graph::item_arena::alloc_current;
use ffdec_graph::item_arena::clone_id;
use ffdec_graph::second_pass_exception::SecondPassException;
use ffdec_graph::structure::translate::translate;

/// Second-pass failure (Java `SecondPassException`
/// with an `ActionSecondPassData` payload).
pub struct ActionSecondPassFailure {
    /// AS second-pass payload.
    pub data: ActionSecondPassData,
    /// First-pass result items.
    pub first_pass_result: Vec<ffdec_graph::ir::Stmt>,
}

/// Bundled `translateViaGraph` parameters (Java
/// overload chain; ports merge the three overloads:
/// `complete_code` defaults to `code`, `register_usage`
/// to `None`).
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

/// Translation result: IR statements plus the
/// captured final-process data when the in-translate
/// legacy `finalProcessAll` was skipped (seam).
pub type TranslateResult = (Vec<ffdec_graph::ir::Stmt>, Option<FinalProcessLocalData>);

/// Translates via graph (Java `translateViaGraph`).
pub fn translate_via_graph(
    params: &TranslateViaGraphParams,
) -> Result<TranslateResult, Box<ActionSecondPassFailure>> {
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
            let variables_backup_items: Vec<(String, ItemId)> = params
                .variables
                .borrow()
                .iter()
                .map(|(k, v)| (k.clone(), alloc_current(clone_id(*v))))
                .collect();
            let functions_backup_items: Vec<(String, ItemId)> = params
                .functions
                .borrow()
                .iter()
                .map(|(k, v)| (k.clone(), alloc_current(clone_id(*v))))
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

fn restore_items(cell: &SharedActionItems, backup: Vec<(String, ItemId)>) {
    let mut guard = cell.borrow_mut();
    guard.clear();
    guard.extend(backup);
}

/// One translation pass (Java `translateViaGraphOnce`).
fn translate_via_graph_once(
    params: &TranslateViaGraphParams,
) -> Result<TranslateResult, Box<ActionSecondPassFailure>> {
    let (mut graph, state) = ActionGraph::make_graph(
        params.functions.clone(),
        params.version,
        &params.charset,
        params.start_ip,
        &MakeGraphInputs {
            needs_uninitialized_class_fields_detection: params
                .needs_uninitialized_class_fields_detection,
            uninitialized_class_traits: params.uninitialized_class_traits.clone(),
            path: &params.path,
            inside_do_init_action: params.inside_do_init_action,
            inside_function: params.inside_function,
            code: params.code.clone(),
            register_names: params.register_names.clone(),
            variables: params.variables.clone(),
        },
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
        Vec::new(),
        &NewWithAllInputs {
            second_pass_data: base_data,
            inside_do_init_action: params.inside_do_init_action,
            reg_names: params.register_names.clone(),
            variables: params.variables.clone(),
            functions: params.functions.clone(),
            uninitialized_class_traits: params.uninitialized_class_traits.clone(),
            used_deobfuscations: params.used_deobfuscations.clone(),
            switch_cases: Vec::new(),
        },
    );
    install_wait_hooks(&mut local_data);
    local_data.action_second_pass_data = params
        .second_pass_data
        .as_ref()
        .map(ActionSecondPassData::clone_payload);
    state.seed_max_temp_index(local_data.max_temp_index().get_val());
    let local_cell: Rc<RefCell<dyn BaseLocalData>> = Rc::new(RefCell::new(local_data));
    // The graph engine signals malformed constructs (invalid
    // jump/container targets whose `adr2pos` lookup misses)
    // by panicking with a `ConvertException:` message — the
    // same channel the AVM2 batch seams map to typed per-body
    // failures. Map that panic here, at the AVM1 translate
    // boundary, to this function's typed failure result:
    // callers retry once with the failure payload, then fail
    // just this script, so one malformed body cannot abort
    // conversion of the rest of the file (Java reaches the
    // equivalent outcome through the `actionsToSource` catch,
    // `Action.java:1030`).
    let initialized = catch_unwind(AssertUnwindSafe(|| {
        init(&mut graph, &*local_cell.borrow());
    }));
    if initialized.is_err() {
        let data = state
            .take_prepared_second_pass()
            .unwrap_or_else(ActionSecondPassData::new);
        return Err(Box::new(ActionSecondPassFailure {
            data,
            first_pass_result: Vec::new(),
        }));
    }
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
            Err(Box::new(ActionSecondPassFailure {
                data,
                first_pass_result: first.unwrap_or_default(),
            }))
        }
    }
}

/// `ActionGraph.translate` override (Java): class
/// detector + re-promotion inside DoInitAction, then
/// define-registers-up.
pub fn action_translate(
    graph: &mut GraphContext,
    state: &Rc<ActionGraph>,
    local_data: &Rc<RefCell<dyn BaseLocalData>>,
    static_operation: i32,
    path: Option<&str>,
) -> Result<Vec<ffdec_graph::ir::Stmt>, SecondPassException> {
    let mut ret = translate(graph, local_data, static_operation, path)?;
    if state.inside_do_init_action && !state.inside_function {
        // Java ActionGraph.translate: detector.checkClass,
        // then promoteUnpoppedPushItemsToCommands(ret) again.
        //
        // Step-7 seam adapter (tracked in the design
        // doc): the class detector still operates on the
        // legacy item tree; its IR port is pending and
        // the detection is skipped until then. The
        // re-promotion below runs on the IR tree.
        promote_unpopped_pushes(&mut ret, has_shared_operand_stack(graph));
        // Configuration.skipDetectionOfUninitializedClassFields
        // defaults false upstream (no comment item).
    }
    // Tell-target restructuring runs before
    // define-registers-up (legacy order: finalProcess
    // tell segment precedes the define scan; the IR
    // segment re-scans sublists the legacy pass does
    // not reach).
    super::tell_target::tell_target_pass(&mut ret);
    let mut defined: HashSet<String> = {
        let borrowed = local_data.borrow();
        match borrowed.as_any().downcast_ref::<ActionLocalData>() {
            Some(action_data) => action_data.reg_names.borrow().values().cloned().collect(),
            None => HashSet::new(),
        }
    };
    make_define_registers_up(&mut ret, &mut defined);
    Ok(ret)
}
