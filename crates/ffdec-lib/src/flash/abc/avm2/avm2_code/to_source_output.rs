// SPDX-License-Identifier: LGPL-3.0-or-later
//! Java `AVM2Code.toSourceOutput` split: the
//! straight-line translation loop (the Kill rewrites
//! live in `kill_segment`; the NewFunction naming
//! segment in `new_function_name`). The Java
//! `AbcIndexing`, `GraphPart` and `processJumps`
//! parameters have no port counterpart yet (the loop
//! is straight-line; parts are handled by AVM2Graph
//! once it lands) -- documented omission.
//! `Configuration.simplifyExpressions` gates the
//! per-instruction `stack.simplify()` below (Java
//! AVM2Code.java:1938; shipped default FALSE,
//! `@ConfigurationDefaultBoolean(false)`,
//! Configuration.java:647-650 — flip landed ,
//! see `flash::configuration`).
//! `DEBUG_MODE` is false upstream, so the debug
//! prints are omitted.
use super::Avm2Code;
use crate::dotted_chain::DottedChain;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::convert_exception::ConvertException;
use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsTranslateCtx, behavior_for};
use crate::flash::abc::avm2::model::new_function_avm2_item::NewFunctionAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::types::traits::trait_convert::hook_install::install_shared_hooks;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::local_data::LocalDataParts;
use crate::graph::scope_stack::ScopeStack;
use crate::graph::translate_stack::TranslateStack;
use ash_abc_core::structured::{Abc, MethodBody};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::Ordering;
/// Dialect-side source output on [`Avm2Code`].
pub trait Avm2CodeToSourceExt {
    /// Java `toSourceOutput`.
    fn to_source_output(&mut self, params: &mut ToSourceParams<'_>)
    -> Result<(), ConvertException>;
    /// One source-output step (Java `toSourceOutput`
    /// statement arm).
    fn emit_next_source_statement(
        &mut self,
        params: &mut ToSourceParams<'_>,
        visited: &mut [bool],
        local_data: &mut LocalDataParts,
        code_rc: &Rc<Avm2Code>,
        ip: &mut usize,
        end: usize,
    ) -> Result<StepOutcome, ConvertException>;
}
use super::TO_SOURCE_LIMIT;
use super::kill_segment::{KillAction, kill_action};
use super::new_function_name::new_function_name_segment;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::model::invalid_avm2_item::InvalidAvm2Item;
use crate::flash::configuration::simplify_expressions;
use crate::graph::fast_hasher::FastHashMap;
use crate::graph::fast_hasher::FastHashSet;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::with_item_mut;
use crate::ir::counters::increment_path_counter;

/// Java `toSourceOutput` parameters (bundled for the
/// port; see module doc for omissions).
pub struct ToSourceParams<'a> {
    /// Max temp index cell (Java `maxTempIndex`).
    pub max_temp_index: &'a mut i32,
    /// Output items (Java `output`).
    pub output: &'a mut Vec<ItemId>,
    /// SWF version (Java `swfVersion`).
    pub swf_version: i32,
    /// Call stack (Java `callStack`).
    pub call_stack: Vec<Rc<MethodBody>>,
    /// Setlocal-to-getlocal usage map (Java
    /// `setLocalPosToGetLocalPos`).
    pub set_local_pos_to_get_local_pos: Rc<RefCell<FastHashMap<i32, FastHashSet<i32>>>>,
    /// Default-to-primitive flag (Java
    /// `thisHasDefaultToPrimitive`).
    pub this_has_default_to_primitive: bool,
    /// Line-start item cell (Java `lineStartItem`).
    pub line_start_item: &'a mut Option<Rc<Avm2Instruction>>,
    /// Debug path (Java `path`).
    pub path: &'a str,
    /// Static operation (Java `isStatic`).
    pub is_static: bool,
    /// Script index (Java `scriptIndex`).
    pub script_index: i32,
    /// Class index (Java `classIndex`).
    pub class_index: i32,
    /// Local register items (Java `localRegs`).
    pub local_regs: &'a mut FastHashMap<i32, ItemId>,
    /// Operand stack (Java `stack`).
    pub stack: &'a mut TranslateStack,
    /// Scope stack (Java `scopeStack`).
    pub scope_stack: &'a mut ScopeStack,
    /// Local scope stack (Java `localScopeStack`).
    pub local_scope_stack: &'a mut ScopeStack,
    /// ABC (Java `abc`).
    pub abc: Rc<Abc>,
    /// Method body (Java `body`).
    pub body: Option<Rc<MethodBody>>,
    /// Start position (Java `start`).
    pub start: usize,
    /// End position (Java `end`).
    pub end: usize,
    /// Local register names (Java `localRegNames`).
    pub local_reg_names: HashMap<i32, String>,
    /// Local register types (Java `localRegTypes`).
    pub local_reg_types: &'a mut FastHashMap<i32, ItemId>,
    /// Fully qualified names (Java
    /// `fullyQualifiedNames`).
    pub fully_qualified_names: Vec<DottedChain>,
    /// Seen method ids (Java `LocalData.seenMethods`):
    /// carried into the translate `LocalData` so rendering a
    /// nested-function item during instruction translation
    /// hits the `appendTo` recursion guard instead of
    /// re-converting the same body forever.
    pub seen_methods: HashSet<i32>,
    /// Visited marks (Java `visited`; allocated when
    /// absent upstream).
    pub visited: Option<&'a mut Vec<bool>>,
    /// Local register assignment ips (Java
    /// `localRegAssignmentIps`).
    pub local_reg_assignment_ips: &'a mut FastHashMap<i32, i32>,
    /// Bottom-stack setlocals by source-address key
    /// (Java `bottomStackSetLocals` identity set;
    /// shared with the translate ctx as upstream).
    pub bottom_stack_set_locals: Rc<RefCell<Vec<usize>>>,
    /// Used deobfuscations (Java
    /// `usedDeobfuscations`).
    pub used_deobfuscations: HashSet<String>,
    /// Whole-code snapshot for translate contexts
    /// (Java passes the live code object; built once per
    /// graph source by `Avm2GraphSource`).
    pub code_snapshot: Rc<Avm2Code>,
}

/// Outcome of one source-output step.
pub enum StepOutcome {
    Advance,
    Break,
}

impl Avm2CodeToSourceExt for Avm2Code {
    /// Java `toSourceOutput`.
    fn to_source_output(
        &mut self,
        params: &mut ToSourceParams<'_>,
    ) -> Result<(), ConvertException> {
        self.to_source_count += 1;
        let limit = TO_SOURCE_LIMIT.load(Ordering::Relaxed);
        if limit > 0 && self.to_source_count >= limit {
            return Err(ConvertException::new(
                &format!("Limit of subs({limit}) was reached"),
                i32::try_from(params.start).unwrap_or(i32::MAX),
            ));
        }

        let code_len = self.code.len();
        // Take the caller's visited marks out so the
        // loop can pass `params` mutably (the taken
        // reference still aliases the caller's vec).
        let taken_visited = params.visited.take();
        let mut visited_storage: Vec<bool>;
        let visited: &mut Vec<bool> = if let Some(existing) = taken_visited {
            existing
        } else {
            visited_storage = vec![false; code_len];
            &mut visited_storage
        };
        if visited.len() < code_len {
            visited.resize(code_len, false);
        }

        let code_rc = params.code_snapshot.clone();
        let mut local_data = make_source_local_data(params);

        let mut ip = params.start;
        let end = params.end;
        while ip <= end {
            match self.emit_next_source_statement(
                params,
                visited,
                &mut local_data,
                &code_rc,
                &mut ip,
                end,
            )? {
                StepOutcome::Advance => {}
                StepOutcome::Break => break,
            }
        }
        Ok(())
    }

    /// One source-output loop step over `*ip`.
    fn emit_next_source_statement(
        &mut self,
        params: &mut ToSourceParams<'_>,
        visited: &mut [bool],
        local_data: &mut LocalDataParts,
        code_rc: &Rc<Avm2Code>,
        ip: &mut usize,
        end: usize,
    ) -> Result<StepOutcome, ConvertException> {
        if *ip >= visited.len() {
            // Java throws ArrayIndexOutOfBounds past
            // the code end; the port stops instead
            // (documented guard).
            return Ok(StepOutcome::Break);
        }
        if visited[*ip] {
            return Ok(StepOutcome::Break);
        }
        // Java AVM2Code.java:1938:
        // `if (Configuration.simplifyExpressions.get())
        // stack.simplify();` (default false).
        if simplify_expressions() {
            params.stack.simplify();
        }
        visited[*ip] = true;
        increment_path_counter();
        let ins = self.code[*ip].dup();
        if params.stack.is_empty() {
            *params.line_start_item = Some(Rc::new(ins.dup()));
        }

        // NewFunction followed by Pop: skip both
        // (upstream special case).
        if ins.definition.code == avm2_instructions::NewFunction
            && *ip < end
            && self
                .code
                .get(*ip + 1)
                .is_some_and(|next| next.definition.code == avm2_instructions::Pop)
        {
            *ip += 2;
            return Ok(StepOutcome::Advance);
        }

        if ins.definition.code == avm2_instructions::Kill {
            match kill_action(self, params, *ip)? {
                KillAction::HandledSkip1 => {
                    *ip += 1;
                    return Ok(StepOutcome::Advance);
                }
                KillAction::HandledSkip2 => {
                    *ip += 2;
                    return Ok(StepOutcome::Advance);
                }
                KillAction::None => {}
            }
        }

        if matches!(
            ins.definition.code,
            avm2_instructions::ReturnValue
                | avm2_instructions::ReturnVoid
                | avm2_instructions::Throw
        ) {
            translate_one(self, code_rc, local_data, params, &ins, *ip);
            return Ok(StepOutcome::Break);
        }

        if ins.definition.code == avm2_instructions::NewFunction {
            let (mut function_name, skip_to) = new_function_name_segment(self, params, *ip);
            translate_one(self, code_rc, local_data, params, &ins, *ip);
            params.stack.with_top_mut(|top_id| {
                if let Some(id) = top_id {
                    with_item_mut(id, |item| {
                        if let Some(function) = item.downcast_mut::<NewFunctionAvm2Item>() {
                            function.function_name = std::mem::take(&mut function_name);
                        }
                    });
                }
            });
            *ip = skip_to.unwrap_or(*ip);
            *ip += 1;
            return Ok(StepOutcome::Advance);
        }

        translate_one(self, code_rc, local_data, params, &ins, *ip);

        if params.stack.items().len() == 1
            && let Some(set_local) = params
                .stack
                .peek_rc()
                .as_ref()
                .and_then(|peek| peek.as_item::<SetLocalAvm2Item>())
        {
            // Java's identity set ported by source
            // instruction address (gate):
            // allocation addresses are unsound here —
            // graph processing clones and drops items
            // between recording and matching, so raw
            // pointers miss their clones or false-hit
            // after allocator reuse (nondeterministic
            // hoisting). The setlocal's src address is
            // stable across clones.
            if let Some(key) = set_local
                .base()
                .src
                .as_ref()
                .and_then(|src| usize::try_from(src.get_address()).ok())
            {
                let mut bottom = params.bottom_stack_set_locals.borrow_mut();
                if !bottom.contains(&key) {
                    bottom.push(key);
                }
            }
        }

        *ip += 1;
        Ok(StepOutcome::Advance)
    }
}

/// Source-output local data seeded from params.
fn make_source_local_data(params: &ToSourceParams<'_>) -> LocalDataParts {
    let mut local_data = LocalDataParts::new();
    install_shared_hooks(&mut local_data.shared);
    local_data.shared.abc = Some(params.abc.clone());
    local_data.shared.constants_avm2 = Some(Rc::new(Avm2ConstantPool::new(params.abc.clone())));
    local_data.shared.class_index = params.class_index;
    local_data.shared.script_index = params.script_index;
    local_data.shared.swf_version = params.swf_version;
    local_data
        .state
        .local_reg_names
        .clone_from(&params.local_reg_names);
    local_data
        .state
        .fully_qualified_names
        .clone_from(&params.fully_qualified_names);
    local_data
        .state
        .used_deobfuscations
        .clone_from(&params.used_deobfuscations);
    local_data.state.call_stack.clone_from(&params.call_stack);
    local_data
        .state
        .seen_methods
        .clone_from(&params.seen_methods);

    local_data
}

fn translate_one(
    code: &Avm2Code,
    code_rc: &Rc<Avm2Code>,
    local_data: &mut LocalDataParts,
    params: &mut ToSourceParams<'_>,
    ins: &Avm2Instruction,
    ip: usize,
) {
    let _ = code;
    // DeobfuscateInvalidIns.translate (Java
    // definition-polymorphic dispatch; the port
    // marks the instruction instead).
    if let Some(reason) = &ins.invalid_reason {
        let item = InvalidAvm2Item::new(
            Some(Rc::new(ins.dup())),
            params.line_start_item.clone(),
            reason.clone(),
        );
        params.stack.finish_block(params.output);
        params.stack.clear();
        params.output.push(alloc_current(Box::new(item)));
        return;
    }
    let Some(behavior) = behavior_for(ins.definition.code) else {
        return;
    };
    let mut ctx = InsTranslateCtx {
        local_data,
        stack: params.stack,
        ins: Rc::new(ins.dup()),
        output: params.output,
        path: params.path,
        line_start_instruction: params.line_start_item.clone(),
        local_regs: params.local_regs,
        local_reg_types: params.local_reg_types,
        scope_stack: params.scope_stack,
        local_scope_stack: params.local_scope_stack,
        method_body: params.body.clone(),
        is_static: params.is_static,
        ip: i32::try_from(ip).unwrap_or(i32::MAX),
        max_temp_index: params.max_temp_index,
        set_local_pos_to_get_local_pos: params.set_local_pos_to_get_local_pos.clone(),
        bottom_set_locals: params.bottom_stack_set_locals.clone(),
        this_has_default_to_primitive: params.this_has_default_to_primitive,
        local_reg_assignment_ips: params.local_reg_assignment_ips,
        code: Some(code_rc.clone()),
    };
    behavior.translate(&mut ctx);
}
