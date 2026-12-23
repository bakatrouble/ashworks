// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.abc.avm2.LocalDataArea`:
//! AVM2 method execution state. Java stacks hold `Object`;
//! the port holds the crate's `EcmaValue` stand-in (see
//! `flash::EcmaValue`).

use std::collections::HashMap;

use ffdec_graph::eval_value::EcmaValue;

use super::avm2_runtime::Avm2Runtime;
use super::avm2_runtime_info::Avm2RuntimeInfo;

/// Local data area (Java `LocalDataArea`).
#[derive(Debug)]
pub struct LocalDataArea {
    /// Method name (Java `methodName`).
    pub method_name: Option<String>,
    /// Operand stack (Java `operandStack`).
    pub operand_stack: Vec<EcmaValue>,
    /// Scope stack (Java `scopeStack`).
    pub scope_stack: Vec<EcmaValue>,
    /// Local registers (Java `localRegisters`).
    pub local_registers: HashMap<i32, EcmaValue>,
    /// Jump offset (Java `jump`).
    pub jump: Option<i64>,
    /// Return value (Java `returnValue`).
    pub return_value: Option<EcmaValue>,
    /// Runtime info (Java `runtimeInfo`).
    pub runtime_info: Option<Avm2RuntimeInfo>,
    domain_memory: Option<Vec<u8>>,
}

impl Default for LocalDataArea {
    fn default() -> Self {
        Self::new()
    }
}

impl LocalDataArea {
    /// Constructs an empty area (Java constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            method_name: None,
            operand_stack: Vec::new(),
            scope_stack: Vec::new(),
            local_registers: HashMap::new(),
            jump: None,
            return_value: None,
            runtime_info: None,
            domain_memory: None,
        }
    }

    /// Domain memory, lazily 1024 zero bytes (Java
    /// `getDomainMemory`).
    pub fn get_domain_memory(&mut self) -> &mut Vec<u8> {
        self.domain_memory.get_or_insert_with(|| vec![0u8; 1024])
    }

    /// Runtime kind (Java `getRuntime`).
    #[must_use]
    pub fn get_runtime(&self) -> Avm2Runtime {
        self.runtime_info
            .as_ref()
            .map_or(Avm2Runtime::Unknown, |info| info.runtime)
    }

    /// Debug flag (Java `isDebug`).
    #[must_use]
    pub fn is_debug(&self) -> bool {
        self.runtime_info.as_ref().is_some_and(|info| info.debug)
    }

    /// Clears stacks/registers/jump/return (Java `clear`).
    pub fn clear(&mut self) {
        self.operand_stack.clear();
        self.scope_stack.clear();
        self.local_registers.clear();
        self.jump = None;
        self.return_value = None;
    }
}
