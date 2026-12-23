// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.abc.avm2.graph.AVM2Graph`:
//! fields, constructor, exception entries and the
//! `translateViaGraph` entry. Hook bodies land in
//! follow-up submodules (`simple_hooks` here;
//! loop/finally/check families later). Java
//! `Set<GraphPart>` parameters port as slices in
//! the ported `Graph` hook signatures.

pub mod before_loops;
pub mod branch_hooks;
pub mod catch_walks;
pub mod check_collect;
pub mod check_hook;
pub mod check_hook_finish;
pub mod check_hook_helpers;
pub mod check_try;
pub mod check_try_assembly;
pub mod check_try_catch;
pub mod check_try_catch_helpers;
pub mod check_try_detect_after;
pub mod check_try_detect_walk;
pub mod check_try_finally;
pub mod check_try_finally_args;
pub mod check_try_finally_helpers;
pub mod final_hooks;
pub mod finally_apply;
pub(super) mod finally_setup;
pub mod finally_switch_helpers;
pub mod ignored_switches;
pub mod ignored_switches_helpers;
pub mod local_regs_usage;
pub mod loop_checks;
pub mod part_checks;
pub mod selector_saves;
pub mod short_circuit;
pub mod simple_hooks;
pub mod stack_switch_scan;
pub mod switch_tail;
pub mod throw_state_helpers;
pub mod throw_states;

use crate::flash::abc::avm2::graph::avm2_graph_source::Avm2GraphSourceInputs;
use std::any::Any;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::code_stats::CodeStats;
use crate::flash::abc::avm2::graph::avm2_graph_source::Avm2GraphSource;
use crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::flash::base_local_data::BaseLocalData;
use crate::flash::final_process_local_data::FinalProcessLocalData;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::fast_hasher::FastHashMap;
use crate::graph::graph::GraphContext;
use crate::graph::graph::init;
use crate::graph::graph::new_graph_context_with_hooks;
use crate::graph::graph::translate::translate;
use crate::graph::graph_exception::GraphException;
use crate::graph::graph_source::GraphSource;
use crate::graph::item_arena::ItemId;
use crate::graph::scope_stack::ScopeStack;
use crate::graph::second_pass_data::SecondPassData;
use crate::graph::second_pass_exception::SecondPassException;

/// Finally kind: stack-based (Java
/// `FINALLY_KIND_STACK_BASED`).
pub const FINALLY_KIND_STACK_BASED: i32 = 0;
/// Finally kind: register-based (Java
/// `FINALLY_KIND_REGISTER_BASED`).
pub const FINALLY_KIND_REGISTER_BASED: i32 = 1;
/// Finally kind: inlined (Java `FINALLY_KIND_INLINED`).
pub const FINALLY_KIND_INLINED: i32 = 2;
/// Finally kind: unknown (Java `FINALLY_KIND_UNKNOWN`).
pub const FINALLY_KIND_UNKNOWN: i32 = -1;

/// AVM2 graph hooks/state (Java `AVM2Graph extends
/// Graph`; the port's `Graph` carries this as its
/// `GraphHooks` object).
pub struct Avm2Graph {
    /// AVM2 code (Java `avm2code`).
    pub code: Rc<RefCell<Avm2Code>>,
    /// ABC (Java `abc`).
    pub abc: Rc<Abc>,
    /// Method body (Java `body`).
    pub body: Option<Rc<MethodBody>>,
    /// SWF version (Java `swfVersion`).
    pub swf_version: i32,
    /// ABC indexing, opaque until ported (Java
    /// `abcIndex`).
    pub abc_index: Option<Rc<dyn Any>>,
}

/// Arguments for [`make_graph`].
pub struct MakeGraphArgs {
    pub swf_version: i32,
    pub abc_index: Option<Rc<dyn Any>>,
    pub code: Rc<RefCell<Avm2Code>>,
    pub abc: Rc<Abc>,
    pub body: Option<Rc<MethodBody>>,
    pub is_static: bool,
    pub script_index: i32,
    pub class_index: i32,
    pub local_regs: Rc<RefCell<FastHashMap<i32, ItemId>>>,
    pub scope_stack: Rc<RefCell<ScopeStack>>,
    pub local_scope_stack: Rc<RefCell<ScopeStack>>,
    pub local_reg_names: HashMap<i32, String>,
    pub fully_qualified_names: Vec<DottedChain>,
    pub local_reg_assignment_ips: Rc<RefCell<FastHashMap<i32, i32>>>,
}

impl Avm2Graph {
    /// The AVM2 code (Java `getCode`).
    #[must_use]
    pub fn get_code(&self) -> Rc<RefCell<Avm2Code>> {
        self.code.clone()
    }

    /// Exception entries for the graph (Java
    /// `getExceptionEntries`).
    #[must_use]
    pub fn get_exception_entries(code: &Avm2Code, body: &MethodBody) -> Vec<GraphException> {
        let mut ret = Vec::new();
        for exception in &body.exceptions {
            // Java target uses non-nearest adr2pos
            // (throws when invalid); the port maps a
            // miss to -1 (documented).
            ret.push(GraphException::new(
                code.adr2pos_nearest(i64::from(exception.from_offset), true)
                    .unwrap_or(-1),
                code.adr2pos_nearest(i64::from(exception.to_offset), true)
                    .unwrap_or(-1),
                code.adr2pos_nearest(i64::from(exception.target_offset), true)
                    .unwrap_or(-1),
            ));
        }
        ret
    }

    /// Builds the graph (Java constructor): source +
    /// exception entries + hooks installed. The
    /// `scope_stack`/`local_scope_stack` parameters
    /// are unused upstream (they travel on the local
    /// data instead) and kept for signature parity.
    #[must_use]
    pub fn make_graph(args: MakeGraphArgs) -> GraphContext {
        let MakeGraphArgs {
            swf_version,
            abc_index,
            code,
            abc,
            body,
            is_static,
            script_index,
            class_index,
            local_regs,
            scope_stack: _scope_stack,
            local_scope_stack: _local_scope_stack,
            local_reg_names,
            fully_qualified_names,
            local_reg_assignment_ips,
        } = args;
        let source = Avm2GraphSource::new(
            fully_qualified_names,
            local_reg_assignment_ips,
            &Avm2GraphSourceInputs {
                code: code.clone(),
                is_static,
                script_index,
                class_index,
                local_regs,
                abc: abc.clone(),
                body: body.clone(),
                local_reg_names,
            },
        );
        let exceptions = match &body {
            Some(body) => Self::get_exception_entries(&code.borrow(), body),
            None => Vec::new(),
        };
        let hooks = Rc::new(Self {
            code,
            abc,
            body,
            swf_version,
            abc_index,
        });
        let graph = new_graph_context_with_hooks(
            Some(Avm2GraphTargetDialect::instance()),
            Some(Rc::new(source) as Rc<dyn GraphSource>),
            exceptions,
            0,
            hooks,
        );
        //  D3: finalProcessAll runs on the IR at
        // the conversion boundary; the captured final data
        // is threaded out through `captured_final_data`.
        graph
    }
}

/// `translate_via_graph` result: IR statements plus
/// the captured final-process data
/// was set on the graph (D3 seam).
pub type TranslateViaGraphResult =
    Result<(Vec<crate::ir::Stmt>, Option<FinalProcessLocalData>), SecondPassException>;

/// Arguments for [`translate_via_graph`].
pub struct TranslateViaGraphArgs<'a1> {
    pub used_deobfuscations: HashSet<String>,
    pub swf_version: i32,
    pub second_pass_data: Option<SecondPassData>,
    pub call_stack: Vec<Rc<MethodBody>>,
    pub abc_index: Option<Rc<dyn Any>>,
    pub path: &'a1 str,
    pub code: Rc<RefCell<Avm2Code>>,
    pub abc: Rc<Abc>,
    pub body: Option<Rc<MethodBody>>,
    pub is_static: bool,
    pub script_index: i32,
    pub class_index: i32,
    pub local_regs: Rc<RefCell<FastHashMap<i32, ItemId>>>,
    pub scope_stack: Rc<RefCell<ScopeStack>>,
    pub local_reg_names: HashMap<i32, String>,
    pub local_reg_types: Rc<RefCell<FastHashMap<i32, ItemId>>>,
    pub fully_qualified_names: Vec<DottedChain>,
    pub static_operation: i32,
    pub local_reg_assignment_ips: Rc<RefCell<FastHashMap<i32, i32>>>,
    pub this_has_default_to_primitive: bool,
    pub seen_methods: HashSet<i32>,
}

/// Translates via graph (Java `translateViaGraph`).
pub fn translate_via_graph(args: TranslateViaGraphArgs<'_>) -> TranslateViaGraphResult {
    let TranslateViaGraphArgs {
        used_deobfuscations,
        swf_version,
        second_pass_data,
        call_stack,
        abc_index,
        path,
        code,
        abc,
        body,
        is_static,
        script_index,
        class_index,
        local_regs,
        scope_stack,
        local_reg_names,
        local_reg_types,
        fully_qualified_names,
        static_operation,
        local_reg_assignment_ips,
        this_has_default_to_primitive,
        seen_methods,
    } = args;
    let local_scope_stack = Rc::new(RefCell::new(ScopeStack::new(true)));
    let mut graph = Avm2Graph::make_graph(MakeGraphArgs {
        swf_version,
        abc_index: abc_index.clone(),
        code: code.clone(),
        abc: abc.clone(),
        body: body.clone(),
        is_static,
        script_index,
        class_index,
        local_regs: local_regs.clone(),
        scope_stack: scope_stack.clone(),
        local_scope_stack: local_scope_stack.clone(),
        local_reg_names: local_reg_names.clone(),
        fully_qualified_names: fully_qualified_names.clone(),
        local_reg_assignment_ips: local_reg_assignment_ips.clone(),
    });

    let mut local_data = Avm2LocalData::new();
    local_data.base.set_second_pass_data(second_pass_data);
    local_data.this_has_default_to_primitive = this_has_default_to_primitive;
    local_data.is_static = is_static;
    local_data.class_index = class_index;
    local_data.local_regs = local_regs;
    local_data.scope_stack = scope_stack;
    local_data.local_scope_stack = local_scope_stack;
    local_data.method_body = body;
    local_data.call_stack = call_stack;
    local_data.abc = Some(abc);
    local_data.abc_index = abc_index;
    local_data.local_reg_names = local_reg_names;
    local_data.local_reg_types = local_reg_types;
    local_data.fully_qualified_names = fully_qualified_names;
    local_data.script_index = script_index;
    // Java's translate LocalData carries an empty seenMethods
    // (its print pass builds a fresh one), but the port renders
    // nested-function text during instruction translation
    // (IR pop conversion), so the set must travel here for the
    // appendTo recursion guard to fire.
    local_data.seen_methods = seen_methods;
    local_data.ip = 0;
    local_data.code = Some(code);
    local_data.base.set_swf_version(swf_version);
    *local_data.base.used_deobfuscations_mut() = used_deobfuscations;
    local_data.code_stats = Some(Rc::new(RefCell::new(CodeStats::new())));

    let cell: Rc<RefCell<dyn BaseLocalData>> = Rc::new(RefCell::new(local_data));
    init(&mut graph, &*cell.borrow());
    match translate(&mut graph, &cell, static_operation, Some(path)) {
        Ok(items) => Ok((items, graph.captured_final_data.take())),
        Err(failure) => Err(failure),
    }
}
