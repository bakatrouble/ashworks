// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.ActionLocalData`:
//! base fields via [`BaseLocalDataBase`], AS2 registries
//! below.
//!
//! Documented deviations:
//! - Java shares the three registry maps by reference
//!   with `ActionGraphSource`; the port shares
//!   `Rc<RefCell<...>>` cells for `regNames`,
//!   `variables` and `functions` to keep that aliasing.

use std::any::Any;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::graph::base_local_data::{BaseLocalData, BaseLocalDataBase};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::second_pass_data::SecondPassData;

use crate::graph::action_second_pass::ActionSecondPassData;
use crate::graph::as2_trait::Trait;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
use crate::helpers::reference::Reference;

/// Shared register-name map (Java `regNames`).
pub type RegNames = Rc<RefCell<HashMap<i32, String>>>;
/// Shared variable map (Java `variables`).
pub type ActionVariables = Rc<RefCell<HashMap<String, ItemId>>>;
/// Shared function map (Java `functions`).
pub type ActionFunctions = Rc<RefCell<HashMap<String, ItemId>>>;
/// Uninitialized class traits by class/member name
/// (Java `uninitializedClassTraits`).
pub type UninitializedClassTraits = HashMap<String, HashMap<String, Rc<dyn Trait>>>;

/// AS2 local data (Java `ActionLocalData`).
pub struct ActionLocalData {
    /// Base fields (Java `BaseLocalData` superclass).
    pub base: BaseLocalDataBase,
    /// Uninitialized class traits (Java
    /// `uninitializedClassTraits`).
    pub uninitialized_class_traits: UninitializedClassTraits,
    /// Register names (Java `regNames`).
    pub reg_names: RegNames,
    /// Variables (Java `variables`).
    pub variables: ActionVariables,
    /// Functions (Java `functions`).
    pub functions: ActionFunctions,
    /// Line-start action (Java `lineStartAction`).
    pub line_start_action: Option<SourceId>,
    /// Inside a DoInitAction script (Java
    /// `insideDoInitAction`).
    pub inside_do_init_action: bool,
    /// AS1/2 switch second-pass payload (Java
    /// `ActionSecondPassData` carried on the base
    /// `secondPassData` reference; kept beside the
    /// base payload, synced by `translateViaGraph`).
    pub action_second_pass_data: Option<ActionSecondPassData>,
    /// Wait-translation hooks installed by the flash
    /// driver (Java `translateWaitActions` tail).
    pub wait_hooks: Option<Rc<dyn WaitTranslateHooks>>,
}

/// Dialect-side wait-action translation (Java
/// `ActionGraph.translateWaitActions`).
pub trait WaitTranslateHooks: std::fmt::Debug {
    /// Translates stored skipped wait actions via nested
    /// graph translation.
    fn translate_wait_actions(
        &self,
        local_data: &dyn BaseLocalData,
        skipped: &[Box<dyn crate::graph::action::Action>],
        version: i32,
        charset: &str,
        static_operation: i32,
        path: &str,
    ) -> Vec<crate::graph::ir::Stmt>;
}

impl std::fmt::Debug for ActionLocalData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ActionLocalData")
            .field("reg_names_count", &self.reg_names.borrow().len())
            .field("variables_count", &self.variables.borrow().len())
            .field("functions_count", &self.functions.borrow().len())
            .field("inside_do_init_action", &self.inside_do_init_action)
            .field("has_line_start_action", &self.line_start_action.is_some())
            .finish_non_exhaustive()
    }
}

fn base_with(
    second_pass_data: Option<SecondPassData>,
    used_deobfuscations: HashSet<String>,
    switch_cases: Vec<Vec<GraphPartRef>>,
    switch_breaks: Vec<GraphPartRef>,
) -> BaseLocalDataBase {
    let mut base = BaseLocalDataBase::new();
    base.set_second_pass_data(second_pass_data);
    *base.used_deobfuscations_mut() = used_deobfuscations;
    *base.switch_cases_mut() = switch_cases;
    *base.switch_breaks_mut() = switch_breaks;
    base
}

/// Read-only inputs of [`new_with_all`].
pub struct NewWithAllInputs {
    pub second_pass_data: Option<SecondPassData>,
    pub inside_do_init_action: bool,
    pub reg_names: RegNames,
    pub variables: ActionVariables,
    pub functions: ActionFunctions,
    pub uninitialized_class_traits: UninitializedClassTraits,
    pub used_deobfuscations: HashSet<String>,
    pub switch_cases: Vec<Vec<GraphPartRef>>,
}

impl ActionLocalData {
    /// Constructs with fresh registries (Java first
    /// constructor).
    #[must_use]
    pub fn new(
        second_pass_data: Option<SecondPassData>,
        inside_do_init_action: bool,
        uninitialized_class_traits: UninitializedClassTraits,
        used_deobfuscations: HashSet<String>,
        switch_cases: Vec<Vec<GraphPartRef>>,
        switch_breaks: Vec<GraphPartRef>,
    ) -> Self {
        Self {
            base: base_with(
                second_pass_data,
                used_deobfuscations,
                switch_cases,
                switch_breaks,
            ),
            uninitialized_class_traits,
            reg_names: Rc::new(RefCell::new(HashMap::new())),
            variables: Rc::new(RefCell::new(HashMap::new())),
            functions: Rc::new(RefCell::new(HashMap::new())),
            line_start_action: None,
            inside_do_init_action,
            action_second_pass_data: None,
            wait_hooks: None,
        }
    }

    /// Constructs sharing register names (Java second
    /// constructor).
    #[must_use]
    pub fn new_with_reg_names(
        second_pass_data: Option<SecondPassData>,
        inside_do_init_action: bool,
        reg_names: RegNames,
        uninitialized_class_traits: UninitializedClassTraits,
        used_deobfuscations: HashSet<String>,
        switch_cases: Vec<Vec<GraphPartRef>>,
        switch_breaks: Vec<GraphPartRef>,
    ) -> Self {
        Self {
            base: base_with(
                second_pass_data,
                used_deobfuscations,
                switch_cases,
                switch_breaks,
            ),
            uninitialized_class_traits,
            reg_names,
            variables: Rc::new(RefCell::new(HashMap::new())),
            functions: Rc::new(RefCell::new(HashMap::new())),
            line_start_action: None,
            inside_do_init_action,
            action_second_pass_data: None,
            wait_hooks: None,
        }
    }

    /// Constructs sharing all registries (Java third
    /// constructor).
    #[must_use]
    pub fn new_with_all(switch_breaks: Vec<GraphPartRef>, inputs: &NewWithAllInputs) -> Self {
        let second_pass_data = inputs.second_pass_data.clone();
        let inside_do_init_action = inputs.inside_do_init_action;
        let reg_names = inputs.reg_names.clone();
        let variables = inputs.variables.clone();
        let functions = inputs.functions.clone();
        let uninitialized_class_traits = inputs.uninitialized_class_traits.clone();
        let used_deobfuscations = inputs.used_deobfuscations.clone();
        let switch_cases = inputs.switch_cases.clone();

        Self {
            base: base_with(
                second_pass_data,
                used_deobfuscations,
                switch_cases,
                switch_breaks,
            ),
            uninitialized_class_traits,
            reg_names,
            variables,
            functions,
            line_start_action: None,
            inside_do_init_action,
            action_second_pass_data: None,
            wait_hooks: None,
        }
    }

    /// Wait-action translation through the installed
    /// hooks (empty body when uninstalled).
    pub fn translate_wait_actions_via_hooks(
        &self,
        local_data: &dyn BaseLocalData,
        skipped: &[Box<dyn crate::graph::action::Action>],
        version: i32,
        charset: &str,
        static_operation: i32,
        path: &str,
    ) -> Vec<crate::graph::ir::Stmt> {
        match &self.wait_hooks {
            Some(hooks) => hooks.translate_wait_actions(
                local_data,
                skipped,
                version,
                charset,
                static_operation,
                path,
            ),
            None => Vec::new(),
        }
    }
}

impl BaseLocalData for ActionLocalData {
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

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
