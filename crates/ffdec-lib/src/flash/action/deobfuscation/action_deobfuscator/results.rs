// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ExecutionResult` (Java
//! `ActionDeobfuscator.ExecutionResult` inner
//! class): the captured outcome of an
//! `executeActions` interpreter run — stop item,
//! stack/variable snapshots, skipped-instruction
//! bounds, and loop-entry captures.
//!
//! Documented deviations: `item` is a
//! `FastActionList` arena index (Java
//! `ActionItem` reference); `constantPool` stores
//! the pool strings snapshot (Java holds the
//! `ActionConstantPool` action); `resultValue`
//! is `Option` (`None` = Java `null`).

use std::collections::HashSet;

use crate::flash::action::local_data_area::ScriptValue;

/// Captured interpreter outcome (Java
/// `ExecutionResult`).
#[derive(Debug, Clone, Default)]
pub struct ExecutionResult {
    /// Stop item arena index (Java `item`).
    pub item: Option<usize>,
    /// Executed instruction count (Java
    /// `instructionsProcessed`).
    pub instructions_processed: i32,
    /// Minimum skipped count (Java
    /// `minSkippedInstructions`).
    pub min_skipped_instructions: i32,
    /// Maximum skipped count (Java
    /// `maxSkippedInstructions`).
    pub max_skipped_instructions: i32,
    /// Stack snapshot bottom-to-top (Java
    /// `stack`).
    pub stack: Vec<ScriptValue>,
    /// Return value (Java `resultValue`).
    pub result_value: Option<ScriptValue>,
    /// Constant pool strings at capture (Java
    /// `constantPool`).
    pub constant_pool: Option<Vec<String>>,
    /// Variable assignments in order (Java
    /// `variables`, a `LinkedHashMap`).
    pub variables: Vec<(String, ScriptValue)>,
    /// Names defined via `DefineLocal` (Java
    /// `defines`).
    pub defines: HashSet<String>,
    /// Stack-only prefix fallback (Java
    /// `stackOnlyResult`).
    pub stack_only_result: Option<Box<ExecutionResult>>,
    /// Trailing-entry fallback (Java
    /// `trailingResult`).
    pub trailing_result: Option<Box<ExecutionResult>>,
    /// Loop-entry captures (Java `loopEntries`).
    pub loop_entries: Vec<ExecutionResult>,
}

impl ExecutionResult {
    /// Resets the capture (Java `clear`).
    pub fn clear(&mut self) {
        self.item = None;
        self.instructions_processed = 0;
        self.min_skipped_instructions = 0;
        self.max_skipped_instructions = 0;
        self.stack.clear();
        self.result_value = None;
        self.constant_pool = None;
        self.variables.clear();
        self.defines.clear();
        self.stack_only_result = None;
        self.trailing_result = None;
        self.loop_entries.clear();
    }
}

use crate::flash::action::local_data_area::LocalDataArea;

/// Captures the current interpreter state (Java
/// `captureExecutionResult`).
#[allow(
    clippy::too_many_arguments,
    reason = "Java capture arity mirrors the upstream signature"
)]
pub(super) fn capture_execution_result(
    item: usize,
    local_data: &LocalDataArea,
    result: &mut ExecutionResult,
    instructions_processed: i32,
    min_skipped: i32,
    max_skipped: i32,
    constant_pool: Option<&[String]>,
) {
    if result.item.is_some()
        && result.variables.is_empty()
        && !local_data.local_variables.is_empty()
    {
        // Keep the last stack-only prefix if emitting
        // the later assignments would make the
        // replacement larger (Java comment).
        let stack_only = ExecutionResult {
            item: result.item,
            instructions_processed: result.instructions_processed,
            min_skipped_instructions: result.min_skipped_instructions,
            max_skipped_instructions: result.max_skipped_instructions,
            constant_pool: result.constant_pool.clone(),
            stack: result.stack.clone(),
            ..Default::default()
        };
        result.stack_only_result = Some(Box::new(stack_only));
    }
    result.item = Some(item);
    result.instructions_processed = instructions_processed;
    result.min_skipped_instructions = min_skipped;
    result.max_skipped_instructions = max_skipped;
    result.constant_pool = constant_pool.map(<[String]>::to_vec);
    result.variables.clone_from(&local_data.local_variables);
    result.stack = local_data.stack.items().to_vec();
}
