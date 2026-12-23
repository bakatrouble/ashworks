// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.BaseLocalData`.
//!
//! Java subclasses (`AVM2LocalData`, `ActionLocalData`, ...) add
//! fields; Rust models the base as the [`BaseLocalData`] trait plus
//! the concrete [`BaseLocalDataBase`] holding the base fields.
//! Subclass ports implement the trait and delegate (or embed a
//! `BaseLocalDataBase`). Fields are exposed with the Java names in
//! snake_case.

use std::collections::HashSet;

use crate::graph::action::Action;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::ir::Stmt;
use crate::graph::item_arena::SourceId;
use crate::graph::model::local_data::LocalDataParts;
use crate::graph::second_pass_data::SecondPassData;
use crate::helpers::reference::Reference;

/// Base local data (Java `BaseLocalData`).
pub trait BaseLocalData {
    /// Line start instruction (Java `lineStartInstruction`).
    fn line_start_instruction(&self) -> Option<SourceId>;
    /// Sets the line start instruction.
    fn set_line_start_instruction(&mut self, item: Option<SourceId>);
    /// Second pass data (Java `secondPassData`, null on first pass).
    fn second_pass_data(&self) -> Option<&SecondPassData>;
    /// Mutable second pass data.
    fn second_pass_data_mut(&mut self) -> Option<&mut SecondPassData>;
    /// SWF version, -1 when unknown (Java `swfVersion`).
    fn swf_version(&self) -> i32;
    /// Used deobfuscations (Java `usedDeobfuscations`).
    fn used_deobfuscations(&self) -> &HashSet<String>;

    /// IR conversion local data (step-7 flip): the
    /// `LocalData` for on-demand item→IR conversion
    /// during print. Default: fallback from the shared
    /// fields (mirrors the AS2 boundary construction);
    /// `Avm2LocalData` overrides with the full ABC-backed
    /// data (mirrors instruction-time construction).
    fn ir_local_data(&self) -> LocalDataParts {
        let mut ld = LocalDataParts::new();
        ld.state
            .used_deobfuscations
            .clone_from(self.used_deobfuscations());
        ld.shared.swf_version = self.swf_version();
        ld
    }
    /// Maximum temp index cell (Java `maxTempIndex`).
    fn max_temp_index(&self) -> &Reference<i32>;
    /// Whether goto statements were used (Java `gotosUsed`).
    fn gotos_used(&self) -> &Reference<bool>;
    /// Switch cases (Java `switchCases`).
    fn switch_cases(&self) -> &[Vec<GraphPartRef>];
    /// Switch breaks (Java `switchBreaks`).
    fn switch_breaks(&self) -> &[GraphPartRef];
    /// Appends a switch case list (Java `switchCases.add`).
    fn add_switch_case(&mut self, cases: Vec<GraphPartRef>);
    /// Appends a switch break (Java `switchBreaks.add`); a null
    /// break (Java may add null) is skipped here because the
    /// Rust list holds non-null parts (documented deviation).
    fn add_switch_break(&mut self, break_part: Option<GraphPartRef>);

    /// Concrete type as `Any` (supports Java downcasts
    /// such as `(AVM2LocalData) localData`).
    fn as_any(&self) -> &dyn std::any::Any;

    /// Concrete type as mutable `Any`.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;

    /// Translates stored wait-frame actions via nested
    /// graph translation (Java `translateWaitActions`
    /// tail): AS2 local data delegates to its installed
    /// wait hooks; other local data yields no body.
    fn translate_wait_actions(
        &self,
        skipped: &[Box<dyn Action>],
        version: i32,
        charset: &str,
        static_operation: i32,
        path: &str,
    ) -> Vec<Stmt> {
        match self
            .as_any()
            .downcast_ref::<crate::graph::action_local_data::ActionLocalData>()
        {
            Some(data) => data.translate_wait_actions_via_hooks(
                data,
                skipped,
                version,
                charset,
                static_operation,
                path,
            ),
            None => Vec::new(),
        }
    }

    /// Whether this is AVM2 local data (Java
    /// `localData instanceof AVM2LocalData`); the AVM2
    /// dialect overrides. Graph walks read the AVM2
    /// finally/switch registries through the hooks below
    /// instead of downcasting.
    fn is_avm2_local_data(&self) -> bool {
        false
    }
    /// In-get-loops flag (Java `AVM2LocalData.inGetLoops`).
    fn avm2_in_get_loops(&self) -> bool {
        false
    }
    /// Finally-throw part values (Java
    /// `AVM2LocalData.finallyThrowParts` values).
    fn avm2_finally_throw_parts(&self) -> Vec<GraphPartRef> {
        Vec::new()
    }
    /// Ignored-switch part values (Java
    /// `AVM2LocalData.ignoredSwitches` values).
    fn avm2_ignored_switches(&self) -> Vec<GraphPartRef> {
        Vec::new()
    }
    /// Finally jump part pairs (Java
    /// `AVM2LocalData.finallyJumps`).
    fn avm2_finally_jumps(&self) -> Vec<(GraphPartRef, GraphPartRef)> {
        Vec::new()
    }
}

/// Concrete base local data holding exactly the Java base fields.
#[derive(Debug)]
pub struct BaseLocalDataBase {
    line_start_instruction: Option<SourceId>,
    second_pass_data: Option<SecondPassData>,
    swf_version: i32,
    used_deobfuscations: HashSet<String>,
    max_temp_index: Reference<i32>,
    gotos_used: Reference<bool>,
    switch_cases: Vec<Vec<GraphPartRef>>,
    switch_breaks: Vec<GraphPartRef>,
}

impl Default for BaseLocalDataBase {
    fn default() -> Self {
        Self::new()
    }
}

impl BaseLocalDataBase {
    /// Constructs base local data with the Java defaults
    /// (`swfVersion = -1`, empty sets/lists, `maxTempIndex = 0`,
    /// `gotosUsed = false`, no second pass data).
    #[must_use]
    pub fn new() -> Self {
        Self {
            line_start_instruction: None,
            second_pass_data: None,
            swf_version: -1,
            used_deobfuscations: HashSet::new(),
            max_temp_index: Reference::new(0),
            gotos_used: Reference::new(false),
            switch_cases: Vec::new(),
            switch_breaks: Vec::new(),
        }
    }

    /// Sets the SWF version.
    pub fn set_swf_version(&mut self, version: i32) {
        self.swf_version = version;
    }

    /// Mutable used-deobfuscations set.
    pub fn used_deobfuscations_mut(&mut self) -> &mut HashSet<String> {
        &mut self.used_deobfuscations
    }

    /// Sets second pass data (or clears it with `None`).
    pub fn set_second_pass_data(&mut self, data: Option<SecondPassData>) {
        self.second_pass_data = data;
    }

    /// Mutable switch cases.
    pub fn switch_cases_mut(&mut self) -> &mut Vec<Vec<GraphPartRef>> {
        &mut self.switch_cases
    }

    /// Mutable switch breaks.
    pub fn switch_breaks_mut(&mut self) -> &mut Vec<GraphPartRef> {
        &mut self.switch_breaks
    }

    /// Copies base fields sharing the `Reference` cells
    /// (Java copy constructor shares `maxTempIndex` /
    /// `gotosUsed` reference objects and the switch
    /// lists).
    #[must_use]
    pub fn share_from(other: &BaseLocalDataBase) -> Self {
        Self {
            line_start_instruction: other.line_start_instruction,
            second_pass_data: other.second_pass_data.clone(),
            swf_version: other.swf_version,
            used_deobfuscations: other.used_deobfuscations.clone(),
            max_temp_index: other.max_temp_index.clone(),
            gotos_used: other.gotos_used.clone(),
            switch_cases: other.switch_cases.clone(),
            switch_breaks: other.switch_breaks.clone(),
        }
    }
}

impl BaseLocalData for BaseLocalDataBase {
    fn line_start_instruction(&self) -> Option<SourceId> {
        self.line_start_instruction
    }

    fn set_line_start_instruction(&mut self, item: Option<SourceId>) {
        self.line_start_instruction = item;
    }

    fn second_pass_data(&self) -> Option<&SecondPassData> {
        self.second_pass_data.as_ref()
    }

    fn second_pass_data_mut(&mut self) -> Option<&mut SecondPassData> {
        self.second_pass_data.as_mut()
    }

    fn swf_version(&self) -> i32 {
        self.swf_version
    }

    fn used_deobfuscations(&self) -> &HashSet<String> {
        &self.used_deobfuscations
    }

    fn max_temp_index(&self) -> &Reference<i32> {
        &self.max_temp_index
    }

    fn gotos_used(&self) -> &Reference<bool> {
        &self.gotos_used
    }

    fn switch_cases(&self) -> &[Vec<GraphPartRef>] {
        &self.switch_cases
    }

    fn switch_breaks(&self) -> &[GraphPartRef] {
        &self.switch_breaks
    }
    fn add_switch_case(&mut self, cases: Vec<GraphPartRef>) {
        self.switch_cases.push(cases);
    }

    fn add_switch_break(&mut self, break_part: Option<GraphPartRef>) {
        if let Some(part) = break_part {
            self.switch_breaks.push(part);
        }
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
