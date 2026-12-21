// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.graph.AVM2GraphSource`.
//! The Java `AVM2Code` reference ports as a shared
//! `Rc<RefCell<Avm2Code>>` cell (Java mutates it
//! through the alias in `toSourceOutput`). The
//! `lineStartInstruction` threading keeps a typed
//! `Rc<Avm2Instruction>` handle on `Avm2LocalData`
//! alongside the base `Rc<dyn GraphSourceItem>`
//! (documented; the trait object cannot downcast
//! back). `insToString` renders via
//! `AVM2Instruction.toStringNoAddress`. The upstream
//! `adr2pos(adr, nearest)` ignoring its `nearest`
//! parameter (always `true`) is preserved.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::avm2_code::to_source_output::ToSourceParams;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph::Graph;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_part_change_exception::GraphPartChangeException;
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::ItemId;
use crate::graph::translate_stack::TranslateStack;

/// AVM2 graph source (Java `AVM2GraphSource`).
pub struct Avm2GraphSource {
    /// AVM2 code, shared (Java `code`).
    pub code: Rc<RefCell<Avm2Code>>,
    /// Is static (Java `isStatic`).
    pub is_static: bool,
    /// Class index (Java `classIndex`).
    pub class_index: i32,
    /// Script index (Java `scriptIndex`).
    pub script_index: i32,
    /// Local registers, shared (Java `localRegs`).
    pub local_regs:
        Rc<RefCell<crate::graph::fast_hasher::FastHashMap<i32, std::rc::Rc<dyn GraphTargetItem>>>>,
    /// ABC (Java `abc`).
    pub abc: Rc<Abc>,
    /// Method body (Java `body`).
    pub body: Option<Rc<MethodBody>>,
    /// Local register names (Java `localRegNames`).
    pub local_reg_names: HashMap<i32, String>,
    /// Fully qualified names (Java
    /// `fullyQualifiedNames`).
    pub fully_qualified_names: Vec<DottedChain>,
    /// Local register assignment ips, shared (Java
    /// `localRegAssignmentIps`).
    pub local_reg_assignment_ips: Rc<RefCell<crate::graph::fast_hasher::FastHashMap<i32, i32>>>,
    /// Graph start IP (Java `GraphSource.startIp`).
    start_ip: Cell<i32>,
    /// Immutable snapshot handed to `InsTranslateCtx.code`
    /// (Java shares the live code object). The instruction
    /// list is not mutated during graph translation
    /// (deobfuscation edits happen before source creation),
    /// so one clone at construction replaces a whole-code
    /// clone per part.
    code_snapshot: Rc<Avm2Code>,
}

impl Avm2GraphSource {
    /// Constructs the source (Java constructor; runs
    /// `calculateDebugFileLine` on the code).
    #[must_use]
    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors the 10-argument Java AVM2GraphSource constructor"
    )]
    pub fn new(
        code: Rc<RefCell<Avm2Code>>,
        is_static: bool,
        script_index: i32,
        class_index: i32,
        local_regs: Rc<
            RefCell<crate::graph::fast_hasher::FastHashMap<i32, std::rc::Rc<dyn GraphTargetItem>>>,
        >,
        abc: Rc<Abc>,
        body: Option<Rc<MethodBody>>,
        local_reg_names: HashMap<i32, String>,
        fully_qualified_names: Vec<DottedChain>,
        local_reg_assignment_ips: Rc<RefCell<crate::graph::fast_hasher::FastHashMap<i32, i32>>>,
    ) -> Self {
        code.borrow_mut().calculate_debug_file_line(&abc);
        let code_snapshot = Rc::new(code.borrow().clone());
        Self {
            code,
            code_snapshot,
            is_static,
            class_index,
            script_index,
            local_regs,
            abc,
            body,
            local_reg_names,
            fully_qualified_names,
            local_reg_assignment_ips,
            start_ip: Cell::new(0),
        }
    }

    /// The AVM2 code (Java `getCode`).
    #[must_use]
    pub fn get_code(&self) -> Rc<RefCell<Avm2Code>> {
        self.code.clone()
    }
}

impl GraphSource for Avm2GraphSource {
    fn start_ip(&self) -> i32 {
        self.start_ip.get()
    }

    fn set_start_ip(&mut self, ip: i32) {
        self.start_ip.set(ip);
    }

    fn size(&self) -> i32 {
        i32::try_from(self.code.borrow().code.len()).unwrap_or(i32::MAX)
    }

    fn get(&self, pos: i32) -> crate::graph::item_arena::SourceId {
        let borrowed = self.code.borrow();
        let index = usize::try_from(pos).unwrap_or(0);
        match borrowed.code.get(index) {
            Some(ins) => crate::graph::unit_arena::alloc_source_current(Rc::new(ins.clone())),
            // Java throws IndexOutOfBoundsException here.
            None => panic!("graph source position {pos} out of range"),
        }
    }

    fn try_get(
        &self,
        pos: i32,
    ) -> Result<crate::graph::item_arena::SourceId, crate::graph::graph_source::GraphSourceError>
    {
        let borrowed = self.code.borrow();
        let index = usize::try_from(pos).map_err(|_| {
            crate::graph::graph_source::GraphSourceError::PositionOutOfRange { pos }
        })?;
        match borrowed.code.get(index) {
            Some(ins) => Ok(crate::graph::unit_arena::alloc_source_current(Rc::new(
                ins.clone(),
            ))),
            None => Err(crate::graph::graph_source::GraphSourceError::PositionOutOfRange { pos }),
        }
    }

    fn is_empty(&self) -> bool {
        self.code.borrow().code.is_empty()
    }

    fn get_important_addresses(&self) -> HashSet<i64> {
        self.code
            .borrow()
            .get_important_offsets(self.body.as_deref(), false)
    }

    fn ins_to_string(&self, pos: i32) -> String {
        let borrowed = self.code.borrow();
        let index = usize::try_from(pos).unwrap_or(usize::MAX);
        match borrowed.code.get(index) {
            Some(ins) => {
                let constants = crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool::new(
                    self.abc.clone(),
                );
                ins.to_string_no_address(&constants, &self.fully_qualified_names)
            }
            None => String::new(),
        }
    }

    fn adr2pos(&self, adr: i64) -> i32 {
        self.code.borrow().adr2pos(adr).unwrap_or(-1)
    }

    fn adr2pos_nearest(&self, adr: i64, _nearest: bool) -> i32 {
        // Upstream ignores the parameter (always true).
        self.code.borrow().adr2pos_nearest(adr, true).unwrap_or(-1)
    }

    fn pos2adr(&self, pos: i32) -> i64 {
        self.code.borrow().pos2adr(pos)
    }

    fn translate_part(
        &self,
        output: &mut Vec<ItemId>,
        _graph: &Graph,
        _part: &GraphPartRef,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        stack: &mut TranslateStack,
        start: i32,
        end: i32,
        _static_operation: i32,
        path: Option<&str>,
    ) -> Result<(), GraphPartChangeException> {
        let mut borrowed = local_data.borrow_mut();
        let Some(avm2_data) = borrowed.as_any_mut().downcast_mut::<Avm2LocalData>() else {
            // Java would throw ClassCastException.
            return Ok(());
        };
        let start_usize = usize::try_from(start).unwrap_or(0);
        let end_usize = usize::try_from(end).unwrap_or(0);
        let mut line_start = avm2_data.line_start_instruction_typed();
        let mut local_regs = avm2_data.local_regs.borrow_mut();
        let mut scope_stack = avm2_data.scope_stack.borrow_mut();
        let mut local_scope_stack = avm2_data.local_scope_stack.borrow_mut();
        let mut local_reg_types = avm2_data.local_reg_types.borrow_mut();
        let mut assignment_ips = avm2_data.local_reg_assignment_ips.clone();
        let mut max_temp = avm2_data.base.max_temp_index().get_val();
        let mut params = ToSourceParams {
            max_temp_index: &mut max_temp,
            output,
            swf_version: avm2_data.swf_version(),
            call_stack: avm2_data.call_stack.clone(),
            set_local_pos_to_get_local_pos: avm2_data.set_local_pos_to_get_local_pos.clone(),
            this_has_default_to_primitive: avm2_data.this_has_default_to_primitive,
            line_start_item: &mut line_start,
            path: path.unwrap_or_default(),
            is_static: self.is_static,
            script_index: self.script_index,
            class_index: self.class_index,
            local_regs: &mut local_regs,
            stack,
            scope_stack: &mut scope_stack,
            local_scope_stack: &mut local_scope_stack,
            abc: self.abc.clone(),
            body: self.body.clone(),
            start: start_usize,
            end: end_usize,
            local_reg_names: self.local_reg_names.clone(),
            local_reg_types: &mut local_reg_types,
            fully_qualified_names: self.fully_qualified_names.clone(),
            visited: None,
            local_reg_assignment_ips: &mut assignment_ips,
            bottom_stack_set_locals: avm2_data.bottom_set_locals.clone(),
            used_deobfuscations: avm2_data.used_deobfuscations().clone(),
            code_snapshot: self.code_snapshot.clone(),
            seen_methods: avm2_data.seen_methods.clone(),
        };
        let result = self.code.borrow_mut().to_source_output(&mut params);
        drop(local_regs);
        drop(scope_stack);
        drop(local_scope_stack);
        drop(local_reg_types);
        avm2_data.base.max_temp_index().set_val(max_temp);
        avm2_data.set_line_start_instruction_typed(line_start);
        avm2_data.local_reg_assignment_ips = assignment_ips;
        match result {
            Ok(()) => Ok(()),
            // Java ConvertException is a RuntimeException
            // propagating unchecked out of translatePart;
            // the port panics (documented deviation).
            Err(error) => panic!("ConvertException: {} (line {})", error.message, error.line),
        }
    }
}
