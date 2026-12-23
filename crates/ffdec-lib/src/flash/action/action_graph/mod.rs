// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `ActionGraph` (AS1/2 graph): the `Graph`
//! subclass hooks/state for action code, mirroring
//! the `AVM2Graph` shape (state struct installed as
//! the `GraphHooks` object).
//!
//! Documented deviations:
//! - `ActionScript2ClassDetector` (DoInitAction class
//!   detection in `translate`) is deferred with the
//!   AS2 class-model slice; the post-detection
//!   push promotion still runs.
//! - `maxTempIndex` is mirrored into the hooks state
//!   at translation start (AllocateFrameLoadedFlag
//!   names stay unique via the reserved-name set;
//!   the counter is not written back into the local
//!   data cell).
//! - Register-usage read identity compares by
//!   action address (port actions are cloned at
//!   boundaries), as elsewhere.

pub mod before_loops;
pub mod check_hook;
pub mod container;
pub mod frame_loaded;
pub mod hooks;
pub mod make_commands;
pub mod parts_to_tree;
pub mod registers_up;
pub mod second_pass;
pub(super) mod second_pass_chain;
pub mod short_circuit;
pub mod tell_target;
pub mod translate;
pub mod wait_actions;

use crate::flash::action::action_graph_source::ActionGraphSourceInputs;
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use crate::graph::graph::GraphContext;
use crate::graph::graph::print_state::format_address;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source::GraphSource;

use super::action_graph_source::{
    ActionGraphSource, SharedActionItems, SharedActions, SharedRegNames,
};
use super::action_graph_target_dialect::ActionGraphTargetDialect;
use super::action_list::adr2ip;
use super::action_local_data::UninitializedClassTraits;
use super::action_register_usage::ActionRegisterUsage;
use super::action_second_pass::ActionSecondPassData;
use super::swf5::field::ActionDefineFunction;
use super::swf7::field::ActionDefineFunction2;
use crate::graph::graph::hooks_trait::GraphHooks;
use crate::graph::graph::new_graph_context_with_hooks;

/// AS1/2 graph hooks/state (Java `ActionGraph extends
/// Graph`; the port's `Graph` carries this as its
/// `GraphHooks` object).
pub struct ActionGraph {
    /// Graph source (Java `code` narrowed).
    pub source: Rc<ActionGraphSource>,
    /// Needs uninitialized class fields detection
    /// (Java constructor arg).
    pub needs_uninitialized_class_fields_detection: bool,
    /// Uninitialized class traits (Java
    /// `uninitializedClassTraits`).
    pub uninitialized_class_traits: Rc<RefCell<UninitializedClassTraits>>,
    /// Inside DoInitAction (Java `insideDoInitAction`).
    pub inside_do_init_action: bool,
    /// Inside a function (Java `insideFunction`).
    pub inside_function: bool,
    /// With/try sections share the operand stack
    /// (Java `sharesOperandStack`).
    pub shares_operand_stack: RefCell<bool>,
    labels_of_removed_gotos: RefCell<HashSet<String>>,
    register_usage: RefCell<Option<Rc<ActionRegisterUsage>>>,
    max_temp_index: RefCell<i32>,
    frame_loaded_scope: RefCell<Option<Vec<crate::ir::Stmt>>>,
    frame_loaded_reserved_names: RefCell<Option<HashSet<String>>>,
    recursive_function_entries: RefCell<Vec<GraphPartRef>>,
    prepared_second_pass: RefCell<Option<ActionSecondPassData>>,
}

impl std::fmt::Debug for ActionGraph {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ActionGraph")
            .field("inside_do_init_action", &self.inside_do_init_action)
            .field("inside_function", &self.inside_function)
            .field(
                "has_register_usage",
                &self.register_usage.borrow().is_some(),
            )
            .finish_non_exhaustive()
    }
}

/// Read-only inputs of [`make_graph`].
pub struct MakeGraphInputs<'a> {
    pub needs_uninitialized_class_fields_detection: bool,
    pub uninitialized_class_traits: UninitializedClassTraits,
    pub path: &'a str,
    pub inside_do_init_action: bool,
    pub inside_function: bool,
    pub code: SharedActions,
    pub register_names: SharedRegNames,
    pub variables: SharedActionItems,
}

impl ActionGraph {
    /// Builds the graph (Java constructor): source +
    /// hooks installed.
    #[must_use]
    pub fn make_graph(
        functions: SharedActionItems,
        version: i32,
        charset: &str,
        start_ip: i32,
        inputs: &MakeGraphInputs<'_>,
    ) -> (GraphContext, Rc<Self>) {
        let needs_uninitialized_class_fields_detection =
            inputs.needs_uninitialized_class_fields_detection;
        let uninitialized_class_traits = inputs.uninitialized_class_traits.clone();
        let path = inputs.path;
        let inside_do_init_action = inputs.inside_do_init_action;
        let inside_function = inputs.inside_function;
        let code = inputs.code.clone();
        let register_names = inputs.register_names.clone();
        let variables = inputs.variables.clone();

        let source = Rc::new(ActionGraphSource::new(
            start_ip,
            &ActionGraphSourceInputs {
                path,
                inside_do_init_action,
                actions: code,
                version,
                register_names,
                variables,
                functions,
                charset,
            },
        ));
        let state = Rc::new(Self {
            source: source.clone(),
            needs_uninitialized_class_fields_detection,
            uninitialized_class_traits: Rc::new(RefCell::new(uninitialized_class_traits)),
            inside_do_init_action,
            inside_function,
            shares_operand_stack: RefCell::new(false),
            labels_of_removed_gotos: RefCell::new(HashSet::new()),
            register_usage: RefCell::new(None),
            max_temp_index: RefCell::new(0),
            frame_loaded_scope: RefCell::new(None),
            frame_loaded_reserved_names: RefCell::new(None),
            recursive_function_entries: RefCell::new(Vec::new()),
            prepared_second_pass: RefCell::new(None),
        });
        let hooks: Rc<dyn GraphHooks> = state.clone();
        let graph = new_graph_context_with_hooks(
            Some(ActionGraphTargetDialect::instance()),
            Some(source as Rc<dyn GraphSource>),
            Vec::new(),
            start_ip,
            hooks,
        );
        (graph, state)
    }

    /// Whether uninitialized-class-fields detection
    /// is needed (Java `doesNeedUninitializedClassFieldsDetection`).
    #[must_use]
    pub fn does_need_uninitialized_class_fields_detection(&self) -> bool {
        self.needs_uninitialized_class_fields_detection
    }

    /// Uninitialized class traits (Java
    /// `getUninitializedClassTraits`).
    #[must_use]
    pub fn get_uninitialized_class_traits(&self) -> UninitializedClassTraits {
        self.uninitialized_class_traits.borrow().clone()
    }

    /// Inside DoInitAction (Java `isInsideDoInitAction`).
    #[must_use]
    pub fn is_inside_do_init_action(&self) -> bool {
        self.inside_do_init_action
    }

    /// Register usage (Java `getRegisterUsage`).
    #[must_use]
    pub fn get_register_usage(&self) -> Option<Rc<ActionRegisterUsage>> {
        self.register_usage.borrow().clone()
    }

    /// Installs register usage (Java field write in
    /// `translateViaGraphOnce`).
    pub fn set_register_usage(&self, usage: Option<Rc<ActionRegisterUsage>>) {
        *self.register_usage.borrow_mut() = usage;
    }

    /// Seeds the mirrored max-temp counter (Java
    /// `translate` reads `localData.maxTempIndex`).
    pub fn seed_max_temp_index(&self, value: i32) {
        *self.max_temp_index.borrow_mut() = value;
    }

    /// Next frame-loaded temp flag name (Java
    /// `allocateFrameLoadedFlag`).
    pub fn allocate_frame_loaded_flag(&self) -> String {
        if self.frame_loaded_reserved_names.borrow().is_none() {
            let mut reserved: HashSet<String> = HashSet::new();
            if let Some(scope) = self.frame_loaded_scope.borrow().as_ref() {
                frame_loaded::collect_direct_strings_stmt(scope, &mut reserved);
            }
            *self.frame_loaded_reserved_names.borrow_mut() = Some(reserved);
        }
        loop {
            let mut counter = self.max_temp_index.borrow_mut();
            *counter += 1;
            let name = format!("_temp_{counter}");
            drop(counter);
            let mut reserved = self.frame_loaded_reserved_names.borrow_mut();
            if let Some(set) = reserved.as_mut()
                && set.insert(name.clone())
            {
                return name;
            }
        }
    }

    /// Records the frame-loaded scope output (Java
    /// `finalProcessStack` field write).
    pub fn set_frame_loaded_scope(&self, output: Vec<crate::ir::Stmt>) {
        *self.frame_loaded_scope.borrow_mut() = Some(output);
    }

    /// Whether a part is a recursive function entry
    /// (Java `recursiveFunctionEntries`).
    pub fn is_recursive_function_entry(&self, part: &GraphPartRef) -> bool {
        self.recursive_function_entries
            .borrow()
            .iter()
            .any(|candidate| Rc::ptr_eq(candidate, part))
    }

    /// Adds a recursive function entry; returns true
    /// when newly added (Java `Set.add`).
    pub fn add_recursive_function_entry(&self, part: &GraphPartRef) -> bool {
        let mut entries = self.recursive_function_entries.borrow_mut();
        if entries.iter().any(|candidate| Rc::ptr_eq(candidate, part)) {
            false
        } else {
            entries.push(part.clone());
            true
        }
    }

    /// Labels of removed gotos (Java
    /// `labelsOfRemovedGotos`).
    pub fn labels_of_removed_gotos(&self) -> RefCellGuardLabels<'_> {
        RefCellGuardLabels(self.labels_of_removed_gotos.borrow_mut())
    }

    /// Stashes prepared second-pass data (Java
    /// `prepareSecondPass` return payload, carried
    /// beside the base `SecondPassData`).
    pub fn stash_prepared_second_pass(&self, data: ActionSecondPassData) {
        *self.prepared_second_pass.borrow_mut() = Some(data);
    }

    /// Takes stashed prepared second-pass data.
    pub fn take_prepared_second_pass(&self) -> Option<ActionSecondPassData> {
        self.prepared_second_pass.borrow_mut().take()
    }

    /// Sub-graphs for function containers (Java
    /// `getSubGraphs`).
    #[must_use]
    pub fn build_sub_graphs(&self) -> Vec<(String, GraphContext)> {
        let mut ret: Vec<(String, GraphContext)> = Vec::new();
        let complete = self.source.get_complete_actions();
        let charset = self.source.get_charset().to_string();
        let version = self.source.version;
        let actions = self.source.get_actions();
        let borrowed_actions = actions.borrow();
        let borrowed_complete = complete.borrow();
        for (index, action) in borrowed_actions.iter().enumerate() {
            let ip = i32::try_from(index).unwrap_or(i32::MAX);
            let any = action.as_any();
            let function_name = any
                .downcast_ref::<ActionDefineFunction>()
                .map(|df| df.function_name.clone())
                .or_else(|| {
                    any.downcast_ref::<ActionDefineFunction2>()
                        .map(|df2| df2.function_name.clone())
                });
            if let Some(function_name) = function_name
                && let Some((header, sizes)) = action.action_container_window()
            {
                let mut end_addr = action.get_address() + header;
                for size in &sizes {
                    let start_ip = adr2ip(&borrowed_complete, end_addr);
                    let end_ip = adr2ip(&borrowed_complete, end_addr + size);
                    assert!(
                        start_ip >= 0 && end_ip >= start_ip,
                        "Invalid action container range {}-{}",
                        end_addr,
                        end_addr + size
                    );
                    let start_index = usize::try_from(start_ip).unwrap_or(borrowed_complete.len());
                    let end_index = usize::try_from(end_ip).unwrap_or(borrowed_complete.len());
                    // Segment-range slice instead of Java's
                    // prefix subList view: the port cloned the
                    // whole prefix per segment (retained
                    // O(segments x actions) clones on
                    // nested-function bodies; gdb-sampled in
                    // `build_sub_graphs`). Segment actions are
                    // cloned once and shared between the
                    // subgraph code and its complete-actions
                    // (start_ip rebased to the segment list;
                    // addresses stay absolute on the clones).
                    let shared: SharedActions = Rc::new(RefCell::new(
                        borrowed_complete[start_index..end_index]
                            .iter()
                            .map(|item| item.clone_action())
                            .collect(),
                    ));
                    let (subgraph, subgraph_state) = Self::make_graph(
                        Rc::new(RefCell::new(std::collections::HashMap::new())),
                        version,
                        &charset,
                        0,
                        &MakeGraphInputs {
                            needs_uninitialized_class_fields_detection: self
                                .needs_uninitialized_class_fields_detection,
                            uninitialized_class_traits: self
                                .uninitialized_class_traits
                                .borrow()
                                .clone(),
                            path: "",
                            inside_do_init_action: false,
                            inside_function: false,
                            code: shared.clone(),
                            register_names: Rc::new(RefCell::new(std::collections::HashMap::new())),
                            variables: Rc::new(RefCell::new(std::collections::HashMap::new())),
                        },
                    );
                    subgraph_state.source.set_complete_actions(shared);
                    end_addr += size;
                    let label = format!(
                        "loc{}: function {}",
                        format_address(self.source.pos2adr(ip)),
                        function_name
                    );
                    ret.push((label, subgraph));
                }
            }
        }
        ret
    }
}

/// Borrow guard over the removed-goto labels set.
pub struct RefCellGuardLabels<'a>(std::cell::RefMut<'a, HashSet<String>>);

impl std::ops::Deref for RefCellGuardLabels<'_> {
    type Target = HashSet<String>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for RefCellGuardLabels<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}
