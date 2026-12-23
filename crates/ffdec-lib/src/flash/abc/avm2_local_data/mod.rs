// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.abc.AVM2LocalData`:
//! base fields via [`BaseLocalDataBase`], AVM2 fields
//! below. Java boxed `Boolean`/`Integer` fields port
//! as plain values with neutral defaults (documented).
//! GraphPart-keyed finally maps port as insertion-
//! ordered pairs searched by `part_eq`. `abcIndex`
//! (`AbcIndexing`) is not yet ported: the field holds
//! an opaque `Rc<dyn Any>` until that slice lands.
//! `codeStats` shares a `RefCell` (Java walks mutate
//! the per-instruction stats in place).

pub mod copy;

use crate::graph::model::local_data::CreateInputs;
use std::any::Any;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::dotted_chain::DottedChain;
use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::code_stats::CodeStats;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::types::traits::trait_convert::hook_install::install_shared_hooks;
use crate::flash::base_local_data::{BaseLocalData, BaseLocalDataBase};
use crate::graph::fast_hasher::FastHashMap;
use crate::graph::fast_hasher::FastHashSet;
use crate::graph::fast_hasher::fast_hash_map;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_part::part_eq;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
use crate::graph::model::local_data::LocalDataParts;
use crate::graph::scope_stack::ScopeStack;
use crate::graph::second_pass_data::SecondPassData;
use crate::graph::unit_arena::alloc_source_current;
use crate::helpers::reference::Reference;

/// AVM2 local data (Java `AVM2LocalData`).
pub struct Avm2LocalData {
    /// Base fields (Java `BaseLocalData` superclass).
    pub base: BaseLocalDataBase,
    /// Whether the method is static (Java `isStatic`).
    pub is_static: bool,
    /// Current class index (Java `classIndex`).
    pub class_index: i32,
    /// Local register values, shared (Java `localRegs`).
    pub local_regs: Rc<RefCell<FastHashMap<i32, ItemId>>>,
    /// Scope stack, shared (Java `scopeStack`).
    pub scope_stack: Rc<RefCell<ScopeStack>>,
    /// Local scope stack, shared (Java `localScopeStack`).
    pub local_scope_stack: Rc<RefCell<ScopeStack>>,
    /// Current method body (Java `methodBody`).
    pub method_body: Option<Rc<MethodBody>>,
    /// Current call stack (Java `callStack`).
    pub call_stack: Vec<Rc<MethodBody>>,
    /// Current ABC (Java `abc`).
    pub abc: Option<Rc<Abc>>,
    /// ABC indexing, opaque until ported (Java
    /// `abcIndex`).
    pub abc_index: Option<Rc<dyn Any>>,
    /// Local register names (Java `localRegNames`).
    pub local_reg_names: HashMap<i32, String>,
    /// Local register types, shared (Java
    /// `localRegTypes`).
    pub local_reg_types: Rc<RefCell<FastHashMap<i32, ItemId>>>,
    /// Fully qualified names (Java `fullyQualifiedNames`).
    pub fully_qualified_names: Vec<DottedChain>,
    /// Parsed exceptions (Java `parsedExceptions`).
    pub parsed_exceptions: Vec<ash_abc_core::structured::Exception>,
    /// Parsed exception ids (Java `parsedExceptionIds`).
    pub parsed_exception_ids: Vec<i32>,
    /// Finally jumps by source part (Java
    /// `finallyJumps`).
    pub finally_jumps: Vec<(GraphPartRef, GraphPartRef)>,
    /// Finally index by source part (Java
    /// `finallyJumpsToFinallyIndex`).
    pub finally_jumps_to_finally_index: Vec<(GraphPartRef, i32)>,
    /// Default part by finally index (Java
    /// `finallyIndexToDefaultGraphPart`).
    pub finally_index_to_default_graph_part: HashMap<i32, Option<GraphPartRef>>,
    /// Ignored switches (Java `ignoredSwitches`).
    pub ignored_switches: HashMap<i32, GraphPartRef>,
    /// Default parts (Java `defaultParts`).
    pub default_parts: HashMap<i32, GraphPartRef>,
    /// Switched registers (Java `switchedRegs`).
    pub switched_regs: FastHashMap<i32, i32>,
    /// Push default parts (Java `pushDefaultPart`).
    pub push_default_part: HashMap<i32, GraphPartRef>,
    /// Finally kinds (Java `finallyKinds`;
    /// `AVM2Graph.FINALLY_KIND_*`).
    pub finally_kinds: FastHashMap<i32, i32>,
    /// Finally throw parts (Java `finallyThrowParts`).
    pub finally_throw_parts: HashMap<i32, GraphPartRef>,
    /// Finally target parts (Java `finallyTargetParts`).
    pub finally_target_parts: HashMap<i32, GraphPartRef>,
    /// Finally body parts (Java `finallyBodyParts`).
    pub finally_body_parts: HashMap<i32, GraphPartRef>,
    /// Default ways by part (Java `defaultWays`;
    /// values are nullable switch bytes upstream).
    pub default_ways: Vec<(GraphPartRef, Option<i32>)>,
    /// Current script index (Java `scriptIndex`).
    pub script_index: i32,
    /// Local register assignment ips (Java
    /// `localRegAssignmentIps`).
    pub local_reg_assignment_ips: FastHashMap<i32, i32>,
    /// Current instruction pointer (Java `ip`).
    pub ip: i32,
    /// AVM2 code (Java `code`).
    pub code: Option<Rc<RefCell<Avm2Code>>>,
    /// Default-to-primitive flag (Java
    /// `thisHasDefaultToPrimitive`).
    pub this_has_default_to_primitive: bool,
    /// Setlocal-to-getlocal usages, shared (Java
    /// `setLocalPosToGetLocalPos`).
    pub set_local_pos_to_get_local_pos: Rc<RefCell<FastHashMap<i32, FastHashSet<i32>>>>,
    /// Code stats (Java `codeStats`).
    pub code_stats: Option<Rc<RefCell<CodeStats>>>,
    /// Finally indices with double push (Java
    /// `finallyIndicesWithDoublePush`).
    pub finally_indices_with_double_push: HashSet<i32>,
    /// In-get-loops flag (Java `inGetLoops`).
    pub in_get_loops: bool,
    /// Seen methods (Java `seenMethods`).
    pub seen_methods: HashSet<i32>,
    /// Bottom-stack setlocals by source-address key
    /// (Java `bottomSetLocals` identity set).
    pub bottom_set_locals: Rc<RefCell<Vec<usize>>>,
    /// Typed line-start instruction (Java
    /// `BaseLocalData.lineStartInstruction` narrowed
    /// to AVM2 instructions for `toSourceOutput`;
    /// the base dyn field mirrors it).
    pub line_start_avm2: Option<Rc<Avm2Instruction>>,
}

impl Default for Avm2LocalData {
    fn default() -> Self {
        Self::new()
    }
}

impl Avm2LocalData {
    /// Constructs empty AVM2 local data (Java default
    /// constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: BaseLocalDataBase::new(),
            is_static: false,
            class_index: -1,
            local_regs: Rc::new(RefCell::new(fast_hash_map())),
            scope_stack: Rc::new(RefCell::new(ScopeStack::new(true))),
            local_scope_stack: Rc::new(RefCell::new(ScopeStack::new(true))),
            method_body: None,
            call_stack: Vec::new(),
            abc: None,
            abc_index: None,
            local_reg_names: HashMap::new(),
            local_reg_types: Rc::new(RefCell::new(fast_hash_map())),
            fully_qualified_names: Vec::new(),
            parsed_exceptions: Vec::new(),
            parsed_exception_ids: Vec::new(),
            finally_jumps: Vec::new(),
            finally_jumps_to_finally_index: Vec::new(),
            finally_index_to_default_graph_part: HashMap::new(),
            ignored_switches: HashMap::new(),
            default_parts: HashMap::new(),
            switched_regs: fast_hash_map(),
            push_default_part: HashMap::new(),
            finally_kinds: fast_hash_map(),
            finally_throw_parts: HashMap::new(),
            finally_target_parts: HashMap::new(),
            finally_body_parts: HashMap::new(),
            default_ways: Vec::new(),
            script_index: -1,
            local_reg_assignment_ips: fast_hash_map(),
            ip: 0,
            code: None,
            this_has_default_to_primitive: false,
            set_local_pos_to_get_local_pos: Rc::new(RefCell::new(fast_hash_map())),
            code_stats: None,
            finally_indices_with_double_push: HashSet::new(),
            in_get_loops: false,
            seen_methods: HashSet::new(),
            bottom_set_locals: Rc::new(RefCell::new(Vec::new())),
            line_start_avm2: None,
        }
    }

    /// Typed line-start instruction (see field doc).
    #[must_use]
    pub fn line_start_instruction_typed(&self) -> Option<Rc<Avm2Instruction>> {
        self.line_start_avm2.clone()
    }

    /// Sets the typed line-start instruction, mirroring
    /// into the base dyn field (Java
    /// `lineStartInstruction` assignment).
    pub fn set_line_start_instruction_typed(&mut self, item: Option<Rc<Avm2Instruction>>) {
        self.base
            .set_line_start_instruction(item.clone().map(|ins| alloc_source_current(ins)));
        self.line_start_avm2 = item;
    }

    /// Getlocal positions using a setlocal position
    /// (Java `getSetLocalUsages`).
    #[must_use]
    pub fn get_set_local_usages(&self, set_local_pos: i32) -> FastHashSet<i32> {
        self.set_local_pos_to_get_local_pos
            .borrow()
            .get(&set_local_pos)
            .cloned()
            .unwrap_or_default()
    }

    /// Constant pool of the ABC (Java `getConstants`).
    #[must_use]
    pub fn get_constants(&self) -> Option<Rc<Avm2ConstantPool>> {
        self.abc
            .as_ref()
            .map(|abc| Rc::new(Avm2ConstantPool::new(abc.clone())))
    }

    /// Finally jump target for a source part (Java
    /// `finallyJumps.get`).
    #[must_use]
    pub fn finally_jump_target(&self, part: &GraphPartRef) -> Option<GraphPartRef> {
        self.finally_jumps
            .iter()
            .find(|(source, _)| part_eq(source, part))
            .map(|(_, target)| target.clone())
    }

    /// Records a finally jump (Java
    /// `finallyJumps.put`).
    pub fn put_finally_jump(&mut self, source: GraphPartRef, target: GraphPartRef) {
        if let Some(existing) = self
            .finally_jumps
            .iter_mut()
            .find(|(existing_source, _)| part_eq(existing_source, &source))
        {
            existing.1 = target;
        } else {
            self.finally_jumps.push((source, target));
        }
    }
}

impl BaseLocalData for Avm2LocalData {
    fn line_start_instruction(&self) -> Option<SourceId> {
        self.base.line_start_instruction()
    }

    fn set_line_start_instruction(&mut self, item: Option<SourceId>) {
        self.base.set_line_start_instruction(item);
    }

    fn second_pass_data(&self) -> Option<&SecondPassData> {
        self.base.second_pass_data()
    }

    fn second_pass_data_mut(&mut self) -> Option<&mut SecondPassData> {
        self.base.second_pass_data_mut()
    }

    fn swf_version(&self) -> i32 {
        self.base.swf_version()
    }

    fn used_deobfuscations(&self) -> &HashSet<String> {
        self.base.used_deobfuscations()
    }

    fn ir_local_data(&self) -> LocalDataParts {
        if let Some(abc) = &self.abc {
            let mut ld = LocalDataParts::create(
                self.script_index,
                &CreateInputs {
                    call_stack: self.call_stack.clone(),
                    abc,
                    local_reg_names: self.local_reg_names.clone(),
                    fully_qualified_names: self.fully_qualified_names.clone(),
                    seen_methods: self.seen_methods.clone(),
                    swf_version: self.base.swf_version(),
                    used_deobfuscations: self.base.used_deobfuscations().clone(),
                    class_index: self.class_index,
                },
            );
            install_shared_hooks(&mut ld.shared);
            ld
        } else {
            let mut ld = LocalDataParts::new();
            ld.state
                .used_deobfuscations
                .clone_from(self.base.used_deobfuscations());
            ld.shared.swf_version = self.base.swf_version();
            install_shared_hooks(&mut ld.shared);
            ld
        }
    }

    fn max_temp_index(&self) -> &Reference<i32> {
        self.base.max_temp_index()
    }

    fn gotos_used(&self) -> &Reference<bool> {
        self.base.gotos_used()
    }

    fn switch_cases(&self) -> &[Vec<GraphPartRef>] {
        self.base.switch_cases()
    }

    fn switch_breaks(&self) -> &[GraphPartRef] {
        self.base.switch_breaks()
    }

    fn add_switch_case(&mut self, cases: Vec<GraphPartRef>) {
        self.base.add_switch_case(cases);
    }

    fn add_switch_break(&mut self, break_part: Option<GraphPartRef>) {
        self.base.add_switch_break(break_part);
    }

    fn is_avm2_local_data(&self) -> bool {
        true
    }

    fn avm2_in_get_loops(&self) -> bool {
        self.in_get_loops
    }

    fn avm2_finally_throw_parts(&self) -> Vec<GraphPartRef> {
        self.finally_throw_parts.values().cloned().collect()
    }

    fn avm2_ignored_switches(&self) -> Vec<GraphPartRef> {
        self.ignored_switches.values().cloned().collect()
    }

    fn avm2_finally_jumps(&self) -> Vec<(GraphPartRef, GraphPartRef)> {
        self.finally_jumps.clone()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
